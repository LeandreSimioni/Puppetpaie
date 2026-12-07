//! Le numero d'ordre (S20.G00.05.004) du prochain signalement, LA PLATE-FORME FAISANT FOI.
//!
//! POURQUOI. Le journal d'un dossier (`journal/depots.jsonl`) ne connait que ce que CE dossier a depose ; la plate-forme se
//! souvient de tout, par SIRET, essais compris. Cahier technique DSN 2026.1, §1.4.3.2, p. 14 : « Quand un signalement
//! d'evenement de type normal a ete accepte pour un SIRET employeur et un numero d'ordre de la declaration donne, il n'est
//! pas possible d'emettre un deuxieme signalement d'evenement de type normal avec le meme SIRET employeur et le meme
//! numero d'ordre » ; p. 136 : pour un signalement, l'ordre « ne doit pas etre remis a zero afin qu'il soit unique quel
//! que soit le mois d'emission ». Un dossier au journal vide peut donc proposer un ordre deja pris : la plate-forme le
//! refuse alors (B1-208-10).
//!
//! CE QUE LA PLATE-FORME DIT. Seul le bilan de nature 11 (certificat ou bilan d'anomalies) porte l'ordre, avec la nature,
//! le type, le SIREN ; ni salarie, ni contrat (`retours::declarations_du_bilan`). Les documents se purgent a TROIS MOIS
//! (guide d'implementation de l'API DSN v6.8, §8.2, p. 93, `atelier/reference/sources/gip-mds-api-dsn/`) : on releve donc
//! les trois derniers mois, et ce qui est plus ancien n'est plus que dans nos archives (`retours/`) et le journal.
//!
//! LE PLUS GRAND DES DEUX, ESSAIS ET REELS ENSEMBLE. Un signalement s'ecrit une fois et part en test puis en reel
//! (la repetition, `depot_acte::exiger_repetition`) au meme ordre ; la base d'essai et la base reelle sont distinctes.
//! L'ordre doit donc etre libre dans les deux : on prend le plus grand de tous. Qu'une sequence reelle
//! saute des numeros, aucun texte ne l'interdit : p. 15, « Il ne sera pas possible d'integrer une annule et remplace de
//! rang inferieur au precedent envoi », et le rang se compare (B1-208-11, « inferieur (ou egal) au dernier ordre
//! accepte ») ; trop grand ne coute rien, trop petit est refuse (INFERENCE de ces deux textes). Tous SIRET de l'entreprise
//! confondus : trop grand ne coute rien.
//!
//! SANS RESEAU, OU SANS MOT DE PASSE, le journal et les bilans deja archives decident, et l'avertissement le dit : jamais
//! en silence. Une compagnie fictive n'a pas de plate-forme : ses envois sont joues, son journal est la seule
//! memoire, rien n'est a dire.

use droit::fiche::Lue as _;
use std::path::{Path, PathBuf};

use crate::retours::IdDeFlux;

use droit::contexte::Contexte;
use droit::fiche::Siren;
use droit::nature_declaration::NatureDeLaDeclaration;
use socle::mode::Mode;
use droit::natures::NumeroDOrdre;
use socle::echec::{erreur, Classe};
use crate::branchement::Branchement;
use crate::releve_retours::{self, Client};
use crate::suites::Suites;
use socle::echec::Echec;
use socle::mois::Mois;
use socle::paris::Moment;

/// Trois mois de releve : « Les retours disponibles au téléchargement ont une période de rétention de 3 mois par le SI
/// DSN » (`atelier/reference/sources/gip-mds-api-dsn/gip-mds-guide-implementation-api-dsn-v6.8-20260706.txt`
/// l. 5115-5116). Une inference : 92 jours couvrent trois mois, quels qu'ils soient (31 + 31 + 30).
pub const JOURS_DE_RELEVE: std::time::Duration = socle::temps::jours_de_24_heures(92);

/// Ce que le moteur sait du dernier ordre pris, et ce qu'il doit en dire.
#[derive(Debug, Clone)]
pub struct OrdreConnu {
    /// Le plus grand ordre de signalement connu, aucun s'il n'y en a pas : le prochain signalement part au suivant
    /// (`NumeroDOrdre::suivant`).
    pub dernier: Option<NumeroDOrdre>,
    /// Ce que l'appelant affiche avec le fichier ecrit : la plate-forme qui n'a pas repondu, ou un ordre qu'elle
    /// connaissait et que le journal ignorait.
    pub avertissements: Vec<String>,
}

/// Le SIREN de l'entreprise : `siren`, sinon les neuf premiers chiffres du `siret` ; sans l'un ni l'autre, le refus
/// nomme `siren`.
fn siren(ent: &droit::fiche::ChampsEntreprise) -> Result<Siren, Echec> {
    match (ent.siren.dite(), ent.siret.dite()) {
        (Some(s), _) => Ok(s.clone()),
        (None, Some(siret)) => Ok(siret.siren()),
        (None, None) => Err(socle::fichiers::manque("siren")),
    }
}

/// Le plus grand ordre des signalements (natures 04, 05, 07, 08) que les bilans de nature 11 archives dans `retours/`
/// declarent pour ce SIREN, essais et reels, acceptes ou non ; et le flux qui le porte. Le flux se lit dans le nom de
/// l'archive (`AAAAMMJJ-hhmmss_nature11_<flux>[~cle].<ext>`, `releve_retours::flux_de_l_archive`) ; `sansflux`, ou un
/// nom qui n'en porte pas un de la forme d'un flux, n'en dit aucun.
pub fn dernier_ordre_des_bilans(racine: &Path, siren: &Siren) -> Result<Option<(NumeroDOrdre, Option<IdDeFlux>)>, Echec> {
    let mut dernier: Option<(NumeroDOrdre, Option<IdDeFlux>)> = None;
    for (nom, p) in bilans_archives(racine)? {
        let octets = socle::fichiers::octets(&p).map_err(|e| socle::echec::du_disque(&p, &e).reclasser(Classe::Disque))?;
        let Some(flux) = crate::releve_retours::flux_de_l_archive(&nom) else { continue };
        let flux = Some(flux).filter(|f| *f != "sansflux").and_then(IdDeFlux::lu);
        for d in crate::retours::declarations_du_bilan(&octets)? {
            let signalement = d.nature_declaration.is_some_and(NatureDeLaDeclaration::signalement_envoye);
            if !signalement || d.siren.as_ref() != Some(siren) {
                continue;
            }
            let Some(o) = d.ordre else { continue };
            if dernier.as_ref().is_none_or(|(m, _)| o > *m) {
                dernier = Some((o, flux.clone()));
            }
        }
    }
    Ok(dernier)
}

/// Les bilans (nature 11) archives dans `retours/`, par nom (`releve_retours::archiver_retour`) ; aucun sans dossier des retours.
fn bilans_archives(racine: &Path) -> Result<Vec<(String, std::path::PathBuf)>, Echec> {
    let dossier = racine.join(crate::retours::RETOURS);
    let lecture = match std::fs::read_dir(&dossier) {
        Ok(l) => l,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(socle::echec::du_disque(&dossier, &e).reclasser(Classe::Disque)),
    };
    let mut noms = Vec::new();
    for e in lecture {
        let nom = e.map_err(|x| socle::echec::du_disque(&dossier, &x).reclasser(Classe::Disque))?.file_name().to_string_lossy().into_owned();
        let p = dossier.join(&nom);
        if crate::retours::archive_de_nature(&nom, crate::retours::NatureDuRetour::CertificatDeConformite) && p.is_file() {
            noms.push((nom, p));
        }
    }
    noms.sort();
    Ok(noms)
}

/// Le plus grand ordre des signalements d'ESSAI que ce dossier a deposes (`detail.ordre` des lignes `dsn` en test) :
/// la base d'essai les garde, et le meme fichier part ensuite en reel. Une ligne qui ne dit pas son ordre n'en donne pas.
fn dernier_ordre_des_essais(racine: &Path) -> Result<Option<NumeroDOrdre>, Echec> {
    let lignes = crate::journal::lire(racine, Some(crate::journal::Acte::Dsn), None, Some(Mode::Test)).map_err(|m| m.reclasser(Classe::Refuse))?;
    let mut dernier = None;
    for e in lignes.iter().filter_map(crate::journal::Ligne::dsn) {
        if !e.detail.nature_declaration.is_some_and(NatureDeLaDeclaration::signalement_envoye) {
            continue;
        }
        dernier = dernier.max(e.detail.ordre);
    }
    Ok(dernier)
}

/// Le debut des trois mois que la plate-forme garde (`JOURS_DE_RELEVE`), avant `fin`.
fn trois_mois_avant(fin: Moment) -> Result<Moment, Echec> {
    fin.moins_duree(JOURS_DE_RELEVE).ok_or_else(|| socle::echec::refus(socle::date::HORS_CALENDRIER))
}

/// Le releve avant l'ordre d'un SIGNALEMENT : les trois mois que la plate-forme garde. Son ordre ne se remet jamais a
/// zero (cahier technique DSN 2026.1, p. 136) : tout bilan encore publie peut le porter.
pub fn depuis_trois_mois() -> Result<Moment, Echec> {
    trois_mois_avant(socle::temps::secondes())
}

/// Le releve avant l'ordre d'un essai de MENSUELLE : depuis minuit (heure de Paris) le premier jour de `mois`, jamais
/// plus loin que les trois mois que la plate-forme garde.
pub fn depuis_le_mois(mois: Mois) -> Result<Moment, Echec> {
    let premier = Moment::a_paris(mois.premier_jour(), socle::paris::HeureDuJour::MINUIT).ok_or_else(|| socle::echec::refus(socle::date::HORS_CALENDRIER))?;
    Ok(premier.max(depuis_trois_mois()?))
}

/// LES BILANS A CHERCHER avant d'ecrire un ordre, signalement ou essai de mensuelle : les BILANS (nature 11, les seuls
/// retours que l'ordre lit : `dernier_ordre_des_bilans`, `dernier_ordre_des_mensuelles`) publies depuis `debut`
/// (`depuis_trois_mois`, `depuis_le_mois` ; ce qui l'a empeche de se dire, sinon), pour que les bilans archives que
/// l'ordre lit ensuite disent ce que la plate-forme sait. `client` : le client de la consultation net-entreprises ; aucun,
/// la plate-forme ne se lit pas et cela se dit. Les autres retours attendent le releve de toutes les natures.
pub struct BilansAChercher {
    pub racine: PathBuf,
    pub branchement: Branchement,
    pub client: Option<Client>,
    pub debut: Result<Moment, Echec>,
}

/// LES BILANS RAPPORTES DE LA PLATE-FORME (`BilansAChercher::aller`), a ranger avant de lire l'ordre (`LesBilans::ranger`).
pub struct LesBilans(Bilans);

enum Bilans {
    /// Une compagnie fictive : organismes simules, aucune plate-forme, rien a dire.
    SansPlateforme,
    /// Ce que la plate-forme a rendu.
    Rapportes(releve_retours::Courrier),
    /// Ce qui a empeche d'y aller, en une phrase.
    PasLue(String),
}

impl BilansAChercher {
    /// ALLER CHERCHER LES BILANS, hors de toute marche (`releve_retours::ALaBoite::aller`) : rien ne s'ecrit.
    pub fn aller(self) -> LesBilans {
        let BilansAChercher { racine, branchement, client, debut } = self;
        let debut = match debut {
            Ok(d) => d,
            Err(e) => return LesBilans(Bilans::PasLue(e.phrase)),
        };
        if client.is_none() && branchement.joue() {
            return LesBilans(Bilans::SansPlateforme);
        }
        let plage = releve_retours::PlageDuReleve::Bornee { debut, fin: socle::temps::secondes(), nature: Some(crate::retours::NatureDuRetour::CertificatDeConformite) };
        let boite = releve_retours::ALaBoite { racine, branchement, client, canal: releve_retours::CanalDesRetours::Dsn, plage, tout: false, flux: None };
        LesBilans(Bilans::Rapportes(boite.aller()))
    }
}

impl LesBilans {
    /// RANGER LES BILANS RAPPORTES, dans la marche qui ecrit l'ordre (`releve_retours::ranger`, qui archive avant toute
    /// lecture). Ce qui a empeche de lire la plate-forme, en une phrase ; `None` : elle est lue, ou c'est une compagnie
    /// fictive, qui n'a rien a dire.
    pub fn ranger(self, ctx: &Contexte, suites: &mut Suites) -> Option<String> {
        match self.0 {
            Bilans::SansPlateforme => None,
            Bilans::PasLue(phrase) => Some(phrase),
            Bilans::Rapportes(courrier) => match releve_retours::ranger(ctx, courrier, suites) {
                // Seul ce qui empeche de lire la liste des retours ou un bilan se dit ici (`Releve::plateforme_non_lue`) ;
                // le reste de ce que la releve a a dire est dans les suites (`Suites::dit`).
                Ok(r) if r.plateforme_non_lue.is_empty() => None,
                Ok(r) => Some(r.plateforme_non_lue.join("; ")),
                // La compagnie en lit la phrase ; le detail part chez l'editeur par les suites.
                Err(e) => {
                    suites.arret(&e);
                    Some(e.phrase)
                }
            },
        }
    }
}

/// Le plus grand ordre de signalement connu, la plate-forme faisant foi : ses bilans ranges (`LesBilans::ranger`, ce qui
/// a empeche de la lire : `pas_lue`), puis le plus grand de ce que disent les bilans archives et le journal (reels,
/// `journal::dernier_ordre_des_signalements`, qui refuse une ligne reelle sans son ordre ; essais).
pub fn dernier_ordre_connu(ctx: &Contexte, pas_lue: Option<String>) -> Result<OrdreConnu, Echec> {
    let reels = crate::journal::dernier_ordre_des_signalements(&ctx.racine).map_err(|m| m.reclasser(Classe::Refuse))?;
    let journal = reels.max(dernier_ordre_des_essais(&ctx.racine)?);
    let mut avertissements = Vec::new();

    let bilans = dernier_ordre_des_bilans(&ctx.racine, &siren(&ctx.entreprise)?)?;
    let dernier = match &bilans {
        Some((plateforme, _)) => journal.max(Some(*plateforme)),
        None => journal,
    };
    if let Some(pourquoi) = pas_lue {
        avertissements.push(format!(
            "La plate-forme n'a pas pu etre consultee ({}) : l'ordre {} suit le journal de ce dossier et les retours deja archives, qui ne savent que ce que ce dossier a depose et releve. Un signalement depose d'ailleurs sous le meme SIREN (un autre poste, une copie, un essai) peut avoir pris cet ordre : la plate-forme le refuserait (B1-208-10). Pour en etre sur : relever les retours, puis refaire le signalement.",
            pourquoi.trim_end_matches('.'),
            NumeroDOrdre::suivant(dernier)?
        ));
    }
    if let Some((plateforme, flux)) = bilans.filter(|(p, _)| Some(*p) > journal) {
        // Le journal qui n'en connait aucun s'arretait avant le premier : la phrase le dit « 0 », comme le compteur.
        let arret = match journal {
            Some(o) => o.to_string(),
            None => "0".to_string(),
        };
        avertissements.push(format!(
            "Ordre {} : la plate-forme connait un signalement a l'ordre {} (flux {}) que le journal de ce dossier ne connait pas (il s'arretait a {}). Elle fait foi : le numero d'ordre d'un signalement ne se prend pas deux fois (cahier technique DSN 2026.1, §1.4.3.2, p. 14).",
            NumeroDOrdre::suivant(dernier)?,
            plateforme,
            match flux {
                Some(f) => f.to_string(),
                None => "non dit".to_string(),
            },
            arret
        ));
    }
    Ok(OrdreConnu { dernier, avertissements })
}

/// La conduite a tenir devant un signalement refuse B1-208-10, ou `None` si ce bilan n'en est pas un. Le bilan ne dit
/// pas QUEL signalement tient deja cet ordre : la phrase donne les deux cas.
pub fn conduite_b1_208_10(declaration: &crate::retours::DeclarationIdentifiee, flux: Option<&IdDeFlux>) -> Option<String> {
    let nature = declaration.nature_declaration.filter(|n| n.signalement_envoye())?;
    if !declaration.codes.iter().any(|c| c == "B1-208-10") {
        return None;
    }
    let essai = match declaration.essai_reel {
        Some(Mode::Test) => "d'essai",
        Some(Mode::Reel) | None => "réel",
    };
    // Ce que le bilan ne dit pas se dit tel.
    let dit = |x: Option<&str>| match x {
        Some(t) => t.to_string(),
        None => "non dit".to_string(),
    };
    let ordre = declaration.ordre.map(|o| o.to_string());
    let (flux, ordre) = (dit(flux.map(IdDeFlux::texte)), dit(ordre.as_deref()));
    // Un seul normal par SIRET et par numero d'ordre : cahier technique DSN 2026.1, §1.4.3.2, p. 14 ; l'annule-et-remplace
    // a un ordre superieur : §1.4.3.4, p. 15.
    Some(format!(
        "Signalement {} de nature {} (flux {}, ordre {}) refusé B1-208-10, « il existe déjà une déclaration normale » : pour un signalement, la plate-forme n'en accepte qu'un normal par SIRET et par numéro d'ordre, et l'ordre {} était déjà pris, par un dépôt que ce dossier ne connaissait peut-être pas (un autre poste, une copie, un essai ; la base d'essai a sa propre mémoire). Le bilan ne dit pas lequel. Si l'événement n'est pas encore déclaré : refaire le signalement, il prend l'ordre qui suit le plus grand que la plate-forme et le journal connaissent. S'il l'est déjà (un signalement accepté pour le même salarié et le même contrat) : il n'y a rien à renvoyer ; pour le corriger, c'est un annule-et-remplace du signalement accepté, à un ordre supérieur.",
        essai, nature, flux, ordre, ordre
    ))
}

// ------------------------------------------------------------------ et l'ordre des mensuelles

/// Ce que les bilans archives disent des DSN MENSUELLES d'une base (essai ou reel), lu en silence : le compteur d'ordre
/// lit tous les retours, sans rien montrer, y compris ceux des tests faits ailleurs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MensuellesVues {
    /// Le plus grand ordre de mensuelle vu pour ce mois de constitution ; aucun si aucune n'est vue.
    pub ordre: Option<NumeroDOrdre>,
    /// Une mensuelle du mois declare a ete ACCEPTEE dans cette base : une normale de plus y serait refusee, le depot
    /// suivant part en annule-et-remplace (cahier technique DSN, §1.4.3.2).
    pub du_mois_acceptee: bool,
}

/// Le rang de la premiere mensuelle d'un mois civil : le numero d'ordre « est remis a zero a chaque premier jour de mois
/// civil » (cahier technique DSN 2026.1, p. 136, `atelier/reference/norme-dsn/texte/bloc-S20.G00.05.txt`), la premiere
/// declaration prend le rang qui suit.
pub const PREMIER_RANG: NumeroDOrdre = NumeroDOrdre::PREMIER;

impl MensuellesVues {
    /// Le rang de la mensuelle suivante : celui qui suit le plus grand vu, le premier si aucune n'est vue
    /// (`NumeroDOrdre::suivant`).
    pub fn suivant(&self) -> Result<NumeroDOrdre, Echec> {
        NumeroDOrdre::suivant(self.ordre)
    }
}

/// L'ordre d'une mensuelle « au cours du mois courant », lu sur la plate-forme. Cahier technique DSN 2026.1, p. 136
/// (`atelier/reference/norme-dsn/texte/bloc-S20.G00.05.txt`) : le numero d'ordre « permet d'identifier le rang de
/// constitution d'une declaration au cours du mois courant. Pour une Mensuelle, ce numero est remis a zero a chaque
/// premier jour de mois civil » ; et B1-208-11 (`dsn::fabriquer`) compare le rang « AAAAMM + ordre » au
/// « dernier ordre accepte ». La plate-forme se souvient de tout ce qui est parti sous le SIREN, d'ou qu'il vienne
/// (l'atelier, un autre poste) ; le journal du dossier ne sait que ce qu'il a envoye.
///
/// Deux lectures, sur les bilans de nature 11 archives dans `retours/` pour ce SIREN et cette base (`essai_reel`) :
/// - l'ordre de chaque mensuelle (nature 01) recue le mois `constitution`. Le mois de reception du bilan
///   (`date_reception`) tient lieu de mois de constitution : la date de constitution est le jour meme ou le fichier
///   s'ecrit (`dsn::fabriquer`), et un fichier se depose ce jour-la ou plus tard ; la lecture ne peut donc que surestimer
///   l'ordre (un fichier ecrit le 31 et depose le 1er compte pour le mois suivant), jamais le sous-estimer, et trop
///   grand ne coute rien ;
/// - le rang que la plate-forme cite dans un refus (« d'ordre 20261021 inferieur (ou egal) au dernier ordre accepte
///   20261030 ») : AAAAMM + ordre, exact, quel que soit le jour du bilan.
///
/// Les bilans ne disent que ce qui a ete releve : l'essai d'une mensuelle releve d'abord la plate-forme
/// (`BilansAChercher`), comme un signalement.
///
/// `mois` : le mois declare (S20.G00.05.005) dont on cherche une mensuelle acceptee.
pub fn dernier_ordre_des_mensuelles(racine: &Path, siren: &Siren, base: Mode, constitution: Mois, mois: Mois) -> Result<MensuellesVues, Echec> {
    let aaaamm = format!("{:04}{:02}", constitution.annee(), constitution.numero());
    let cite = regex::Regex::new(r"ordre (?:accept\S* )?(\d{7,})").map_err(|e| erreur(Classe::Illisible, e.to_string()))?;
    // Avant le premier bilan lu : aucune mensuelle vue.
    let mut vues = MensuellesVues { ordre: None, du_mois_acceptee: false };
    for (_, p) in bilans_archives(racine)? {
        let octets = socle::fichiers::octets(&p).map_err(|e| socle::echec::du_disque(&p, &e).reclasser(Classe::Disque))?;
        let Some(bilan) = crate::retours::bilan_si_xml(&octets)? else { continue };
        if bilan.essai_reel != Some(base) {
            continue;
        }
        let du_mois_recu = bilan.recu_le.as_ref().is_some_and(|r| r.jour().mois_civil() == constitution);
        let du_mois_declare = bilan.mois == Some(mois);
        let mut du_siren = false;
        for d in crate::retours::declarations_du_bilan(&octets)? {
            if d.nature_declaration != Some(crate::depot::MENSUELLE) || d.siren.as_ref() != Some(siren) {
                continue;
            }
            du_siren = true;
            if let Some(o) = d.ordre.filter(|_| du_mois_recu) {
                vues.ordre = vues.ordre.max(Some(o));
            }
            if du_mois_declare && d.etat == Some(crate::retours::Verdict::Ok) {
                vues.du_mois_acceptee = true;
            }
        }
        if !du_siren {
            continue;
        }
        for c in cite.captures_iter(&String::from_utf8_lossy(&octets)) {
            if let Some(reste) = c[1].strip_prefix(aaaamm.as_str()) {
                let o = NumeroDOrdre::lire(reste).map_err(|e| socle::echec::du_disque(&p, &e.phrase).reclasser(Classe::Illisible))?;
                vues.ordre = vues.ordre.max(Some(o));
            }
        }
    }
    Ok(vues)
}

/// Le SIREN de l'entreprise du dossier, comme le lit `dernier_ordre_connu`.
pub fn siren_de(ctx: &Contexte) -> Result<Siren, Echec> {
    siren(&ctx.entreprise)
}
