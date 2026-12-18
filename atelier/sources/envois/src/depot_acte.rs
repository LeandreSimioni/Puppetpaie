//! DEPOSER UNE DSN OU UNE DPAE, une fois que `moteur` a tout verifie (le fichier lu, la preuve d'un humain pour un reel,
//! la repetition, le mot de passe de l'organisme pris au coffre, les versions des engagements que le depot emporte) :
//! le depot lui-meme, selon le branchement (le monde, ou le simulateur qui rend un flux `FICTIF-…`), la reponse archivee
//! dans `retours/depots/`, et la ligne au journal des depots, quoi qu'il arrive. Ce que le depot laisse a faire a la
//! compagnie (l'incident d'un refus, les marques d'un depot reel) va dans les suites.

use std::path::{Path, PathBuf};

use droit::contexte::Contexte;
use socle::echec::{erreur, Classe, Echec, R};
use socle::fichiers::{CheminRelatif, EmpreinteCourte, NomDeFichier};
use socle::mois::Mois;

use crate::branchement::{reponse_fictive, Porte};
use crate::depot;
use declarations::dsn_ecrite::TraceDeLaDsn;
use declarations::dsn_lue::DsnLue;
use crate::ligne::{Acte, DetailDpae, DetailDsn, EmbaucheDeclaree, Envoi, Ligne, Ouverture, Version};
use socle::mode::Mode;
use crate::releve_retours::{Client, EnvironnementNetEntreprises, Panne};
use crate::retours::IdDeFlux;
use crate::suites::{DepotRefuse, Suites};

/// Ce qui vient de partir, et ce que l'organisme a repondu : la reponse de la route `deposer`. `ligne` est la ligne
/// ecrite au journal ; `mois`, celui que le fichier declare.
#[derive(Debug, serde::Serialize)]
pub struct DepotFait {
    pub quoi: Acte,
    pub mois: Mois,
    pub mode: Mode,
    pub reponse: String,
    pub flux: Option<IdDeFlux>,
    #[serde(serialize_with = "socle::fichiers::ecrire_chemin")]
    pub trace: Option<PathBuf>,
    pub ligne: Ligne,
    /// Le depot PRECEDENT du meme fichier, s'il y en a eu un.
    pub deja: Option<Ligne>,
    /// La repetition qui a ouvert ce depot reel (rien pour un test : il EST la repetition).
    pub repetition: Option<Ouverture>,
    /// Ce que le depot a entraine, en phrases : chaque demande de taux de PAS partie avec une DPAE, ce que les retours
    /// laissent a faire.
    pub suites: Vec<String>,
}

/// Ce que `moteur` a verifie et prepare avant le depot : la copie de ce qui part, a laquelle le recu s'agrafe.
pub struct Depot {
    /// Le nom du fichier depose.
    pub fichier: NomDeFichier,
    /// L'empreinte du fichier lu pour partir (un test est basculé ou renuméroté avant d'être porté), prise quand la
    /// lettre se poste : la ligne la porte, quoi que devienne le fichier sur le disque pendant que la lettre est au
    /// guichet.
    pub empreinte: EmpreinteCourte,
    /// Le mois que le fichier declare ; pour un signalement, celui de son evenement (`evenement`).
    pub mois: Mois,
    /// Le jour de l'evenement qu'un signalement declare (`DsnLue::evenement`).
    pub evenement: Option<socle::date::Jour>,
    pub mode: Mode,
    pub qui: String,
    /// La forme de la preuve d'un depot reel (`""` pour un test).
    pub preuve: String,
    /// La repetition qui ouvre un depot reel (rien pour un test).
    pub repetition: Option<Ouverture>,
    /// La version de chaque engagement que le depot emporte.
    pub versions: Vec<Version>,
    /// Le depot PRECEDENT du meme fichier, s'il y en a eu un.
    pub deja: Option<Ligne>,
}

/// LA LETTRE D'UN DEPOT, telle que la preparation l'a decidee : la porte, le client de l'organisme (son mot de passe
/// compris), les octets qui partent ou ce qui les a refuses. Le transport (`porter`) ne lit rien de la compagnie.
pub struct LettreDeDepot {
    quoi: Acte,
    mode: Mode,
    porte: Porte,
    client: Option<Client>,
    contenu: R<Vec<u8>>,
}

impl LettreDeDepot {
    /// LE TRANSPORT : la reponse de l'organisme (le simulateur la joue), ou ce qui l'a empechee.
    pub fn porter(self) -> R<String> {
        let LettreDeDepot { quoi, mode, porte, client, contenu } = self;
        let au_jour = match porte {
            Porte::Simulateur => return reponse_fictive(quoi, mode),
            Porte::Monde(au_jour) => au_jour,
        };
        let mut c = client.ok_or_else(|| erreur(Classe::Refuse, "client absent"))?;
        c.authentifier().map_err(Panne::en_echec)?;
        let contenu = contenu?;
        let url = c.adresses.depot.clone();
        let forme = if quoi == Acte::Dsn { "dsn" } else { "dpae" };
        let (reponse, _type) = c.deposer_octets(&au_jour, &url, &contenu, forme).map_err(Panne::en_echec)?;
        Ok(reponse)
    }

    /// Le depot est-il joue (le simulateur repond dans le geste) ?
    pub fn joue(&self) -> bool {
        self.porte.joue()
    }
}

/// CE QUE LA LIGNE DU JOURNAL DIRA DU DEPOT, accepte ou refuse : ce que la preparation en sait.
pub enum DetailDuDepot {
    Dsn { accepte: DetailDsn, refuse: DetailDsn },
    Dpae { accepte: DetailDpae, refuse: DetailDpae },
}

/// Garde la reponse de l'organisme a cote du journal, en clair, datee. Le nom doit tenir sur tous les systemes (un `?`
/// est impossible sous Windows), et une reponse n'en ecrase JAMAIS une autre : deux depots dans la meme seconde (un test
/// puis le reel) prennent `-2`, `-3`... avant `.txt`.
pub fn archiver_reponse(racine: &Path, quoi: &str, marque: &str, reponse: &str) -> R<PathBuf> {
    let dossier = racine.join(crate::retours::RETOURS).join("depots");
    std::fs::create_dir_all(&dossier).map_err(|e| socle::echec::du_disque(&dossier, &e).reclasser(Classe::Disque))?;
    let etiquette: String = marque.replace('-', "").chars().filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-')).collect();
    let etiquette = if etiquette.is_empty() { "sans-date".to_string() } else { etiquette };
    let iso = socle::paris::ecrit::seconde::texte(socle::temps::secondes());
    let horo = format!("{}{}{}-{}{}{}", &iso[0..4], &iso[5..7], &iso[8..10], &iso[11..13], &iso[14..16], &iso[17..19]);
    let mut rang = 1;
    loop {
        let nom = if rang == 1 { format!("{}_{}_{}.txt", horo, quoi, etiquette) } else { format!("{}_{}_{}-{}.txt", horo, quoi, etiquette, rang) };
        let p = dossier.join(nom);
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&p) {
            Ok(mut f) => {
                use std::io::Write;
                f.write_all(reponse.as_bytes()).map_err(|e| socle::echec::du_disque(&p, &e).reclasser(Classe::Disque))?;
                return Ok(p);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => rang += 1,
            Err(e) => return Err(socle::echec::du_disque(&p, &e).reclasser(Classe::Disque)),
        }
    }
}

/// L'envoi du depot `d` a `destinataire`, et ce que l'organisme a repondu.
fn envoi_du_depot<D, Rt>(d: &Depot, accepte: bool, destinataire: &str, flux: Option<IdDeFlux>, reponse: &str, trace: Option<CheminRelatif>, detail: D, versions: bool) -> Envoi<D, Rt> {
    let mut e = Envoi::nouveau(d.mode, &d.qui, accepte, destinataire, reponse, detail);
    e.fichier = Some(d.fichier.clone());
    e.empreinte = Some(d.empreinte.clone());
    e.mois = Some(d.mois);
    e.flux = flux;
    e.trace = trace;
    e.versions = versions.then(|| d.versions.clone());
    e
}

/// Ajoute la ligne au journal des depots et la rend. Elle porte deja le nom et l'empreinte de ce qui est parti
/// (`envoi_du_depot`) : le fichier sur le disque ne se relit pas.
fn noter(racine: &Path, ligne: Ligne) -> R<Ligne> {
    crate::journal::noter(racine, ligne, None, crate::journal::Datation::Maintenant).map_err(|m| m.reclasser(Classe::Disque))
}

/// LA TRACE, RELATIVE A LA COMPAGNIE : une compagnie change de dossier, et un chemin absolu ne menerait nulle part.
fn trace_relative(racine: &Path, t: &Path) -> R<CheminRelatif> {
    CheminRelatif::sous(racine, t).map_err(|_| socle::echec::du_disque(&t, &"La trace d'un dépôt s'écrit hors de la compagnie.".to_string()).reclasser(Classe::Disque))
}

/// Le depot a echoue : la ligne refusee au journal, l'incident dans les suites, et le refus rendu. Une ligne que le
/// journal refuse joint son echec a celui du depot : il ne se perd pas.
fn echec(racine: &Path, quoi: Acte, d: &Depot, ligne: Ligne, e: Echec, suites: &mut Suites) -> Echec {
    suites.depot_refuse = Some(DepotRefuse { quoi, mode: d.mode, classe: e.classe, message: e.phrase.clone(), a_part: e.a_part.clone(), repetition: d.repetition.clone(), ne: e.ne.clone() });
    match noter(racine, ligne) {
        Ok(_) => e,
        Err(journal) => e.reformuler(|p| socle::cite!("{}\nLe journal des envois ne l'a pas noté : {}", p, journal.phrase)),
    }
}

/// LE SIMULATEUR REPOND DANS LE GESTE : rien ne voyage, rien n'oblige a attendre ; les retours d'un depot joue (accuse,
/// bilan, et ce que les organismes rendent de plus) sont la des la reponse du depot, et le reel peut suivre son test
/// aussitot. Rend la ligne du journal telle qu'elle est apres eux. Un depot du monde attend ses retours a la releve.
pub fn repondu_aussitot(ctx: &Contexte, joue: bool, ligne: Ligne, suites: &mut Suites) -> R<Ligne> {
    if !joue {
        return Ok(ligne);
    }
    crate::releve_retours::rattacher_simulation(ctx, suites)?;
    let meme = |l: &Ligne| l.flux() == ligne.flux() && l.quand() == ligne.quand();
    Ok(match crate::journal::lu(&ctx.racine)?.lignes.iter().rev().find(|l| meme(l)) {
        Some(l) => l.clone(),
        None => ligne,
    })
}

/// LA LETTRE D'UNE DSN : les octets tels qu'ils partent (verifies une derniere fois, bascules et renumerotes pour un
/// essai), et le client net-entreprises. `ordre_test` : l'ordre auquel un essai de mensuelle part en
/// annule-et-remplace (`None` : celui du fichier). `environnement` : `production`, ou la plate-forme d'essai de
/// l'editeur. `porte` : celle que la route a ouverte avant de rien faire (`Branchement::ouvrir_le_depot`).
pub fn lettre_dsn(ctx: &Contexte, porte: Porte, octets: &[u8], mode: Mode, environnement: EnvironnementNetEntreprises, ordre_test: Option<droit::natures::NumeroDOrdre>, motdepasse: Option<socle::secret::Secret>) -> LettreDeDepot {
    if porte.joue() {
        return LettreDeDepot { quoi: Acte::Dsn, mode, porte, client: None, contenu: Ok(Vec::new()) };
    }
    let contenu = (|| -> R<Vec<u8>> {
        // La verification est refaite ici : la derniere porte avant le reseau.
        depot::verifier(&depot::lire_ce_qui_part(octets)?, mode, true)?;
        let mut contenu = octets.to_vec();
        if mode == Mode::Test {
            contenu = depot::basculer_dsn(&contenu)?;
            if let Some(n) = ordre_test.filter(|n| *n >= droit::natures::NumeroDOrdre::PREMIER) {
                contenu = depot::renumeroter(&contenu, n)?;
            }
        }
        Ok(contenu)
    })();
    LettreDeDepot { quoi: Acte::Dsn, mode, porte, client: Some(Client::dsn(ctx, environnement, motdepasse)), contenu }
}

/// LE DETAIL D'UNE DSN au journal. `en_tete` : ce que le moteur a mis dans son en-tete (nature, type, ordre,
/// etablissement) ; `apercu` : les octets lus, pour leur seul contenu (versements, salaries, PAS sur la grille).
pub fn detail_dsn(d: &Depot, en_tete: &TraceDeLaDsn, apercu: &DsnLue, ordre_test: Option<droit::natures::NumeroDOrdre>) -> DetailDuDepot {
    let preuve = Some(d.preuve.clone());
    let refuse = DetailDsn { preuve: preuve.clone(), repetition: d.repetition.clone(), nature_declaration: Some(en_tete.nature), ordre: Some(en_tete.ordre), evenement: d.evenement, ..DetailDsn::nouveau(false) };
    let accepte = DetailDsn {
        preuve,
        type_declaration: Some(en_tete.type_declaration),
        // LA NATURE : un signalement se numerote a la suite de tous ceux deja partis (`journal::dernier_ordre_des_signalements`).
        nature_declaration: Some(en_tete.nature),
        // LE RANG DECLARE : le prochain annule-et-remplace se numerote au-dessus de cet ordre.
        ordre: Some(en_tete.ordre),
        versements: Some(apercu.versements_organismes.clone()),
        salaries: Some(apercu.individus.len()),
        // CE QUI A ETE PRELEVE SUR LA GRILLE, et non sur le taux du salarie : la seule trace qui reste.
        pas_bareme: Some(apercu.pas_bareme()),
        repetition: d.repetition.clone(),
        ordre_test,
        etablissement: Some(en_tete.etablissement.clone()),
        evenement: d.evenement,
        ..DetailDsn::nouveau(false)
    };
    DetailDuDepot::Dsn { accepte, refuse }
}

/// AGRAFER LE RECU A LA COPIE : la reponse de l'organisme archivee dans `retours/depots/` et la ligne au journal des
/// depots, quoi qu'il arrive (le refus aussi : sa ligne, et l'incident dans les suites). Ne lit que la compagnie de
/// `racine`, par le numero de ce qui est parti : elle ne la rouvre pas.
pub fn agrafer(racine: &Path, d: Depot, detail: DetailDuDepot, recu: R<String>, suites: &mut Suites) -> R<DepotFait> {
    let (quoi, destinataire) = match &detail {
        DetailDuDepot::Dsn { .. } => (Acte::Dsn, "net-entreprises"),
        DetailDuDepot::Dpae { .. } => (Acte::Dpae, "urssaf"),
    };
    let reponse = match recu {
        Ok(r) => r,
        Err(e) => {
            let panne = Some(crate::ligne::PanneDuDepot::de(&e));
            let ligne = match detail {
                DetailDuDepot::Dsn { refuse, .. } => Ligne::Dsn(envoi_du_depot(&d, false, destinataire, None, e.phrase.dite_ici(), None, DetailDsn { erreur: Some(e.classe_notee().into()), panne, ..refuse }, false)),
                DetailDuDepot::Dpae { refuse, .. } => Ligne::Dpae(envoi_du_depot(&d, false, destinataire, None, e.phrase.dite_ici(), None, DetailDpae { erreur: Some(e.classe_notee().into()), panne, ..refuse }, false)),
            };
            return Err(echec(racine, quoi, &d, ligne, e, suites));
        }
    };
    let flux = crate::etats::flux_de(&reponse);
    // La trace d'un signalement porte le jour de son evenement ; celle d'une mensuelle, son mois.
    let quand = match d.evenement {
        Some(e) => e.iso(),
        None => d.mois.to_string(),
    };
    let trace = archiver_reponse(racine, if quoi == Acte::Dsn { "depot-dsn" } else { "depot-dpae" }, &quand, &reponse)?;
    let relative = Some(trace_relative(racine, &trace)?);
    let ligne = match detail {
        DetailDuDepot::Dsn { accepte, .. } => Ligne::Dsn(envoi_du_depot(&d, true, destinataire, flux.clone(), &reponse, relative, accepte, true)),
        DetailDuDepot::Dpae { accepte, .. } => Ligne::Dpae(envoi_du_depot(&d, true, destinataire, flux.clone(), &reponse, relative, accepte, true)),
    };
    let ligne = noter(racine, ligne)?;
    Ok(DepotFait { quoi, mois: d.mois, mode: d.mode, reponse, flux, trace: Some(trace), ligne, deja: d.deja, repetition: d.repetition, suites: Vec::new() })
}

/// LA LETTRE D'UNE DPAE. `contenu` : le fichier tel qu'il part (bascule en test faite) ; `client` : le client Urssaf
/// (le monde seulement) ; `porte` : celle que la route a ouverte (`Branchement::ouvrir_le_depot`).
pub fn lettre_dpae(porte: Porte, mode: Mode, contenu: Vec<u8>, client: Option<Client>) -> LettreDeDepot {
    LettreDeDepot { quoi: Acte::Dpae, mode, porte, client, contenu: Ok(contenu) }
}

/// LE DETAIL D'UNE DPAE au journal. `embauches` : ce qu'elle declare (salarie, numero du contrat, premier jour, fin) :
/// c'est ce qui repondra ensuite a « lesquelles restent a faire ».
pub fn detail_dpae(d: &Depot, embauches: Vec<EmbaucheDeclaree>) -> DetailDuDepot {
    let preuve = Some(d.preuve.clone());
    let refuse = DetailDpae { preuve: preuve.clone(), repetition: d.repetition.clone(), ..DetailDpae::nouveau(false, false) };
    let accepte = DetailDpae { preuve, repetition: d.repetition.clone(), embauches, ..DetailDpae::nouveau(false, false) };
    DetailDuDepot::Dpae { accepte, refuse }
}

#[cfg(test)]
mod tests_archives {
    use super::*;

    #[test]
    fn la_reponse_d_un_depot_n_en_ecrase_jamais_une_autre() {
        // Un depot de test puis le reel, dans la meme seconde, portaient le meme nom `<horodatage>_depot-dsn_<mois>.txt`
        // et la reponse du test disparaissait.
        let r = std::env::temp_dir().join(format!("envois-depot-acte-{}", socle::processus::numero()));
        let _ = std::fs::remove_dir_all(&r);
        let mut chemins = Vec::new();
        for i in 0..6 {
            chemins.push(archiver_reponse(&r, "depot-dsn", "2026-09", &format!("reponse {}", i)).unwrap());
        }
        let mut tous = chemins.clone();
        tous.sort();
        tous.dedup();
        assert_eq!(tous.len(), 6, "{:?}", chemins);
        for (i, c) in chemins.iter().enumerate() {
            assert_eq!(std::fs::read_to_string(c).unwrap(), format!("reponse {}", i), "{}", c.display());
            let nom = c.file_name().unwrap().to_string_lossy().into_owned();
            assert!(nom.ends_with("_depot-dsn_202609.txt") || nom.contains("_depot-dsn_202609-"), "{}", nom);
        }
        // Le nom ordinaire (premier de la seconde) ne change pas : `AAAAMMJJ-HHMMSS_depot-dsn_AAAAMM.txt`.
        let ordinaire = chemins.iter().filter(|c| c.to_string_lossy().ends_with("_depot-dsn_202609.txt")).count();
        assert!(ordinaire >= 1);
        let _ = std::fs::remove_dir_all(&r);
    }
}
