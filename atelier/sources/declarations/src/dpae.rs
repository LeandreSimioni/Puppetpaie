//! DPAE (ex-DUE) -- Declaration Prealable A l'Embauche.
//!
//! Format teletransmission (Format 120) : enregistrements a largeur fixe de
//! 990 caracteres, saut de ligne compris (989 + LF), encodage latin-1. Le
//! fichier se depose sur net-entreprises.fr (rubrique DPAE) des que l'engagement
//! est valide, et au plus tard avant le debut du travail.
//!
//! On part d'un enregistrement
//! (`gabarits/due_tel_gabarit.txt`) et on ne remplace que les zones variables.
//!
//! La DPAE lit de chaque embauche la fiche du salarie, le debut et la fin de
//! l'engagement, sa nature, et rend les octets. Une cle absente d'une fiche est
//! refusee sous la forme `'cle'`.
//!
//! Deux usages : ecrire (enregistrements, contenu, fichier et son .zip, recapitulatif) et relire (`relire`,
//! `lire_certificat`, `meme_declaration`).

use droit::fiche::Lue as _;
use std::path::{Path, PathBuf};

use serde::Serialize;

use droit::natures;
use droit::contexte::EntrepriseDuDocument;
use droit::fiche::ChampsEntreprise;
use socle::date::{Jour, PeriodeOuverte};
use disque::fichiers::modele_de;
use socle::fichiers::repr;
use socle::paris::{HeureDuJour, Moment};
use socle::echec::{refus, refus_avec, Lieu, R};
use socle::texte::ascii_nfkd;
use crate::identite::{IdentiteDeclaree, NaissanceDeclaree};
use crate::urssaf::CodeUrssafDpae;
use crate::usages::strip;


pub const LONGUEUR: usize = 990;

/// L'heure d'embauche que porte la DPAE : 8 h. Rien ne la demande.
pub const HEURE_EMBAUCHE: HeureDuJour = HeureDuJour::a(8, 0);

/// LES ZONES QUE LA DPAE ECRIT, par leur nom au dessin d'enregistrement officiel (Format 120,
/// `atelier/reference/norme-dpae/v5.3_FormatDPAE_EMAIL.pdf`), qui compte a partir de 1 : sa position 122 est la 121e
/// d'une chaine comptee a partir de 0 (`zone_du_dessin`).
///
/// LE PIEGE DE L'HORODATAGE (le refus « Code URSSAF invalide »). Le gabarit de CoolPaie porte `28082026` `1512`
/// `11` `7...` puis le SIRET : il ne se lit pas JJMMAAAAHHMMSS puis le SIRET.
/// Faux : le dessin dit D_CREATION (122-129, JJMMAAAA), H_CREATION (130-133,
/// HHMM), puis **C_URSSAF (134-136)** -- le code de l'Urssaf receptrice, 117
/// pour l'Ile-de-France -- puis le SIRET a 137. `151211` n'etait pas
/// 15h12m11s : c'etait 15h12 suivi de `11`, les deux premiers chiffres de
/// 117. En ecrivant les secondes, chaque DPAE portait un code Urssaf fait de
/// ses secondes d'envoi : `597`, `427`... Elle ne passait que si l'on
/// deposait a la onzieme seconde.
///
/// Et `912` en 65-72, ce n'est pas un code Urssaf : c'est N_LG_MESS, la
/// longueur du message hors entete (990 - 77 - 1). Il ne bouge jamais.
///
/// C_TYPE_CONTRAT : 1 CDD, 2 CDI, 3 CTT -- la DPAE n'en connait que trois, la
/// ou la DSN en a une vingtaine. Il valait `1` en dur dans le gabarit, et
/// c'etait juste tant que la compagnie n'embauchait que des intermittents :
/// un CDI serait parti declare a duree determinee, sans terme a mettre dans
/// la case suivante. La valeur vient maintenant de la nature du contrat
/// (`donnees/contrats-base.json`).
/// Chaque zone que la DPAE ecrit d'une embauche, par la premiere et la derniere zone du dessin (`DESSIN`) qu'elle couvre.
pub const CHAMPS: [(&str, &str, &str); 14] = [
    ("horodatage", "D_CREATION", "H_CREATION"), // JJMMAAAAHHMM, sans secondes
    ("code_urssaf", "C_URSSAF", "C_URSSAF"),    // 3 chiffres, annexe II.1
    ("nom", "L_NOM_PATRO_SAL", "L_NOM_PATRO_SAL"),
    ("prenom", "L_PRENOMS_SAL", "L_PRENOMS_SAL"),
    ("nir", "N_SECU_SOC", "N_SECU_SOC"),
    ("date_naissance", "D_NAISSANCE_SAL", "D_NAISSANCE_SAL"),
    ("lieu_naissance", "L_LIEU_NAISS_SAL", "L_LIEU_NAISS_SAL"), // puis 20 blancs reserves (`reserve_apres_lieu`)
    ("date_embauche", "D_EMBAUCHE", "D_EMBAUCHE"),
    ("heure_embauche", "H_EMBAUCHE", "H_EMBAUCHE"),
    ("sexe", "C_SEXE_SAL", "C_SEXE_SAL"),
    ("dept_naissance", "C_DEPT_NAISS_SAL", "C_DEPT_NAISS_SAL"),
    ("type_contrat", "C_TYPE_CONTRAT", "C_TYPE_CONTRAT"),
    ("date_fin", "D_FIN_CDD", "D_FIN_CDD"), // fin prevue du CDD
    ("jours_essai", "N_JJ_ESSAI", "N_JJ_ESSAI"),
];

/// L'EMPLOYEUR : chaque zone que la DPAE ecrit de la fiche Employeur (`employeur`), et sa zone du dessin (`DESSIN`).
pub const EMPLOYEUR: [(&str, &str); 10] = [
    ("siret", "N_SIRET"),
    ("raison_sociale", "L_RAISON_SOC_1"),
    ("adresse", "L_ADR_EMP_1"),
    ("adresse_2", "L_ADR_EMP_2"),
    ("code_postal", "C_POSTAL_EMP"),
    ("commune", "L_BUR_DIST_EMP"),
    ("raison_sociale_2", "L_RAISON_SOC_2"),
    ("tel", "N_TEL_EMP"),
    ("naf", "C_NAF_NN"),
    ("medecine_travail", "C_MT_DCL"), // cadre a droite comme le gabarit
];

/// UNE ZONE DU DESSIN D'ENREGISTREMENT DE LA DPAE (Format 120 v5.3, `atelier/reference/norme-dpae/
/// v5.3_FormatDPAE_EMAIL.txt`, onglet « Format enreg ») : son libelle dans la norme (`nom`, « Réservé » pour des blancs),
/// sa premiere et sa derniere position, comptees a partir de 1 comme le dessin les compte, ce qu'elle est (sa
/// « Description », que montre la DPAE en clair), comment sa valeur se lit (aucune forme : telle qu'elle est ecrite) et,
/// quand la norme dit ses codes, le sens d'un code (le type qui les dit : `TypeContratDpae`, `sens_de_la_version`).
#[derive(Debug, Clone, Copy)]
pub struct ZoneDuDessin {
    pub nom: &'static str,
    pub debut: usize,
    pub fin: usize,
    pub libelle: &'static str,
    pub forme: Option<crate::formats::FormeEnClair>,
    pub sens: Option<fn(&str) -> Option<&'static str>>,
}

const fn la_zone(nom: &'static str, debut: usize, fin: usize, libelle: &'static str) -> ZoneDuDessin {
    ZoneDuDessin { nom, debut, fin, libelle, forme: None, sens: None }
}

const fn une_date(nom: &'static str, debut: usize, fin: usize, libelle: &'static str) -> ZoneDuDessin {
    ZoneDuDessin { forme: Some(crate::formats::FormeEnClair::Date), ..la_zone(nom, debut, fin, libelle) }
}

const fn une_heure(nom: &'static str, debut: usize, fin: usize, libelle: &'static str) -> ZoneDuDessin {
    ZoneDuDessin { forme: Some(crate::formats::FormeEnClair::Heure), ..la_zone(nom, debut, fin, libelle) }
}

const fn a_codes(nom: &'static str, debut: usize, fin: usize, libelle: &'static str, sens: fn(&str) -> Option<&'static str>) -> ZoneDuDessin {
    ZoneDuDessin { sens: Some(sens), ..la_zone(nom, debut, fin, libelle) }
}

const fn reservee(debut: usize, fin: usize) -> ZoneDuDessin {
    la_zone("Réservé", debut, fin, "Réservé")
}

/// C_VERSION d'une DPAE qui part pour de vrai, et d'une DPAE de test : « « TST » pour un message de test, « 120 » pour
/// un message d'exploitation » (Format 120 v5.3, C_VERSION).
pub const VERSION_REELLE: &str = "120";
pub const VERSION_DE_TEST: &str = "TST";

/// Le sens d'un C_VERSION.
fn sens_de_la_version(code: &str) -> Option<&'static str> {
    match code {
        VERSION_REELLE => Some("Message d'exploitation"),
        VERSION_DE_TEST => Some("Message de test"),
        _ => None,
    }
}

/// Le sens d'un C_TYPE_CONTRAT.
fn sens_du_type_de_contrat(code: &str) -> Option<&'static str> {
    natures::TypeContratDpae::du_code(code).map(natures::TypeContratDpae::libelle)
}

/// La zone C_VERSION, en positions comptees a partir de 0, [debut, fin) : ce qui dit une DPAE de test.
pub fn zone_de_la_version() -> (usize, usize) {
    zone_du_dessin("C_VERSION")
}

/// LE DESSIN D'ENREGISTREMENT DE LA DPAE, zone par zone, de la position 1 a la 989 (la 990e est la fin de ligne) : la
/// seule table des positions, que l'ecriture (`CHAMPS`, `EMPLOYEUR`) et la DPAE en clair (`en_clair::dpae`) lisent.
/// Chaque libelle est la « Description » du dessin, sans ce qu'elle dit du format ; celui des quatre indicateurs que le
/// systeme positionne (I_CERTIF...) est celui de leur formalite (onglet « Formalités »). Le sens d'un code est celui que la
/// description donne (C_VERSION, C_TYPE_CONTRAT).
pub const DESSIN: [ZoneDuDessin; 56] = [
    la_zone("L_IDENT_EMT", 1, 14, "Identifiant de l'émetteur de l'enregistrement"),
    la_zone("C_APPLICATION", 15, 18, "Code de l'application à lancer"),
    reservee(19, 34),
    la_zone("C_ADR_RET_AR", 35, 64, "Adresse de retour des AR vers l'employeur"),
    la_zone("N_LG_MESS", 65, 72, "Longueur de l'enregistrement (hors entête) en nombre de caractères"),
    a_codes("C_VERSION", 73, 75, "Version du message", sens_de_la_version),
    la_zone("C_RET_AR_LOT", 76, 77, "Code erreur traitement du lot"),
    la_zone("LIBRE", 78, 92, "Libre"),
    la_zone("LIBRE", 93, 107, "Libre"),
    la_zone("LIBRE", 108, 121, "Libre"),
    une_date("D_CREATION", 122, 129, "Date de création de l'enregistrement"),
    une_heure("H_CREATION", 130, 133, "Heure de création de l'enregistrement"),
    la_zone("C_URSSAF", 134, 136, "Code de l'URSSAF réceptrice des données"),
    la_zone("N_SIRET", 137, 150, "SIRET de l'employeur"),
    reservee(151, 151),
    la_zone("L_RAISON_SOC_1", 152, 183, "Nom ou raison sociale (ligne 1)"),
    reservee(184, 187),
    la_zone("L_ADR_EMP_1", 188, 219, "Adresse de l'établissement (1ere ligne)"),
    la_zone("L_ADR_EMP_2", 220, 251, "Adresse de l'établissement (2nde ligne)"),
    la_zone("C_POSTAL_EMP", 252, 256, "Code postal de l'établissement"),
    la_zone("L_BUR_DIST_EMP", 257, 283, "Commune de l'établissement"),
    la_zone("L_NOM_PATRO_SAL", 284, 315, "Nom du salarié"),
    la_zone("L_PRENOMS_SAL", 316, 347, "Prénom du salarié"),
    la_zone("N_SECU_SOC", 348, 360, "Numéro de sécurité sociale"),
    une_date("D_NAISSANCE_SAL", 361, 368, "Date de naissance"),
    la_zone("L_LIEU_NAISS_SAL", 369, 392, "Lieu de naissance du salarié (commune ou pays)"),
    reservee(393, 412),
    une_date("D_EMBAUCHE", 413, 420, "Date d'embauche"),
    une_heure("H_EMBAUCHE", 421, 424, "Heure d'embauche"),
    la_zone("R_DOSSIER", 425, 429, "Référence du dossier"),
    la_zone("C_RETOUR_AR", 430, 431, "Code retour accusé de réception"),
    reservee(432, 509),
    la_zone("L_RAISON_SOC_2", 510, 541, "Nom ou raison sociale (ligne 2)"),
    la_zone("N_TEL_EMP", 542, 552, "Numéro de téléphone"),
    reservee(553, 659),
    la_zone("C_ORIG_SAISIE", 660, 660, "Constante \"I\" (i majuscule)"),
    la_zone("C_NAF_NN", 661, 665, "Code NAF Nouvelle Nomenclature 2008"),
    reservee(666, 698),
    la_zone("L_NOM_EPX_SAL", 699, 730, "Nom d'époux"),
    la_zone("C_SEXE_SAL", 731, 731, "Sexe du salarié (M ou F)"),
    reservee(732, 827),
    la_zone("C_DEPT_NAISS_SAL", 828, 829, "Code du département de naissance"),
    reservee(830, 864),
    a_codes("C_TYPE_CONTRAT", 865, 865, "Code type de contrat", sens_du_type_de_contrat),
    une_date("D_FIN_CDD", 866, 873, "Date de fin de CDD"),
    reservee(874, 884),
    la_zone("N_JJ_ESSAI", 885, 887, "Durée de la période d'essai (en jours)"),
    reservee(888, 937),
    la_zone("C_MT_DCL", 938, 947, "Code centre de médecine du travail"),
    reservee(948, 970),
    la_zone("I_CERTIF", 971, 971, "Données utiles au pré-établissement de la D.A.D.S"),
    reservee(972, 973),
    la_zone("I_IMMA", 974, 974, "Demande d'immatriculation d'un salarié dépourvu de numéro de sécurité sociale"),
    la_zone("I_MT", 975, 975, "Information du service de médecine du travail"),
    la_zone("I_PMF5", 976, 976, "Première embauche dans un établissement"),
    reservee(977, 989),
];

/// La zone `nom` du dessin, en positions comptees a partir de 0, [debut, fin).
fn zone_du_dessin(nom: &str) -> (usize, usize) {
    let z = DESSIN.iter().find(|z| z.nom == nom).expect("zone du dessin de la DPAE");
    (z.debut - 1, z.fin)
}

/// « Réservé », 393-412, « 20 blancs », apres le lieu de naissance.
fn reserve_apres_lieu() -> (usize, usize) {
    let lieu = DESSIN.iter().position(|z| z.nom == "L_LIEU_NAISS_SAL").expect("zone du dessin de la DPAE");
    (DESSIN[lieu + 1].debut - 1, DESSIN[lieu + 1].fin)
}

fn champ(nom: &str) -> (usize, usize) {
    let (_, de, a) = CHAMPS.iter().find(|(n, _, _)| *n == nom).expect("zone de la DPAE");
    (zone_du_dessin(de).0, zone_du_dessin(a).1)
}

fn zone_employeur(nom: &str) -> (usize, usize) {
    let (_, z) = EMPLOYEUR.iter().find(|(n, _)| *n == nom).expect("zone employeur de la DPAE");
    zone_du_dessin(z)
}

// ------------------------------------------------------------- les textes

/// Complete a droite avec des espaces, ne tronque pas.
fn ljust(s: &str, n: usize) -> String {
    let mut o = s.to_string();
    for _ in s.chars().count()..n {
        o.push(' ');
    }
    o
}

/// `s.rjust(n)`.
fn rjust(s: &str, n: usize) -> String {
    let mut o = String::new();
    for _ in s.chars().count()..n {
        o.push(' ');
    }
    o.push_str(s);
    o
}

/// LES CARACTERES QUE LE FORMAT 120 ADMET DANS UNE ZONE (« Caractères autorisés »,
/// `atelier/reference/norme-dpae/v5.3_FormatDPAE_EMAIL.txt`) : les capitales A-Z et l'espace, les chiffres quand la zone
/// les admet, et ses signes. L'apostrophe que la norme imprime (‘, U+2018) n'est pas du latin-1, la table du fichier :
/// c'est l'apostrophe ASCII (INFERENCE).
pub struct Jeu {
    chiffres: bool,
    signes: &'static str,
}

/// L_RAISON_SOC_1 (l. 256) : A-Z, 0-9, espace, moins et &.
pub const RAISON_SOCIALE: Jeu = Jeu { chiffres: true, signes: "-&" };
/// L_ADR_EMP_1 (l. 269-270) et L_BUR_DIST_EMP (l. 291-292) : A-Z, 0-9, espace, moins, &, point, virgule et apostrophe.
/// L_ADR_EMP_2 (l. 271-276) n'en dit pas : le jeu de la premiere ligne (INFERENCE).
pub const ADRESSE: Jeu = Jeu { chiffres: true, signes: "-&.,'" };
/// L_NOM_PATRO_SAL (l. 300) et L_PRENOMS_SAL (l. 308) : A-Z, espace, moins, & et point.
pub const IDENTITE: Jeu = Jeu { chiffres: false, signes: "-&." };
/// L_LIEU_NAISS_SAL (l. 331-332) : A-Z, 0-9, espace, moins, virgule, apostrophe et point.
pub const LIEU: Jeu = Jeu { chiffres: true, signes: "-,'." };

/// Le texte dans le jeu d'une zone : il passe en NFKD, ne garde que l'ASCII, se met en majuscules ; ce que la zone
/// n'admet pas devient une espace.
pub fn normaliser(v: &str, jeu: &Jeu) -> String {
    ascii_nfkd(v)
        .to_uppercase()
        .chars()
        .map(|c| if c.is_ascii_uppercase() || c == ' ' || (jeu.chiffres && c.is_ascii_digit()) || jeu.signes.contains(c) { c } else { ' ' })
        .collect()
}

/// LE NOM OU LE PRENOM TEL QUE LA DPAE LE DECLARE, et tel que `relire` le rend : dans le jeu de sa zone (`IDENTITE`),
/// sans ses blancs de bord ; vide, rien. La fiche se compare a une DPAE relue par cette ecriture, la seule.
pub fn identite_declaree(texte: &str) -> Option<String> {
    Some(normaliser(texte, &IDENTITE).trim_matches(socle::texte::blanc).to_string()).filter(|v| !v.is_empty())
}

/// `texte` entier s'il tient dans `largeur` ; plus long, ce que son type refuse (`faute`) : rien ne se coupe.
fn entiere(texte: &str, largeur: usize, faute: fn(&str) -> Option<String>) -> R<String> {
    let n = texte.chars().count();
    if n <= largeur {
        return Ok(texte.to_string());
    }
    Err(refus(match faute(texte) {
        Some(f) => f,
        None => format!("« {} » a {} caractères : la zone de la DPAE en a {} (norme DPAE v5.3).", texte, n, largeur),
    }))
}

/// UNE ZONE DE TEXTE de `largeur` caracteres, « cadrés à gauche, complétés par des blancs » (l. 30) : `texte` dans le
/// jeu de la zone, entier (`entiere`).
fn zone_texte(texte: &str, jeu: &Jeu, largeur: usize, faute: fn(&str) -> Option<String>) -> R<String> {
    Ok(ljust(&entiere(&normaliser(texte, jeu), largeur, faute)?, largeur))
}

/// Les chiffres d'un numéro de téléphone.
fn chiffres(t: &str) -> String {
    t.chars().filter(|&c| socle::texte::est_chiffre(c)).collect()
}

// ------------------------------------------------------- le gabarit

/// Ou chercher le gabarit : `defaut` quand l'appelant n'a pas de fiche
/// Employeur (le gabarit trouve a l'import), `poste` (le
/// dossier `gabarits/` du poste) sinon.
#[derive(Debug, Clone)]
pub struct Chemins {
    pub defaut: PathBuf,
    pub poste: PathBuf,
}

/// Le nom du gabarit livre.
const NOM_GABARIT: socle::fichiers::NomDeFichier = socle::fichiers::NomDeFichier::du_moteur("due_tel_gabarit.txt");

/// Les 990 premiers caractères du gabarit, lus en latin-1 : un octet, un caractère, et les fins de ligne
/// CR LF et CR lues comme LF.
fn gabarit_lu(gabarits: Option<&Path>, chemins: &Chemins) -> R<Vec<char>> {
    // Le gabarit de la compagnie s'il en a un, celui livre avec le logiciel
    // sinon (`donnees/modeles/`, un enregistrement neutre) : il ne donne plus
    // que l'entete constante, tout le reste est reecrit plus bas.
    let chemin = match gabarits {
        Some(g) => modele_de(&NOM_GABARIT, Some(g), &chemins.poste),
        None => chemins.defaut.clone(),
    };
    let octets = disque::fichiers::octets(&chemin).map_err(|e| socle::fichiers::panne(&e, &chemin))?;
    let texte: String = octets.iter().map(|&o| o as char).collect();
    let texte = texte.replace("\r\n", "\n").replace('\r', "\n");
    let gab: Vec<char> = texte.chars().take(LONGUEUR).collect();
    if gab.len() != LONGUEUR {
        return Err(socle::refus!("gabarit DUE corrompu ({} != {})", gab.len(), LONGUEUR));
    }
    Ok(gab)
}

/// Le SIRET de la fiche (`droit::fiche::Siret`, 14 chiffres), que la DPAE exige.
fn siret_de(ent: &ChampsEntreprise) -> R<String> {
    Ok(ent.siret.exigee(&ent, droit::fiche::CaseEntreprise::Siret)?.to_string())
}

/// Le code du centre de medecine du travail (C_MT_DCL, obligatoire hors travail temporaire) : `medecine_travail` de la
/// fiche, que la DPAE exige (`exige_par` de `champs-base.json`) ; il ne se devine pas.
fn medecine_de(ent: &ChampsEntreprise) -> R<String> {
    match ent.medecine_travail.portee() {
        Some(mt) => Ok(strip(mt).to_string()),
        None => Err(droit::fiche::CaseARemplir::de_l_entreprise(droit::fiche::CaseEntreprise::MedecineTravail).refus(
            socle::echec::Classe::Refuse,
            socle::mots!("Il manque le service de santé au travail, dont la DPAE exige le code : le choisir par son nom."),
        )),
    }
}

// -------------------------------------------------------- l'employeur

/// La largeur d'une zone employeur.
fn largeur(nom: &str) -> usize {
    let (a, b) = zone_employeur(nom);
    b - a
}

/// LA RAISON SOCIALE EN DEUX LIGNES (L_RAISON_SOC_1 et L_RAISON_SOC_2, « Nom ou raison sociale (ligne 2) », 32
/// caracteres chacune : `atelier/reference/norme-dpae/v5.3_FormatDPAE_EMAIL.txt`, l. 249-256 et 374-379), coupees entre
/// deux mots (`droit::fiche::RaisonSociale::en_deux_lignes`), la seconde a blanc quand tout tient sur la premiere.
fn raison_sociale(texte: &str) -> R<(String, String)> {
    let (premiere, seconde) = droit::fiche::RaisonSociale::en_deux_lignes(&normaliser(texte, &RAISON_SOCIALE))?;
    Ok((ljust(&premiere, largeur("raison_sociale")), ljust(&seconde, largeur("raison_sociale_2"))))
}

/// Le telephone (N_TEL_EMP, l. 380-385, facultatif) : les chiffres de celui du declarant DSN, sinon de celui du
/// signataire ; sans l'un ni l'autre, la zone est a blanc ; jamais plus de 11 (`droit::fiche::Telephone`).
fn telephone(ent: &ChampsEntreprise) -> R<String> {
    let tel = ent.declarant_dsn.dite().and_then(|d| d.tel.remplie()).or_else(|| ent.signataire.dite().and_then(|s| s.tel.remplie()));
    let Some(tel) = tel else {
        return Ok(" ".repeat(largeur("tel")));
    };
    Ok(ljust(&chiffres(tel), largeur("tel")))
}

/// Les zones employeur de la DPAE, lues dans la fiche `ent` (le SIRET : `siret_de` ; la medecine du travail :
/// `medecine_de`), chacune entiere dans le jeu de caracteres que la norme lui admet (`Jeu`) : la fiche les tient a leur
/// longueur (`droit::fiche::texte_borne!`) ; une valeur que les caracteres admis allongent se refuse, elle ne se coupe pas.
pub fn employeur(ent: &ChampsEntreprise) -> R<Vec<(&'static str, String)>> {
    use droit::fiche::{CodeMedecine, CodeNaf, CodePostal, CommuneEmployeur, LigneAdresse};
    let siret = siret_de(ent)?;
    let mt = medecine_de(ent)?;
    let (raison, raison_2) = raison_sociale(ent.raison_sociale.ecrite(&ent, droit::fiche::CaseEntreprise::RaisonSociale)?)?;
    // L_ADR_EMP_2 est la seule zone employeur facultative de la norme (l. 270-276) : sans complement, elle est a blanc.
    let adresse_2 = match ent.complement_adresse.portee() {
        Some(c) => zone_texte(c, &ADRESSE, largeur("adresse_2"), LigneAdresse::faute)?,
        None => ljust("", largeur("adresse_2")),
    };
    Ok(vec![
        ("siret", siret),
        ("raison_sociale", raison),
        ("adresse", zone_texte(ent.adresse.ecrite(&ent, droit::fiche::CaseEntreprise::Adresse)?, &ADRESSE, largeur("adresse"), LigneAdresse::faute)?),
        ("adresse_2", adresse_2),
        ("code_postal", ljust(&entiere(ent.code_postal.ecrite(&ent, droit::fiche::CaseEntreprise::CodePostal)?, largeur("code_postal"), CodePostal::faute)?, largeur("code_postal"))),
        ("commune", zone_texte(ent.commune.ecrite(&ent, droit::fiche::CaseEntreprise::Commune)?, &ADRESSE, largeur("commune"), CommuneEmployeur::faute)?),
        ("raison_sociale_2", raison_2),
        ("tel", telephone(ent)?),
        ("naf", ljust(&entiere(ent.naf.ecrite(&ent, droit::fiche::CaseEntreprise::Naf)?, largeur("naf"), CodeNaf::faute)?, largeur("naf"))),
        // C_MT_DCL, cadre a droite comme le gabarit.
        ("medecine_travail", rjust(&entiere(&mt, largeur("medecine_travail"), CodeMedecine::faute)?, largeur("medecine_travail"))),
    ])
}

// ------------------------------------------------------- l'Urssaf

/// LE CODE URSSAF DE LA FICHE ENTREPRISE (`code_urssaf`, tape), sans ses blancs, lu en C_URSSAF : trois chiffres, sinon
/// le refus nomme la case.
pub fn code_urssaf_saisi(brut: &str) -> R<CodeUrssafDpae> {
    let (a, b) = champ("code_urssaf");
    match CodeUrssafDpae::lire(strip(brut)) {
        Ok(code) => Ok(code),
        Err(_) => Err(socle::echec::a_la_cle(
            &format!("Le code Urssaf de la fiche Employeur s'écrit en {} chiffres : le lire sur un bordereau Urssaf.", b - a),
            "code_urssaf",
            repr(brut),
        )),
    }
}

/// L'Urssaf qui recoit la DPAE d'un salarie d'un autre etablissement que le siege : celle « dans le ressort territorial
/// duquel est situe l'etablissement devant employer le salarie » (code du travail, R. 1221-3, 1°,
/// `atelier/reference/sources/code-du-travail/xml/R1221-3.xml`), lue au departement de son code postal
/// (`urssaf-dpae-base.json`, `par_departement`). Le code de la fiche Employeur est celui du siege.
fn urssaf_d_un_etablissement(vue: &ChampsEntreprise) -> R<CodeUrssafDpae> {
    let (siret, cp) = (vue.siret.ecrite(&vue, droit::fiche::CaseEntreprise::Siret)?, vue.code_postal.ecrite(&vue, droit::fiche::CaseEntreprise::CodePostal)?);
    match crate::urssaf::base()?.du_code_postal(cp) {
        Some(code) => Ok(code),
        None => Err(socle::refus!(
            concat!("La DPAE ne sait pas à quelle Urssaf aller : l'établissement {} a le code postal {}, qu'aucune Urssaf de la table \
ne couvre (", droit::page!(Employeur), " › Avancé, « Autres établissements »)."),
            siret,
            repr(cp)
        )),
    }
}

// -------------------------------------------- ce que la DPAE lit d'une embauche

/// Ce que la DPAE lit d'une embauche :
/// la fiche du salarie, la periode du contrat (son terme, s'il en a un), sa nature, et --
/// pour le recapitulatif seulement -- le spectacle.
#[derive(Debug, Clone)]
pub struct Embauche {
    pub salarie: droit::fiche::SalarieDuContrat,
    pub contrat: PeriodeOuverte,
    /// Sa nature de contrat.
    pub nature: natures::NatureDeContrat,
    pub spectacle: Option<droit::fiche::Spectacle>,
    /// La periode d'essai que le contrat stipule (sa carte, `engagement::ContratEcrit`) ; `None` : aucune.
    pub periode_essai: Option<socle::date::Duree<socle::date::EnJours>>,
}

impl Embauche {
    /// L'instant de l'embauche : son premier jour, a l'heure que la DPAE porte (`HEURE_EMBAUCHE`, a Paris).
    pub fn instant(&self) -> R<Moment> {
        Moment::a_paris(self.contrat.debut(), HEURE_EMBAUCHE)
            .ok_or_else(|| socle::refus!("L'embauche du {} {} n'est pas une heure de Paris.", self.contrat.debut().jj_mm_aaaa(), HEURE_EMBAUCHE.dite()))
    }
}

use socle::paris::ecrit::heure_minute;

/// Les parametres communs d'une ecriture.
pub struct Parametres<'a> {
    /// La minute de l'ecriture, donnee par l'appelant (heure de Paris), que la zone ecrit JJMMAAAAHHMM.
    pub horodatage: Moment,
    /// Le code Urssaf voulu (`code_urssaf_saisi`, `None` : celui du gabarit).
    pub code_urssaf: Option<CodeUrssafDpae>,
    pub ent: Option<&'a EntrepriseDuDocument>,
    pub chemins: &'a Chemins,
}

/// La zone `horodatage` d'une minute : JJMMAAAAHHMM.
fn horodatage_dpae(m: Moment) -> String {
    let m = m.a_la_minute();
    format!("{}{}", m.jour_de_paris().jjmmaaaa(), heure_minute(m, ""))
}

fn poser(buf: &mut [char], nom: &str, valeur: &str) -> R<()> {
    let (a, b) = champ(nom);
    ecrire_zone(buf, nom, a, b, valeur)
}

/// `valeur` en `[a, b)`, a la largeur exacte de la zone : rien ne se coupe.
fn ecrire_zone(buf: &mut [char], nom: &str, a: usize, b: usize, valeur: &str) -> R<()> {
    let n = valeur.chars().count();
    if n != b - a {
        return Err(socle::refus!("{}: {} fait {} car., attendu {}", nom, repr(valeur), n, b - a));
    }
    for (i, c) in valeur.chars().enumerate() {
        buf[a + i] = c;
    }
    Ok(())
}

/// Un enregistrement de 990 caracteres.
pub fn enregistrement(e: &Embauche, p: &Parametres, gabarit: &[char]) -> R<String> {
    let mut buf: Vec<char> = gabarit.to_vec();
    let mut code_urssaf = p.code_urssaf.clone();
    if let Some(ent) = p.ent {
        // « N° SIRET de l'établissement » (N_SIRET, `norme-dpae/v5.3_FormatDPAE_EMAIL.txt` l. 235-243) : celui ou le salarie
        // est rattache (`droit::bareme::entreprise_du_salarie`), avec son adresse.
        let etab = &droit::bareme::entreprise_du_salarie(ent, &e.salarie)?;
        for (nom, v) in employeur(etab)? {
            let (a, b) = zone_employeur(nom);
            ecrire_zone(&mut buf, nom, a, b, &v)?;
        }
        if etab.nic.dite() != ent.nic_principal() {
            code_urssaf = Some(urssaf_d_un_etablissement(etab)?);
        }
    }
    if let Some(code) = &code_urssaf {
        // LE CODE DOIT EXISTER. Trois chiffres bien formes (`code_urssaf_saisi`)
        // ne suffisent pas ; le point de depot, lui, repond << Code URSSAF invalide
        // -- n'appartenant pas a la liste des Codes Urssaf >>, des jours plus
        // tard, sur une embauche qui n'est alors pas declaree. La liste est
        // celle de la Table des Urssaf (`urssaf-codes-types-personnel.csv`), relevee et
        // datee.
        if !crate::urssaf::base()?.existe(code) {
            return Err(socle::echec::a_la_cle(
                "Le code Urssaf de la fiche Employeur n'est pas celui d'un organisme de recouvrement connu : le point de dépôt le refuserait. Le code se lit sur les bordereaux Urssaf de la compagnie.",
                "code_urssaf",
                repr(code.as_str()),
            ));
        }
        let (a, b) = champ("code_urssaf");
        ecrire_zone(&mut buf, "code_urssaf", a, b, code.as_str())?;
    }

    let s = &e.salarie;
    // LE SEXE VIENT DU NIR QUAND IL Y EN A UN, de la fiche sinon (`ChampsSalarie::sexe`) : la meme lecture que pour le
    // numero technique temporaire de la DSN, et il n'y en a qu'une dans le logiciel.
    let sexe = match s.sexe() {
        Some(droit::fiche::Sexe::Masculin) => "M",
        Some(droit::fiche::Sexe::Feminin) => "F",
        None => return Err(socle::refus!("La DPAE dit le sexe du salarié, et son NIR manque : dites l'un ou l'autre sur sa fiche ({}).", droit::page!(Salaries))),
    };
    poser(&mut buf, "horodatage", &horodatage_dpae(p.horodatage))?;
    // Les zones du salarie, chacune dans le jeu que la norme lui admet (`Jeu`), entiere : la fiche les tient a leur longueur,
    // sauf le lieu de naissance (`lieu_declare`).
    let zone = |nom: &str| {
        let (a, b) = champ(nom);
        b - a
    };
    poser(&mut buf, "nom", &zone_texte(s.nom.ecrite(&s, droit::fiche::CaseSalarie::Nom)?, &IDENTITE, zone("nom"), droit::fiche::NomDeclare::faute)?)?;
    poser(&mut buf, "prenom", &zone_texte(s.prenom.ecrite(&s, droit::fiche::CaseSalarie::Prenom)?, &IDENTITE, zone("prenom"), droit::fiche::PrenomDeclare::faute)?)?;
    // LE NIR EST FACULTATIF ICI, et c'est tout l'interet : une DPAE sans
    // numero de securite sociale DEMANDE l'immatriculation du salarie
    // (formalite IMMA du Format 120, << demande d'immatriculation d'un
    // salarie depourvu de numero de securite sociale >>, transmise a la
    // CPAM). C'est par elle que le NIR arrive -- et, en attendant, la DSN
    // declare l'individu sous son numero technique temporaire. La zone reste
    // donc a blanc, sur ses 13 caracteres.
    let nir = match s.nir.portee() {
        Some(nir) => ljust(&entiere(nir, zone("nir"), droit::fiche::Nir::faute)?, zone("nir")),
        None => " ".repeat(zone("nir")),
    };
    poser(&mut buf, "nir", &nir)?;
    poser(&mut buf, "date_naissance", &s.date_naissance.exigee(&s, droit::fiche::CaseSalarie::DateNaissance)?.jjmmaaaa())?;
    poser(&mut buf, "lieu_naissance", &ljust(&lieu_declare(s)?, zone("lieu_naissance")))?;
    let (a, b) = reserve_apres_lieu();
    ecrire_zone(&mut buf, "reserve", a, b, &" ".repeat(b - a))?;
    let embauche = e.instant()?;
    poser(&mut buf, "date_embauche", &embauche.jour_de_paris().jjmmaaaa())?;
    poser(&mut buf, "heure_embauche", &heure_minute(embauche, ""))?;
    poser(&mut buf, "sexe", sexe)?;
    poser(&mut buf, "dept_naissance", s.departement_naissance.ecrite(&s, droit::fiche::CaseSalarie::DepartementNaissance)?)?;
    let nat = nature_de(e)?;
    let Some(type_contrat) = nat.type_contrat_dpae() else {
        return Err(socle::refus!("{} : un contrat {} n'a pas de DPAE.", s.nom.ecrite(&s, droit::fiche::CaseSalarie::Nom)?, nat.libelle));
    };
    poser(&mut buf, "type_contrat", type_contrat.code())?;
    // UN CDI N'A PAS DE TERME, et la zone D_FIN_CDD reste a blanc : le
    // controle 46 (<< date de fin obligatoire >>) ne vise que les contrats de
    // type CDD. Un CDD sans fin, lui, est refuse ici plutot que par l'Urssaf.
    if nat.date_fin_dpae() {
        let Some(fin) = e.contrat.fin() else {
            return Err(socle::echec::cle(
                socle::mots!(
                    "{} : un contrat {} dit sa date de fin ; la DPAE d'un CDD la porte, et l'Urssaf la refuse sans (code retour 46).",
                    s.nom.ecrite(&s, droit::fiche::CaseSalarie::Nom)?,
                    nat.libelle
                ),
                "fin",
            ));
        };
        poser(&mut buf, "date_fin", &fin.jjmmaaaa())?;
    } else {
        poser(&mut buf, "date_fin", &" ".repeat(8))?;
    }
    // LA PERIODE D'ESSAI, en chiffres ou rien : trois blancs valent le code
    // retour 99 (guide << API DPAE, principes de fonctionnement >>, p. 8-9,
    // `atelier/reference/norme-dpae/5491-API-DPAE-Fonctionnement.pdf`).
    // La zone N_JJ_ESSAI (positions 885-887) dit << la duree de la periode
    // d'essai (en jours) >> (`atelier/reference/norme-dpae/v5.3_FormatDPAE_EMAIL.txt`).
    // Le code du travail ne la demande qu'a certains contrats : la DPAE comporte
    // la << duree de la periode d'essai eventuelle pour les contrats a duree
    // indeterminee et les contrats a duree determinee dont le terme ou la duree
    // minimale excede six mois >> (R. 1221-1, 4°,
    // `atelier/reference/sources/code-du-travail/articles-20261023.md`) ; la
    // fiche 3300 de net-entreprises le dit aussi (<< a renseigner
    // obligatoirement pour les CDI et les CDD de plus de 6 mois >>,
    // `atelier/reference/sources/net-entreprises-base-connaissances/net-entreprises-fiche3300-dpae-en-dsn-20261015.txt`).
    // Un CDDU peut en comporter une (code du travail L. 1242-10,
    // `atelier/reference/sources/code-du-travail/articles-20261110.md`), que
    // le contrat stipule : celle de sa carte, que le contrat CDDU imprime
    // (`logiciel/donnees/modeles/contrat-cddu.modele`, << Période d'essai >>), en jours ;
    // aucune stipulee : `000`. Un CDI ou un CDD, le logiciel ne redige pas le
    // contrat et n'en connait pas l'essai : la zone reste a blanc plutot que
    // devinee, et la DPAE est enregistree en 99. Une DPAE transmise ne se
    // corrige pas : le flux n'a pas d'<< annule et remplace >>, et une seconde
    // DPAE de la meme embauche est rejetee en doublon (98) ; << si les elements
    // fournis dans la DPAE initiale conviennent, aucune action n'est a operer >>
    // (`atelier/reference/norme-dpae/5491-API-DPAE-Fonctionnement.pdf`, p. 3, 5
    // et 9). Un essai change apres
    // le depart de la DPAE d'un contrat de six mois au plus ne la rend donc pas
    // fausse au sens de R. 1221-1, 4° : rien ne la redemande.
    let essai = match nat.cle {
        natures::NatureDeContrat::CdduSpectacle => match e.periode_essai {
            None => "000".to_string(),
            // Plus de trois chiffres ne tient pas dans la zone : son ecriture le refuse (`ecrire_zone`).
            Some(d) => format!("{:03}", d.jours_a_ecrire()),
        },
        natures::NatureDeContrat::Cdi | natures::NatureDeContrat::Cdd | natures::NatureDeContrat::Apprentissage | natures::NatureDeContrat::Professionnalisation | natures::NatureDeContrat::Stage => " ".repeat(3),
    };
    poser(&mut buf, "jours_essai", &essai)?;
    Ok(buf.into_iter().collect())
}

/// LA FICHE D'UN SALARIE EMBAUCHE, telle que la DPAE la juge (`cases_des_fiches::refus_des_manques`), et ou elle se remplit : ce
/// que lisent l'ecriture des embauches (`enregistrements`) et le choix de celles du mois qui peuvent partir.
pub fn fiche_a_juger(s: &droit::fiche::SalarieDuContrat) -> (droit::cases_des_fiches::FicheAJuger<'_>, droit::fiche::OuRemplir) {
    let nom = match s.nomme() {
        Some(n) => n,
        None => s.fiche.id.to_string(),
    };
    (droit::cases_des_fiches::FicheAJuger::Salarie(&s.champs), droit::fiche::OuRemplir::Salarie { cle: s.fiche.id.clone(), nom })
}

/// Les enregistrements de ces embauches, dans l'ordre. Le gabarit n'est lu
/// qu'a la premiere (une liste vide ne lit rien).
pub fn enregistrements(embauches: &[Embauche], p: &Parametres) -> R<Vec<String>> {
    // CE QUE LA DPAE EXIGE DES FICHES (`exige_par` de `champs-base.json`, la liste que « Pour demarrer » lit : la naissance,
    // zones D_NAISSANCE_SAL, L_LIEU_NAISS_SAL et le departement de naissance, « O », et le sexe sans NIR, zone SEXE,
    // `atelier/reference/norme-dpae/v5.3_FormatDPAE_EMAIL.txt`) : tout ce qui manque, d'un coup, avant d'ecrire.
    let mut fiches: Vec<(droit::cases_des_fiches::FicheAJuger<'_>, droit::fiche::OuRemplir)> = Vec::new();
    if let Some(e) = p.ent {
        fiches.push((droit::cases_des_fiches::FicheAJuger::Entreprise(&e.fiche), droit::fiche::OuRemplir::Entreprise));
    }
    fiches.extend(embauches.iter().map(|e| fiche_a_juger(&e.salarie)));
    if let Some(m) = droit::cases_des_fiches::refus_des_manques(droit::cases_des_fiches::ActeExigeant::Dpae, &fiches, &[])? {
        return Err(m);
    }
    if embauches.is_empty() {
        return Ok(Vec::new());
    }
    let gabarit = gabarit_lu(p.ent.map(|e| e.gabarits.as_path()), p.chemins)?;
    embauches.iter().map(|e| enregistrement(e, p, &gabarit)).collect()
}

/// Le texte en latin-1 : un caractere hors de la table se refuse, et le refus le nomme.
pub fn en_latin1(texte: &str) -> R<Vec<u8>> {
    let c: Vec<char> = texte.chars().collect();
    if let Some(i) = c.iter().position(|&x| x as u32 > 255) {
        let mut j = i + 1;
        while j < c.len() && c[j] as u32 > 255 {
            j += 1;
        }
        let ech = |x: char| {
            let n = x as u32;
            if n <= 0xffff { format!("\\u{:04x}", n) } else { format!("\\U{:08x}", n) }
        };
        return Err(refus(if j == i + 1 {
            format!(
                "'latin-1' codec can't encode character '{}' in position {}: ordinal not in range(256)",
                ech(c[i]),
                i
            )
        } else {
            format!("'latin-1' codec can't encode characters in position {}-{}: ordinal not in range(256)", i, j - 1)
        }));
    }
    Ok(c.iter().map(|&x| x as u8).collect())
}

/// Les octets qu'`ecrire` poserait sur le disque, sans rien ecrire.
pub fn contenu(embauches: &[Embauche], p: &Parametres) -> R<Vec<u8>> {
    en_latin1(&enregistrements(embauches, p)?.concat())
}

// ------------------------------------------------------------- le zip

/// Un .zip d'un seul fichier, compresse (deflate) : net-entreprises accepte
/// les deux, et CoolPaie deposait le zip. La date du fichier dans l'archive
/// est la minute de l'ecriture (JJMMAAAAHHMM) : le zip est le meme a chaque
/// ecriture du meme contenu.
pub fn zip(nom: &str, donnees: &[u8], horodatage: Moment) -> R<Vec<u8>> {
    use flate2::write::DeflateEncoder;
    use flate2::{Compression, Crc};
    use std::io::Write;

    // L'horodatage, entre 1980 et 2107 (ce qu'une date d'archive zip peut dire) ; autre chose se refuse.
    let Some((date, heure)) = socle::paris::ecrit::dos(horodatage.a_la_minute()) else {
        return Err(socle::refus!("L'horodatage de la DPAE ({}) ne tient pas dans une archive zip (années 1980 à 2107).", horodatage_dpae(horodatage)));
    };
    let mut crc = Crc::new();
    crc.update(donnees);
    let somme = crc.sum();
    let mut enc = DeflateEncoder::new(Vec::new(), Compression::default());
    enc.write_all(donnees).map_err(|e| refus(e.to_string()))?;
    let comprime = enc.finish().map_err(|e| refus(e.to_string()))?;
    let nom_octets = nom.as_bytes();
    let drapeau: u16 = if nom.is_ascii() { 0 } else { 0x800 };
    let u16_ = |v: &mut Vec<u8>, x: u16| v.extend_from_slice(&x.to_le_bytes());
    let u32_ = |v: &mut Vec<u8>, x: u32| v.extend_from_slice(&x.to_le_bytes());

    let mut z = Vec::new();
    // l'en-tete local
    u32_(&mut z, 0x0403_4b50);
    u16_(&mut z, 20);
    u16_(&mut z, drapeau);
    u16_(&mut z, 8);
    u16_(&mut z, heure);
    u16_(&mut z, date);
    u32_(&mut z, somme);
    u32_(&mut z, comprime.len() as u32);
    u32_(&mut z, donnees.len() as u32);
    u16_(&mut z, nom_octets.len() as u16);
    u16_(&mut z, 0);
    z.extend_from_slice(nom_octets);
    z.extend_from_slice(&comprime);
    // le repertoire central
    let debut_repertoire = z.len() as u32;
    u32_(&mut z, 0x0201_4b50);
    u16_(&mut z, 20 | (3 << 8)); // cree sous Unix
    u16_(&mut z, 20);
    u16_(&mut z, drapeau);
    u16_(&mut z, 8);
    u16_(&mut z, heure);
    u16_(&mut z, date);
    u32_(&mut z, somme);
    u32_(&mut z, comprime.len() as u32);
    u32_(&mut z, donnees.len() as u32);
    u16_(&mut z, nom_octets.len() as u16);
    u16_(&mut z, 0);
    u16_(&mut z, 0);
    u16_(&mut z, 0);
    u16_(&mut z, 0);
    u32_(&mut z, 0o100644 << 16);
    u32_(&mut z, 0);
    z.extend_from_slice(nom_octets);
    let taille_repertoire = z.len() as u32 - debut_repertoire;
    // la fin du repertoire
    u32_(&mut z, 0x0605_4b50);
    u16_(&mut z, 0);
    u16_(&mut z, 0);
    u16_(&mut z, 1);
    u16_(&mut z, 1);
    u32_(&mut z, taille_repertoire);
    u32_(&mut z, debut_repertoire);
    u16_(&mut z, 0);
    Ok(z)
}

/// Un enregistrement par contrat, groupes par salarie comme le faisait
/// CoolPaie. Ecrit aussi le .zip du meme nom : net-entreprises accepte les
/// deux, et CoolPaie deposait le zip.
pub fn ecrire(embauches: &[Embauche], chemin: &Path, p: &Parametres, zipper: bool) -> R<()> {
    if let Some(parent) = chemin.parent() {
        std::fs::create_dir_all(parent).map_err(|e| socle::echec::du_disque(&parent, &e))?;
    }
    let octets = contenu(embauches, p)?;
    std::fs::write(chemin, &octets).map_err(|e| socle::echec::du_disque(&chemin, &e))?;
    if zipper {
        let nom = match chemin.file_name() {
            Some(n) => n.to_string_lossy().into_owned(),
            None => {
                return Err(refus_avec(
                    socle::du_logiciel!("Le fichier de la DPAE n'a pas de nom."),
                    Lieu { chemin: Some(chemin.to_string_lossy().into_owned()), ..Lieu::default() },
                ))
            }
        };
        let mut cz = chemin.as_os_str().to_os_string();
        cz.push(".zip");
        std::fs::write(PathBuf::from(cz), zip(&nom, &octets, p.horodatage)?).map_err(|e| socle::echec::du_disque(&chemin, &e))?;
    }
    Ok(())
}

/// La nature de contrat de cette embauche.
fn nature_de(e: &Embauche) -> R<std::sync::Arc<natures::Nature>> {
    e.nature.proprietes()
}

/// LE LIEU DE NAISSANCE TEL QUE LA DPAE LE DECLARE : la fiche garde celui que la DSN ecrit, plus long que la zone ; il s'y
/// abrege (`LieuNaissance::tenu_dans`).
fn lieu_declare(s: &droit::fiche::SalarieDuContrat) -> R<String> {
    let (a, b) = champ("lieu_naissance");
    Ok(droit::fiche::LieuNaissance::tenu_dans(&normaliser(s.lieu_naissance.ecrite(&s, droit::fiche::CaseSalarie::LieuNaissance)?, &LIEU), b - a))
}

/// Texte a recopier si l'on prefere la saisie en ligne sur net-entreprises. L'heure d'embauche s'y dit `HHhMM`.
pub fn recapitulatif(embauches: &[Embauche]) -> R<String> {
    let mut lignes: Vec<String> = vec!["DPAE - à déclarer avant le début de chaque contrat".into(), String::new()];
    for e in embauches {
        let s = &e.salarie;
        let nat = nature_de(e)?;
        // Un permanent n'a ni terme ni spectacle : la nature du contrat le
        // situe, comme sur le bulletin (`calcul.Paie.__str__`). Ce texte se
        // recopie a la main dans la saisie en ligne -- il ne doit rien dire
        // que le fichier ne dise.
        let terme = match e.contrat.fin() {
            Some(fin) => format!(", fin prévue le {}", fin.jj_mm_aaaa()),
            None => ", sans terme".to_string(),
        };
        let ou = if let Some(sp) = &e.spectacle {
            format!(" - {}", sp.titre.ecrite(&sp, droit::fiche::CaseSpectacle::Titre)?)
        } else {
            String::new()
        };
        lignes.push(format!(
            "{} {} - né(e) le {} à {} ({})",
            s.nom.ecrite(&s, droit::fiche::CaseSalarie::Nom)?,
            s.prenom.ecrite(&s, droit::fiche::CaseSalarie::Prenom)?,
            s.date_naissance.exigee(&s, droit::fiche::CaseSalarie::DateNaissance)?.jj_mm_aaaa(),
            lieu_declare(s)?,
            s.departement_naissance.ecrite(&s, droit::fiche::CaseSalarie::DepartementNaissance)?
        ));
        lignes.push(match s.nir.portee() {
            Some(nir) => format!("  NIR {}{}", nir, s.nir_cle.ecrite(&s, droit::fiche::CaseSalarie::NirCle)?),
            None => "  NIR : aucun — cette DPAE vaut demande d'immatriculation (formalité IMMA)".to_string(),
        });
        let embauche = e.instant()?;
        lignes.push(format!("  Embauche le {} à {}{}", embauche.jour_de_paris().jj_mm_aaaa(), heure_minute(embauche, "h"), terme));
        lignes.push(format!("  Emploi : {} - {}{}", s.emploi.ecrite(&s, droit::fiche::CaseSalarie::Emploi)?, nat.libelle, ou));
        lignes.push(String::new());
    }
    Ok(lignes.join("\n"))
}

// ---------------------------------------------------------- les lecteurs

/// Les enregistrements d'un flux DPAE, 990 caracteres chacun.
///
/// Le Format 120 dit << 990 en incluant le saut de ligne >> : 989 caracteres
/// puis LF. C'est ce que porte le gabarit de CoolPaie, ce qu'on emet, et ce
/// que l'Urssaf renvoie dans le certificat de conformite (nature 41). On a
/// longtemps decrit ce fichier comme << colle bout a bout sans separateur >> :
/// le separateur est la, c'est le 990e caractere. Un CRLF ou un flux
/// reellement colle se lisent aussi ; le decoupage se fait sur le LF quand
/// chaque morceau fait 989 ou 990, en largeur fixe sinon.
pub fn lire_enregistrements(contenu: &str) -> Vec<Vec<char>> {
    let b = contenu.replace("\r\n", "\n");
    let morceaux: Vec<&str> = b.split('\n').filter(|l| !strip(l).is_empty()).collect();
    if !morceaux.is_empty() && morceaux.iter().all(|l| matches!(l.chars().count(), 989 | 990)) {
        return morceaux
            .iter()
            .map(|l| {
                let mut v: Vec<char> = l.chars().collect();
                v.resize(LONGUEUR, ' ');
                v
            })
            .collect();
    }
    let c: Vec<char> = b.chars().collect();
    (0..c.len() / LONGUEUR).map(|i| c[i * LONGUEUR..(i + 1) * LONGUEUR].to_vec()).collect()
}

fn tranche(r: &[char], a: usize, b: usize) -> String {
    r[a..b].iter().collect()
}

/// UN ENREGISTREMENT DPAE RELU : les zones (`CHAMPS`) qu'on en lit, chacune sans ses blancs ; a blanc, elle est vide.
#[derive(Debug, Clone, PartialEq)]
pub struct EnregistrementRelu {
    /// Ecrit `JJMMAAAAHHMM`, sans secondes, a Paris (`horodatage_relu`).
    pub horodatage: Option<Moment>,
    /// Le nom, le prenom, la date de naissance (ecrite `JJMMAAAA`) et le NIR : a blanc, le salarie n'avait pas de NIR
    /// (`ecrire`) ; rempli, c'est le NIR que nous avons ecrit.
    pub identite: IdentiteDeclaree,
    /// Ecrite `JJMMAAAA`.
    pub date_embauche: Option<Jour>,
    pub type_contrat: Option<droit::natures::TypeContratDpae>,
    /// Ecrite `JJMMAAAA`, la fin prevue du CDD.
    pub date_fin: Option<Jour>,
}

/// L'HORODATAGE D'UNE DPAE RELUE (D_CREATION, H_CREATION : `JJMMAAAAHHMM`), l'heure de Paris telle qu'ecrite : un texte
/// d'une autre forme, ou une heure qui n'existe pas a Paris, ne se lit pas.
fn horodatage_relu(h: &str) -> Option<Moment> {
    if h.len() != 12 || !h.is_ascii() {
        return None;
    }
    let heure = socle::piece::Zone::lue(&h[8..12], socle::piece::format::Hhmm).valeur()?;
    let j = socle::piece::Zone::lue(&h[..8], socle::piece::format::Jjmmaaaa).valeur()?;
    Moment::a_paris(j, heure).filter(|m| m.jour_de_paris() == j && m.heure_de_paris() == heure)
}

/// Chaque enregistrement par ses zones (`CHAMPS`) ; une zone NIR remplie qui n'est pas un NIR le refuse.
pub fn relire(contenu: &str) -> R<Vec<EnregistrementRelu>> {
    lire_enregistrements(contenu)
        .iter()
        .map(|r| {
            let zone = |nom: &str| {
                let (a, b) = champ(nom);
                Some(tranche(r, a, b).trim_matches(socle::texte::blanc).to_string()).filter(|v| !v.is_empty())
            };
            let nir = match zone("nir") {
                Some(n) => Some(droit::fiche::Nir::lire(&n).map_err(|e| e.reformuler(|p| format!("DPAE relue, zone NIR : {}", p)))?),
                None => None,
            };
            let type_contrat = match zone("type_contrat") {
                Some(t) => Some(droit::natures::TypeContratDpae::du_code(&t).ok_or_else(|| {
                    socle::refus!("DPAE relue, zone C_TYPE_CONTRAT : {} n'est pas un type de contrat du Format 120 (1 CDD, 2 CDI, 3 CTT).", socle::fichiers::repr(&t))
                })?),
                None => None,
            };
            // Une zone datee que nous avons ecrite, hors de sa forme : le fichier n'est pas le notre, il se refuse.
            let jour = |nom: &str| -> R<Option<Jour>> {
                match zone(nom) {
                    Some(t) => match socle::piece::Zone::lue(&t, socle::piece::format::Jjmmaaaa).valeur() {
                        Some(j) => Ok(Some(j)),
                        None => Err(socle::refus!("DPAE relue, zone {} : {} n'est pas une date JJMMAAAA.", nom, socle::fichiers::repr(&t))),
                    },
                    None => Ok(None),
                }
            };
            Ok(EnregistrementRelu {
                horodatage: match zone("horodatage") {
                    Some(h) => horodatage_relu(&h),
                    None => None,
                },
                identite: IdentiteDeclaree {
                    nom: zone("nom"),
                    prenoms: zone("prenom"),
                    naissance: jour("date_naissance")?.map(NaissanceDeclaree::du_jour),
                    nir,
                    ntt: None,
                },
                date_embauche: jour("date_embauche")?,
                type_contrat,
                date_fin: jour("date_fin")?,
            })
        })
        .collect()
}

/// Deux flux DPAE qui declarent la meme chose, a l'horodatage pres.
///
/// L'horodatage (D_CREATION, H_CREATION) est la minute ou le fichier a ete
/// ecrit : deux ecritures des memes embauches a deux minutes d'ecart ne
/// different que par lui. C'est ce qui permet de reprendre le fichier deja
/// ecrit -- et deja REPETE en test -- au lieu d'en poser un neuf, que la
/// repetition ne couvrirait plus.
pub fn meme_declaration(a: &str, b: &str) -> bool {
    let (x, y) = (lire_enregistrements(a), lire_enregistrements(b));
    if x.len() != y.len() || x.is_empty() {
        return false;
    }
    let (d0, f0) = champ("horodatage");
    x.iter().zip(&y).all(|(u, v)| u[..d0] == v[..d0] && u[f0..] == v[f0..])
}

// ----------------------------------------------- ce que l'Urssaf repond
// Les codes retour du Format 120 (onglet << Codes retour >>, v5.3 du
// 13/06/2013), recopies du PDF le 13/09/2026. L'Urssaf les rend a deux
// endroits : dans le bilan de conformite (nature 11, XML, <code>02</code>),
// et dans le certificat de conformite (nature 41), qui est NOTRE
// enregistrement renvoye avec ses zones de retour remplies.

droit::codes_fermes! {
    /// C_RET_AR_LOT, positions 76-77 : le traitement du message, « Sera renseigné par le système. 00 indique un
    /// traitement nominal » (Format 120, `atelier/reference/norme-dpae/v5.3_FormatDPAE_EMAIL.txt`, l. 165-173 ; la liste
    /// de l'onglet « Codes retour », l. 591-597).
    //
    // Code retour du lot : ce que le certificat de conformité dit du traitement du message (C_RET_AR_LOT, positions
    // 76-77) : 00 correct, 11, 15. `codes_fermes!`, avec son libellé ; un code hors de la liste refuse le certificat ;
    // à blanc, aucun ; que porte une ligne du certificat (un lot autre que correct est une anomalie de la pièce).
    CodeRetourDuLot, "Code retour du lot (C_RET_AR_LOT)", texte "Format 120 v5.3, onglet « Codes retour », PDF p. 9" {
        Correct = "00",
        CodeVersionIncorrect = "11",
        LongueurIncorrecte = "15",
    }
}

impl CodeRetourDuLot {
    /// Son libelle, mot pour mot (Format 120, `v5.3_FormatDPAE_EMAIL.pdf`, p. 9-10).
    pub fn libelle(self) -> &'static str {
        match self {
            CodeRetourDuLot::Correct => "Correct",
            CodeRetourDuLot::CodeVersionIncorrect => "Code version incorrect",
            CodeRetourDuLot::LongueurIncorrecte => "Longueur du message incorrecte",
        }
    }
}

droit::codes_fermes! {
    /// C_RETOUR_AR, positions 430-431 : chaque DPAE, « '00' DPAE enregistrée, '98' DPAE déjà existante. Pour tout autre
    /// code voir liste des codes retour » (Format 120, `atelier/reference/norme-dpae/v5.3_FormatDPAE_EMAIL.txt`,
    /// l. 359-368 ; la liste de l'onglet « Codes retour », dont chaque code et son libelle se lisent ensemble dans
    /// `v5.3_FormatDPAE_EMAIL.pdf`, p. 9-10 : la transcription en separe les colonnes).
    //
    // Code retour d'une DPAE : ce que le certificat de conformité dit de chaque DPAE (C_RETOUR_AR, positions 430-431
    // du Format 120) : 00 enregistrée, 98 déjà existante, 99 autre erreur, les codes d'anomalie. `codes_fermes!` sur
    // l'onglet « Codes retour » du Format 120, avec son libellé mot pour mot, PDF p. 9-10. Un code hors de la liste,
    // ou la zone à blanc, refuse le certificat ; que portent une ligne du certificat et la personne certifiée au
    // journal des envois.
    CodeRetourDpae, "Code retour de la DPAE (C_RETOUR_AR)", texte "Format 120 v5.3, onglet « Codes retour », PDF p. 9-10" {
        Enregistree = "00",
        SiretInvalide = "01",
        CodeUrssafInvalide = "02",
        CodeApeInvalide = "03",
        NomOuRaisonSocialeInvalide = "05",
        AdresseInvalide = "06",
        CodePostalInvalide = "07",
        CommuneInvalide = "08",
        CodeOrigineApplicationIncorrect = "11",
        CodeOrigineSaisieInvalide = "12",
        NomSalarieInvalide = "31",
        PrenomSalarieInvalide = "32",
        DateDeNaissanceInvalide = "33",
        LieuDeNaissanceInvalide = "34",
        EmbaucheInvalide = "35",
        NumeroDeSecuriteSocialeInvalide = "38",
        DateDeDeclarationInvalide = "39",
        HeureDeDeclarationInvalide = "40",
        SexeInvalide = "43",
        TypeDeContratInvalide = "44",
        CodeNafInvalidePourCtt = "45",
        FinDeCddInvalide = "46",
        DepartementDeNaissanceInvalide = "47",
        CodeMedecineDuTravailInvalide = "50",
        DejaExistante = "98",
        AutreErreur = "99",
    }
}

impl CodeRetourDpae {
    /// Son libelle, mot pour mot (Format 120, `v5.3_FormatDPAE_EMAIL.pdf`, p. 9-10).
    pub fn libelle(self) -> &'static str {
        match self {
            CodeRetourDpae::Enregistree => "Correct",
            CodeRetourDpae::SiretInvalide => "SIRET invalide - syntaxiquement incorrect",
            CodeRetourDpae::CodeUrssafInvalide => "Code URSSAF invalide - n’appartenant pas à la liste des Codes Urssaf",
            CodeRetourDpae::CodeApeInvalide => "Code APE invalide - n’appartenant pas à la liste des codes APE(NAF)",
            CodeRetourDpae::NomOuRaisonSocialeInvalide => "Nom ou raison sociale invalide – non renseignée ou caractères interdits",
            CodeRetourDpae::AdresseInvalide => "Adresse invalide - non renseignée",
            CodeRetourDpae::CodePostalInvalide => "Code postal invalide - ne comportant pas 5 caractères numériques",
            CodeRetourDpae::CommuneInvalide => "Commune invalide - non renseignée",
            CodeRetourDpae::CodeOrigineApplicationIncorrect => "Code origine application incorrect",
            CodeRetourDpae::CodeOrigineSaisieInvalide => "Code origine saisie invalide - non renseigné",
            CodeRetourDpae::NomSalarieInvalide => "Nom salarié invalide - non renseigné",
            CodeRetourDpae::PrenomSalarieInvalide => "Prénom salarié invalide - non renseigné",
            CodeRetourDpae::DateDeNaissanceInvalide => "Date de naissance salarié invalide - invraisemblable ou non renseignée",
            CodeRetourDpae::LieuDeNaissanceInvalide => "Lieu de naissance invalide - non renseigné",
            CodeRetourDpae::EmbaucheInvalide => "Date et/ou Heure d’embauche invalide - invraisemblable ou non renseignée",
            CodeRetourDpae::NumeroDeSecuriteSocialeInvalide => "Numéro de sécurité sociale invalide - invraisemblable, département inexistant,... (1)",
            CodeRetourDpae::DateDeDeclarationInvalide => "Date de déclaration invalide - invraisemblable ou non renseignée",
            CodeRetourDpae::HeureDeDeclarationInvalide => "Heure de déclaration invalide - invraisemblable ou non renseignée",
            CodeRetourDpae::SexeInvalide => "Sexe du salarié Invalide -différent de M ou F - non renseigné",
            CodeRetourDpae::TypeDeContratInvalide => "Type de contrat Invalide – différent de 1,2 ou 3 - non renseigné",
            CodeRetourDpae::CodeNafInvalidePourCtt => "Code NAF invalide pour le type de contrat CTT",
            CodeRetourDpae::FinDeCddInvalide => "Date de fin de CDD obligatoire pour un contrat CDD ou invalide (par ex. antérieure à la date d'embauche)",
            CodeRetourDpae::DepartementDeNaissanceInvalide => "Département de naissance invalide - non renseigné",
            CodeRetourDpae::CodeMedecineDuTravailInvalide => "Code médecine du travail invalide - non renseigné",
            CodeRetourDpae::DejaExistante => "DPAE déjà existante (nom, prénom, date naissance, heure & date embauche et siret)",
            CodeRetourDpae::AutreErreur => "Autre erreur (erreur concernant des données facultatives)",
        }
    }
}

/// CE QU'EST DEVENUE UNE DPAE DU CERTIFICAT DE CONFORMITE (nature 41), lu une fois dans son code retour et sa reference
/// de dossier (`lire_certificat`) :
/// - ENREGISTREE, sous son dossier : `00` ou `99`, avec une reference de dossier. Le `99` (« autre erreur, donnees
///   facultatives ») enregistre la DPAE mais signale une donnee facultative mal formee. Celui que portaient tous les
///   certificats depuis juin 2026, CoolPaie compris, venait de la periode d'essai (N_JJ_ESSAI) laissee a blanc : un CDDU
///   l'ecrit `000` et rend `00`. Un CDI ou un CDD, dont l'essai n'est pas connu, reste en 99 ;
/// - DEJA EXISTANTE : le `98` dit qu'une DPAE identique existait deja ; rien n'a ete cree, et les formalites restent a
///   N -- sur le second TEST des memes embauches. L'embauche est declaree quand meme, par la premiere. Le certificat
///   peut y porter un dossier (aucun : la zone a blanc) ;
/// - REFUSEE : tout autre code, ou un code qui enregistre sans reference de dossier ; le certificat peut aussi y porter
///   un dossier.
///
/// État d'une personne déclarée par DPAE : ce que le certificat de conformité dit qu'elle est devenue : enregistrée
/// sous son dossier (00 ou 99, avec R_DOSSIER), déjà existante (98), ou refusée (un autre code, ou un code qui
/// enregistre sans dossier). Lu une fois, à la lecture du certificat (`lire_certificat`) ; chaque état porte le dossier
/// que le certificat dit : l'enregistrée toujours, la déjà existante et la refusée quand il en dit un. Que portent une
/// ligne du certificat, la personne certifiée au journal des envois, qui l'écrit par sa forme (`etat`), l'état d'une
/// embauche déclarée (`EtatEmbauche::certifiee`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum EtatDeLaDpae {
    Enregistree { dossier: DossierDpae },
    DejaExistante { dossier: Option<DossierDpae> },
    Refusee { dossier: Option<DossierDpae> },
}

/// LE DOSSIER D'UNE DPAE : la reference sous laquelle l'Urssaf l'enregistre (R_DOSSIER, Format 120, positions 425-429),
/// lue dans le certificat sans ses blancs ; jamais vide. Il s'ecrit tel quel.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct DossierDpae(String);

impl DossierDpae {
    /// Le dossier que dit la zone R_DOSSIER, sans ses blancs ; aucun quand elle est a blanc.
    fn de_la_zone(zone: String) -> Option<DossierDpae> {
        match zone.is_empty() {
            true => None,
            false => Some(DossierDpae(zone)),
        }
    }

    /// Tel qu'il s'ecrit.
    pub fn texte(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for DossierDpae {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl TryFrom<String> for DossierDpae {
    type Error = socle::echec::Echec;
    fn try_from(s: String) -> R<DossierDpae> {
        DossierDpae::de_la_zone(s).ok_or_else(|| socle::refus!("Le dossier d'une DPAE (R_DOSSIER) n'est jamais vide."))
    }
}

impl From<DossierDpae> for String {
    fn from(d: DossierDpae) -> String {
        d.0
    }
}

impl EtatDeLaDpae {
    /// L'etat que le certificat dit par ce code retour et ce dossier (aucun : la zone a blanc).
    fn du_certificat(code: CodeRetourDpae, dit: Option<DossierDpae>) -> EtatDeLaDpae {
        match (code, dit) {
            (CodeRetourDpae::DejaExistante, dossier) => EtatDeLaDpae::DejaExistante { dossier },
            (CodeRetourDpae::Enregistree | CodeRetourDpae::AutreErreur, Some(dossier)) => EtatDeLaDpae::Enregistree { dossier },
            (_, dossier) => EtatDeLaDpae::Refusee { dossier },
        }
    }
}

/// Chaque zone que le certificat de conformite remplit, et sa zone du dessin (`DESSIN`).
pub const ZONES_RETOUR: [(&str, &str); 7] = [
    ("ret_ar_lot", "C_RET_AR_LOT"),
    ("dossier", "R_DOSSIER"), // la reference sous laquelle la DPAE est enregistree
    ("retour_ar", "C_RETOUR_AR"),
    ("certif", "I_CERTIF"), // donnees transmises pour la DADS (CRAM)
    ("imma", "I_IMMA"),     // demande d'immatriculation (CPAM)
    ("mt", "I_MT"),         // medecine du travail informee
    ("pmf5", "I_PMF5"),     // premiere embauche dans l'etablissement (CFE-Urssaf)
];
/// UNE FORMALITE QUE LE CERTIFICAT D'UNE DPAE DIT FAITE (`O` a sa zone) : I_CERTIF, I_IMMA, I_MT, I_PMF5, « Positionné
/// par le système » (Format 120, positions 971, 974, 975, 976 :
/// `atelier/reference/norme-dpae/v5.3_FormatDPAE_EMAIL.txt`, l. 503-530). Une liste de la norme, qui s'ecrit par son
/// nom sans `I_` (`CERTIF`, `IMMA`, `MT`, `PMF5`) ; le journal des envois la garde avec la personne certifiee.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum FormaliteDpae {
    Certif,
    Imma,
    Mt,
    Pmf5,
}

impl FormaliteDpae {
    /// Toutes, dans l'ordre de leurs zones.
    pub const TOUTES: [FormaliteDpae; 4] = [FormaliteDpae::Certif, FormaliteDpae::Imma, FormaliteDpae::Mt, FormaliteDpae::Pmf5];

    /// Sa zone du certificat (`ZONES_RETOUR`).
    fn zone(self) -> &'static str {
        match self {
            FormaliteDpae::Certif => "certif",
            FormaliteDpae::Imma => "imma",
            FormaliteDpae::Mt => "mt",
            FormaliteDpae::Pmf5 => "pmf5",
        }
    }
}

fn zone_retour(nom: &str) -> (usize, usize) {
    let (_, z) = ZONES_RETOUR.iter().find(|(n, _)| *n == nom).expect("zone de retour de la DPAE");
    zone_du_dessin(z)
}

/// Une DPAE du certificat de conformite (nature 41) : chaque zone telle que l'enregistrement la porte, sans ses blancs.
#[derive(Debug, Clone)]
pub struct LigneDuCertificat {
    /// Le nom, le prenom et le NIR : aucun quand sa zone est a blanc (une DPAE sans NIR la laisse ainsi, `ecrire`).
    pub identite: IdentiteDeclaree,
    /// Aucun quand la zone est a blanc.
    pub embauche: Option<Jour>,
    /// C_RETOUR_AR.
    pub code: CodeRetourDpae,
    /// Ce qu'elle est devenue, lu dans son code et R_DOSSIER (la reference sous laquelle elle est enregistree).
    pub etat: EtatDeLaDpae,
    /// Celles a O : CERTIF, IMMA, MT, PMF5.
    pub formalites: Vec<FormaliteDpae>,
    /// C_RET_AR_LOT ; aucun quand la zone est a blanc.
    pub lot: Option<CodeRetourDuLot>,
}

/// Le certificat de conformite (nature 41), DPAE par DPAE. Un retour de la norme se lit strictement : un NIR, un
/// jour d'embauche ou un code retour qui n'en sont pas refusent le certificat, comme un code retour a blanc ; une
/// autre zone a blanc reste vide.
pub fn lire_certificat(contenu: &str) -> R<Vec<LigneDuCertificat>> {
    let mut out = Vec::new();
    for r in lire_enregistrements(contenu) {
        let z = |k: &str| {
            let (a, b) = zone_retour(k);
            strip(&tranche(&r, a, b)).to_string()
        };
        let c = |k: &str| {
            let (a, b) = champ(k);
            strip(&tranche(&r, a, b)).to_string()
        };
        let emb = c("date_embauche");
        // Une DPAE correcte porte le code 0 (Format 120, onglet « Codes retour ») : a blanc, le certificat ne dit pas ce
        // qu'il en est, et rien ne le devine (regle 1).
        let code = match z("retour_ar").as_str() {
            "" => return Err(socle::refus!("Certificat de conformité des DPAE : il ne dit pas le code retour de la DPAE de {} (C_RETOUR_AR, positions 430-431, à blanc).", repr(&c("nom")))),
            k => match CodeRetourDpae::du_code(k) {
                Some(code) => code,
                None => return Err(socle::refus!("Certificat de conformité des DPAE : le code retour {} de la DPAE de {} n'est pas un code du Format 120 (C_RETOUR_AR, positions 430-431).", repr(k), repr(&c("nom")))),
            },
        };
        let lot = match z("ret_ar_lot").as_str() {
            "" => None,
            k => match CodeRetourDuLot::du_code(k) {
                Some(lot) => Some(lot),
                None => return Err(socle::refus!("Certificat de conformité des DPAE : le code retour du lot {} n'est pas un code du Format 120 (C_RET_AR_LOT, positions 76-77).", repr(k))),
            },
        };
        let embauche = match emb.as_str() {
            "" => None,
            jjmmaaaa => match socle::piece::Zone::lue(jjmmaaaa, socle::piece::format::Jjmmaaaa).valeur() {
                Some(j) => Some(j),
                None => return Err(socle::refus!("Certificat de conformité des DPAE : la date d'embauche {} n'est pas un jour (JJMMAAAA).", repr(jjmmaaaa))),
            },
        };
        let nir = match c("nir").as_str() {
            "" => None,
            n => Some(droit::fiche::Nir::lire(n).map_err(|e| e.reformuler(|p| format!("Certificat de conformité des DPAE : {}", p)))?),
        };
        let rempli = |t: String| Some(t).filter(|t| !t.is_empty());
        out.push(LigneDuCertificat {
            identite: IdentiteDeclaree { nom: rempli(c("nom")), prenoms: rempli(c("prenom")), naissance: None, nir, ntt: None },
            embauche,
            code,
            etat: EtatDeLaDpae::du_certificat(code, DossierDpae::de_la_zone(z("dossier"))),
            formalites: FormaliteDpae::TOUTES.into_iter().filter(|f| z(f.zone()) == "O").collect(),
            lot,
        });
    }
    Ok(out)
}

// ------------------------------------------------------------------ tests

#[cfg(test)]
mod tests {
    use super::*;
    use droit::natures::NatureDeContrat as N;
    use disque::fichiers::dossier_du_code;

    /// Le jour que le test ecrit (`AAAA-MM-JJ`), lu par sa forme.
    fn j(ecrit: &str) -> Jour {
        socle::forme::lire_texte(&format!("\"{}\"", ecrit), "le jour du test").unwrap()
    }

    /// Le gabarit neutre livre avec le logiciel.
    fn neutre() -> Vec<char> {
        let octets = std::fs::read(dossier_du_code().join("modeles").join(NOM_GABARIT)).unwrap();
        octets.iter().map(|&o| o as char).collect::<String>().chars().take(LONGUEUR).collect()
    }

    /// Un salarie inventé (le NIR porte `999`, la marque des numeros inventes).
    const SALARIE: &str = r#"{"nom": "Dupont", "prenom": "Alice", "nir": "2850375999001", "nir_cle": "42",
        "date_naissance": "1985-03-07", "lieu_naissance": "Tours", "departement_naissance": "37", "emploi": "Comedienne"}"#;

    /// Le meme, sans NIR, le sexe dit par la fiche.
    const SALARIE_SANS_NIR: &str = r#"{"nom": "Dupont", "prenom": "Alice", "sexe": "1",
        "date_naissance": "1985-03-07", "lieu_naissance": "Tours", "departement_naissance": "37", "emploi": "Comedienne"}"#;

    fn embauche_de(fiche: &str, nature: N, fin: Option<Jour>) -> Embauche {
        Embauche {
            salarie: droit::fiche::SalarieDuContrat::sans_carte(droit::fiche::FicheSalarie {
                id: droit::contexte::IdSalarie::lire("DUPONT").unwrap(),
                champs: socle::forme::lire_texte(fiche, "la fiche du test").unwrap(),
            }),
            contrat: PeriodeOuverte::du(j("2026-10-01"), fin).unwrap(),
            nature,
            spectacle: None,
            periode_essai: None,
        }
    }

    fn embauche(nature: N, fin: Option<Jour>) -> Embauche {
        embauche_de(SALARIE, nature, fin)
    }

    const ENTREPRISE: &str = r#"{"siret": "12345691500016", "nic": "00016", "raison_sociale": "Compagnie Fictive des Marionnettes d'Orléans",
        "adresse": "1, rue Fictive", "code_postal": "45000", "commune": "Orléans", "naf": "9001Z", "medecine_travail": "MT542",
        "declarant_dsn": {"tel": "01 02 03 04 05"}"#;

    fn entreprise_de(fiche: &str) -> EntrepriseDuDocument {
        let fiche = socle::forme::lire_texte(fiche, "la fiche du test").unwrap();
        EntrepriseDuDocument { fiche, gabarits: std::env::temp_dir().join("puppetpaie-dpae-sans-gabarits") }
    }

    fn entreprise() -> EntrepriseDuDocument {
        entreprise_de(&format!("{}}}", ENTREPRISE))
    }

    fn chemins() -> Chemins {
        Chemins {
            defaut: dossier_du_code().join("modeles").join(NOM_GABARIT),
            poste: std::env::temp_dir().join("puppetpaie-dpae-sans-poste"),
        }
    }

    fn parametres<'a>(ent: Option<&'a EntrepriseDuDocument>, code: Option<CodeUrssafDpae>, chemins: &'a Chemins) -> Parametres<'a> {
        Parametres { horodatage: socle::piece::Zone::lue("2026-10-03T14:07:00", socle::piece::format::InstantIso).valeur().unwrap(), code_urssaf: code, ent, chemins }
    }

    fn enr(e: &Embauche, ent: Option<&EntrepriseDuDocument>, code: Option<&str>) -> R<String> {
        let c = chemins();
        let code = match code {
            Some(brut) => Some(code_urssaf_saisi(brut)?),
            None => None,
        };
        enregistrements(std::slice::from_ref(e), &parametres(ent, code, &c)).map(|mut v| v.remove(0))
    }

    fn zone(texte: &str, nom: &str) -> String {
        let (a, b) = champ(nom);
        texte.chars().skip(a).take(b - a).collect()
    }

    // ---- les zones du Format 120 (`atelier/reference/norme-dpae/v5.3_FormatDPAE_EMAIL.txt`)

    #[test]
    fn un_cdd_sans_terme_est_refuse_ici_et_non_par_l_urssaf() {
        let e = embauche(N::Cdd, None);
        let m = enr(&e, None, None).unwrap_err().phrase;
        assert!(m.contains("date de fin"), "{}", m);
        // Avec son terme, il part, type 1 (CDD) et date de fin dans la case.
        let e = embauche(N::Cdd, Some(j("2026-12-31")));
        let t = enr(&e, None, None).unwrap();
        assert_eq!(zone(&t, "type_contrat"), "1");
        assert_eq!(zone(&t, "date_fin"), "31122026");
    }

    #[test]
    fn un_cdi_est_declare_a_duree_indeterminee_sans_terme() {
        let e = embauche(N::Cdi, None);
        let t = enr(&e, None, None).unwrap();
        assert_eq!(zone(&t, "type_contrat"), "2");
        assert_eq!(zone(&t, "date_fin"), " ".repeat(8));
        // Une fin portee par un CDI n'est pas declaree : il n'a pas de terme.
        let e = embauche(N::Cdi, Some(j("2026-12-31")));
        assert_eq!(zone(&enr(&e, None, None).unwrap(), "date_fin"), " ".repeat(8));
    }

    #[test]
    fn un_cdd_d_usage_est_un_cdd_avec_terme() {
        let e = embauche(N::CdduSpectacle, Some(j("2026-10-05")));
        let t = enr(&e, None, None).unwrap();
        assert_eq!(zone(&t, "type_contrat"), "1");
        assert_eq!(zone(&t, "date_fin"), "05102026");
        assert_eq!(t.chars().count(), LONGUEUR);
    }

    #[test]
    fn les_zones_du_salarie() {
        let e = embauche(N::Cdi, None);
        let t = enr(&e, None, Some("117")).unwrap();
        assert_eq!(zone(&t, "horodatage"), "031020261407");
        assert_eq!(zone(&t, "code_urssaf"), "117");
        assert_eq!(zone(&t, "nom").trim_end(), "DUPONT");
        assert_eq!(zone(&t, "prenom").trim_end(), "ALICE");
        assert_eq!(zone(&t, "nir"), "2850375999001");
        assert_eq!(zone(&t, "date_naissance"), "07031985");
        assert_eq!(zone(&t, "lieu_naissance").trim_end(), "TOURS");
        assert_eq!(zone(&t, "date_embauche"), "01102026");
        assert_eq!(zone(&t, "heure_embauche"), "0800");
        assert_eq!(zone(&t, "sexe"), "F");
        assert_eq!(zone(&t, "dept_naissance"), "37");
        // Un nom que la DSN ecrit entier (30 caracteres) s'abrege pour cette zone de 24 : ST, puis la coupe, qui
        // laisse distincts deux villages voisins.
        for (lieu, ecrit) in [
            ("SAINT-MARTIN-LA-PATROUILLE", "ST-MARTIN-LA-PATROUILLE"),
            ("GOUDELANCOURT-LES-PIERREPONT", "GOUDELANCOURT-LES-PIERRE"),
            ("GOUDELANCOURT-LES-BERRIEUX", "GOUDELANCOURT-LES-BERRIE"),
            ("CHALON-SUR-SAONE", "CHALON-SUR-SAONE"),
        ] {
            let e = embauche_de(&SALARIE.replace("Tours", lieu), N::Cdi, None);
            assert_eq!(zone(&enr(&e, None, None).unwrap(), "lieu_naissance").trim_end(), ecrit);
        }
    }

    #[test]
    fn sans_nir_la_zone_reste_a_blanc_et_le_sexe_vient_de_la_fiche() {
        let t = enr(&embauche_de(SALARIE_SANS_NIR, N::Cdi, None), None, None).unwrap();
        assert_eq!(zone(&t, "nir"), " ".repeat(13));
        assert_eq!(zone(&t, "sexe"), "M");
    }

    #[test]
    fn le_code_urssaf_doit_etre_bien_forme_et_exister() {
        let e = embauche(N::Cdi, None);
        let a = enr(&e, None, Some("11")).unwrap_err().a_part.as_ref().and_then(socle::echec::APart::lieu).cloned().expect("le refus nomme sa case");
        assert!(a.cle.as_deref() == Some("code_urssaf") && a.detail.as_deref().is_some_and(|d| d.contains("'11'")), "{:?}", a);
        let m = enr(&e, None, Some("abc")).unwrap_err().phrase;
        assert!(m.contains("3 chiffres"), "{}", m);
        let a = enr(&e, None, Some("999")).unwrap_err().a_part.as_ref().and_then(socle::echec::APart::lieu).cloned().expect("le refus nomme sa case");
        assert!(a.cle.as_deref() == Some("code_urssaf") && a.detail.as_deref().is_some_and(|d| d.contains("'999'")), "{:?}", a);
        enr(&e, None, Some(" 117 ")).unwrap();
        // Sans code, celui du gabarit reste.
        let t = enr(&e, None, None).unwrap();
        assert_eq!(zone(&t, "code_urssaf"), neutre()[133..136].iter().collect::<String>());
    }

    /// La DPAE d'un salarie d'un autre etablissement va a l'Urssaf « dans le ressort territorial duquel est situe
    /// l'etablissement devant employer le salarie » (code du travail, R. 1221-3, 1°,
    /// `atelier/reference/sources/code-du-travail/xml/R1221-3.xml`) ; celle du siege garde le code de la fiche.
    #[test]
    fn la_dpae_d_un_autre_etablissement_va_a_l_urssaf_de_son_territoire() {
        let ent = entreprise_de(&format!(
            r#"{}, "siren": "123456915", "etablissements": [{{"nic": "00024", "adresse": "8 RUE DE LA FONDERIE", "code_postal": "44000", "commune": "NANTES"}}]}}"#,
            ENTREPRISE
        ));
        let nantes = crate::urssaf::base().unwrap().du_departement("44").unwrap();
        let mut e = embauche(N::Cdi, None);
        e.salarie.etablissement = Some(droit::fiche::Nic::lire("00024").unwrap());
        let t = enr(&e, Some(&ent), Some("117")).unwrap();
        assert_eq!(zone(&t, "code_urssaf"), nantes.as_str());
        let t = enr(&embauche(N::Cdi, None), Some(&ent), Some("117")).unwrap();
        assert_eq!(zone(&t, "code_urssaf"), "117");
    }

    #[test]
    fn l_employeur_vient_de_la_fiche_entreprise() {
        let ent = entreprise();
        let e = embauche(N::Cdi, None);
        let t = enr(&e, Some(&ent), Some("117")).unwrap();
        let ch = |nom: &str| {
            let (a, b) = zone_employeur(nom);
            t.chars().skip(a).take(b - a).collect::<String>()
        };
        assert_eq!(ch("siret"), "12345691500016");
        // La raison sociale en deux lignes coupees entre deux mots (L_RAISON_SOC_1 et _2), sans l'apostrophe que la zone
        // n'admet pas ; l'adresse garde sa virgule (L_ADR_EMP_1, l. 269-270).
        assert_eq!(ch("raison_sociale").trim_end(), "COMPAGNIE FICTIVE DES");
        assert_eq!(ch("raison_sociale_2").trim_end(), "MARIONNETTES D ORLEANS");
        assert_eq!(ch("adresse").trim_end(), "1, RUE FICTIVE");
        assert_eq!(ch("code_postal"), "45000");
        assert_eq!(ch("commune").trim_end(), "ORLEANS");
        assert_eq!(ch("tel"), "0102030405 ");
        assert_eq!(ch("naf"), "9001Z");
        assert_eq!(ch("medecine_travail"), "     MT542");
    }

    /// Chaque zone a son jeu (« Caractères autorisés », `norme-dpae/v5.3_FormatDPAE_EMAIL.txt`, l. 256, 269-270, 300,
    /// 331-332).
    #[test]
    fn normaliser_ne_garde_que_ce_que_le_format_120_admet_dans_la_zone() {
        assert_eq!(normaliser("Théâtre de l'Œuvre & Cie - Ça", &RAISON_SOCIALE), "THEATRE DE L UVRE & CIE - CA");
        assert_eq!(normaliser("Strauß Łukasz", &RAISON_SOCIALE), "STRAU UKASZ");
        assert_eq!(normaliser("Nguyễn Thị Hồng", &RAISON_SOCIALE), "NGUYEN THI HONG");
        assert_eq!(normaliser("ﬁn ½ ™ Ａｂ² \u{a0}x", &RAISON_SOCIALE), "FIN 12 TM AB2  X");
        assert_eq!(normaliser("12, r. de l'Œuvre/2 & 3", &RAISON_SOCIALE), "12  R  DE L UVRE 2 & 3");
        assert_eq!(normaliser("12, r. de l'Œuvre/2 & 3", &ADRESSE), "12, R. DE L'UVRE 2 & 3");
        assert_eq!(normaliser("12, r. de l'Œuvre/2 & 3", &IDENTITE), "    R. DE L UVRE   &  ");
        assert_eq!(normaliser("12, r. de l'Œuvre/2 & 3", &LIEU), "12, R. DE L'UVRE 2   3");
        assert_eq!(normaliser("", &ADRESSE), "");
    }

    #[test]
    fn un_cddu_ecrit_000_en_periode_d_essai_les_autres_la_laissent_a_blanc() {
        let e = embauche(N::CdduSpectacle, Some(j("2026-10-05")));
        assert_eq!(zone(&enr(&e, None, None).unwrap(), "jours_essai"), "000");
        let e = embauche(N::Cdi, None);
        assert_eq!(zone(&enr(&e, None, None).unwrap(), "jours_essai"), "   ");
        let e = embauche(N::Cdd, Some(j("2026-12-31")));
        assert_eq!(zone(&enr(&e, None, None).unwrap(), "jours_essai"), "   ");
    }

    // ---- le latin-1 et le .zip

    #[test]
    fn un_caractere_hors_latin_1_se_refuse() {
        // Le fichier DPAE s'ecrit en latin-1 : ce qui n'y entre pas se refuse, rien ne se perd en route.
        assert_eq!(en_latin1("caf\u{e9}").unwrap(), b"caf\xe9");
        for t in ["ab\u{178}c", "a\u{178}\u{178}\u{1f600}", "\u{1f600}"] {
            assert!(en_latin1(t).is_err(), "{:?}", t);
        }
    }

    // ---- les lecteurs du retour au Format 120 (`atelier/reference/norme-dpae/v5.3_FormatDPAE_EMAIL.txt`)

    fn flux(n: usize, f: impl Fn(&mut Vec<char>, usize)) -> String {
        let mut out = String::new();
        for i in 0..n {
            let mut r = vec![' '; LONGUEUR - 1];
            f(&mut r, i);
            out.extend(r);
            out.push('\n');
        }
        out
    }

    fn poser_texte(r: &mut Vec<char>, a: usize, t: &str) {
        for (i, c) in t.chars().enumerate() {
            r[a + i] = c;
        }
    }

    #[test]
    fn un_flux_se_decoupe_a_989_ou_990_caracteres_ou_en_largeur_fixe() {
        let deux = flux(2, |r, _| r[0] = 'X');
        assert_eq!(deux.chars().count(), 2 * LONGUEUR);
        assert_eq!(lire_enregistrements(&deux).len(), 2);
        // CRLF
        assert_eq!(lire_enregistrements(&deux.replace('\n', "\r\n")).len(), 2);
        // colle bout a bout, sans separateur
        let colle: String = deux.replace('\n', " ");
        assert_eq!(lire_enregistrements(&colle).len(), 2);
        // 989 caracteres seuls
        let sans_lf = deux.trim_end_matches('\n').to_string();
        assert_eq!(lire_enregistrements(&sans_lf).len(), 2);
        assert!(lire_enregistrements(&sans_lf).iter().all(|r| r.len() == LONGUEUR));
        // rien, ou des blancs : rien
        assert!(lire_enregistrements("").is_empty());
        assert!(lire_enregistrements("\n  \n").is_empty());
        // un morceau de longueur quelconque : le decoupage fixe
        assert_eq!(lire_enregistrements(&format!("{}x", colle)).len(), 2);
    }

    #[test]
    fn le_certificat_rend_le_dossier_le_code_et_les_formalites() {
        let f = flux(4, |r, i| {
            poser_texte(r, 283, "DUPONT");
            poser_texte(r, 412, "01102026");
            poser_texte(r, 75, "00");
            match i {
                0 => {
                    poser_texte(r, 424, "D1234");
                    poser_texte(r, 429, "99");
                    poser_texte(r, 970, "O");
                    poser_texte(r, 974, "O");
                }
                1 => {
                    poser_texte(r, 424, "111AL");
                    poser_texte(r, 429, "98");
                    poser_texte(r, 973, "O");
                }
                2 => poser_texte(r, 429, "38"),
                _ => {
                    poser_texte(r, 75, "11");
                    poser_texte(r, 429, "00");
                }
            }
        });
        let c = lire_certificat(&f).unwrap();
        assert_eq!(c.len(), 4);
        assert_eq!(c[0].embauche.map(|j| j.iso()).as_deref(), Some("2026-10-01"));
        assert_eq!(c[0].code, CodeRetourDpae::AutreErreur);
        assert_eq!(c[0].code.libelle(), "Autre erreur (erreur concernant des données facultatives)");
        assert_eq!(c[0].etat, EtatDeLaDpae::Enregistree { dossier: DossierDpae("D1234".into()) });
        assert_eq!(c[0].formalites, [FormaliteDpae::Certif, FormaliteDpae::Mt]);
        // 98 : deja existante, et pas enregistree ; le dossier que le certificat dit se garde
        assert_eq!(c[1].code, CodeRetourDpae::DejaExistante);
        assert_eq!(c[1].etat, EtatDeLaDpae::DejaExistante { dossier: Some(DossierDpae("111AL".into())) });
        assert_eq!(c[1].formalites, [FormaliteDpae::Imma]);
        // un refus de la DPAE (38)
        assert_eq!(c[2].code, CodeRetourDpae::NumeroDeSecuriteSocialeInvalide);
        assert_eq!(c[2].etat, EtatDeLaDpae::Refusee { dossier: None });
        // un lot en erreur ; le code `00` sans dossier n'est pas enregistre
        assert_eq!(c[3].lot, Some(CodeRetourDuLot::CodeVersionIncorrect));
        assert_eq!(c[3].etat, EtatDeLaDpae::Refusee { dossier: None });
        // un code inconnu du Format 120 refuse le certificat
        let e = lire_certificat(&flux(1, |r, _| poser_texte(r, 429, "77"))).unwrap_err();
        assert!(e.phrase.contains("77") && e.phrase.contains("C_RETOUR_AR"), "{}", e.phrase);
        // un code retour a blanc aussi : le certificat ne dit pas ce qu'il en est de la DPAE
        let e = lire_certificat(&flux(1, |_, _| {})).unwrap_err();
        assert!(e.phrase.contains("à blanc"), "{}", e.phrase);
    }

    #[test]
    fn deux_flux_qui_ne_different_que_par_l_horodatage_declarent_la_meme_chose() {
        let a = flux(2, |r, _| poser_texte(r, 283, "DUPONT"));
        let b = flux(2, |r, _| {
            poser_texte(r, 283, "DUPONT");
            poser_texte(r, 121, "031020261407");
        });
        assert!(meme_declaration(&a, &b));
        let autre = flux(2, |r, i| poser_texte(r, 283, if i == 1 { "DURAND" } else { "DUPONT" }));
        assert!(!meme_declaration(&a, &autre));
        assert!(!meme_declaration(&a, &flux(1, |r, _| poser_texte(r, 283, "DUPONT"))));
        assert!(!meme_declaration("", ""));
    }

    // ---- le service

    #[test]
    fn les_tables_n_ont_ni_trou_ni_recouvrement() {
        // Le dessin va de 1 a 989, zone apres zone ; chaque zone ecrite y est.
        assert_eq!(DESSIN[0].debut, 1);
        for w in DESSIN.windows(2) {
            assert_eq!(w[0].fin + 1, w[1].debut, "{} puis {}", w[0].nom, w[1].nom);
        }
        assert_eq!(DESSIN[DESSIN.len() - 1].fin, LONGUEUR - 1);
        for (nom, _, _) in CHAMPS {
            champ(nom);
        }
        for (nom, _) in EMPLOYEUR {
            zone_employeur(nom);
        }
        for (nom, _) in ZONES_RETOUR {
            zone_retour(nom);
        }
        // « Réservé », 393-412, « 20 blancs », apres le lieu de naissance.
        assert_eq!(reserve_apres_lieu(), (392, 412));
        assert_eq!(CodeRetourDpae::TOUS.len(), 26);
    }
}
