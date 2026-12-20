//! Le document que l'import a accepte sans le lire : il part chez l'editeur, EN SILENCE, par le journal des incidents
//! (`compagnie::incidents`), pour que la table de lecture (`bulletins-lecture-base.json`) apprenne sa forme. Rien ne
//! s'en demande a la personne : l'encart de l'import dit seulement quels documents ne sont pas repris, et pourquoi.
//!
//! CE QUI EST ACCEPTE SANS ETRE LU : un PDF qui a du texte (`tri::Sorte::PdfTexte`) dont une page au moins n'est pas
//! reprise (`Sort::non_repris`) ; seules ses pages non lues partent. Un scan (`PdfSansTexte`) et un fichier qui n'est ni
//! PDF, ni DSN, ni AEM sont refuses a l'ecran avec leur raison (`tri`) : ils ne font pas d'incident. Un contrat, que
//! PuppetPaie l'ait fait (`tri::Sorte::Contrat`) ou qu'un autre logiciel l'ait fait (`Sort::Contrat`), se dit tel a
//! l'ecran, sans incident : un contrat n'apprend rien a la table de lecture.
//!
//! UNE VALEUR QU'UNE DSN PORTE ET QUI NE SE LIT PAS (`dsn_lue::NonLue`) part de meme, une fois par rubrique et par ce
//! qu'elle attendait : la DSN est lue au mieux, sa case reste vide (et se demande la ou elle manque), et l'editeur voit
//! ce que l'autre logiciel ecrit, masque. Une rubrique que la version declaree ne connait pas part une fois par
//! rubrique. Une DSN dont le mois ne se lit pas (elle n'entre pas dans l'historique) le
//! fait aussi ; un fichier qui commence comme une DSN sans porter ce que toute DSN porte (`dsn_lue::PasUneDsn::Manque`)
//! part une fois par rubrique qui manque, son texte masque.
//!
//! UNE FAMILLE, UN INCIDENT : les documents d'un meme producteur et d'une meme mise en page portent les memes mots du
//! vocabulaire, dans le meme ordre, sur leur premiere page ; cette suite, avec le logiciel reconnu, fait la famille.
//! Un seul document de reference part par famille, et une famille deja au journal ne se note plus (un import rejoue
//! n'envoie rien de neuf).
//!
//! CE QUI PART EST MASQUE PAR LISTE BLANCHE (`masquer`) : le texte des pages, ligne a ligne, a sa place ; chaque mot du
//! vocabulaire de la paie et des pieces (les libelles de la table de lecture, ceux des AEM, des certificats Congés
//! Spectacles et des AER, les mots de liaison) reste, un code de rubrique DSN (`S21.G00.40.001`) reste, toute autre
//! lettre devient `X` et tout chiffre `9`. Un nom, un NIR, un montant, une adresse n'y survivent pas, qu'on les
//! connaisse ou non. LE PDF LUI-MEME NE PART JAMAIS, ni son nom (le fichier se dit par sa sorte et sa forme).
//!
//! UN CONTRAT QU'UNE PIECE ET LA DSN DISENT AUTREMENT part de meme, en silence, une fois par sorte
//! (`ContratDitAutrement`) : la DSN vaut, et l'editeur voit que deux pieces d'un logiciel se lisent autrement.

use std::collections::{BTreeSet, HashSet};
use std::sync::OnceLock;

use regex::Regex;
use sha2::{Digest, Sha256};

use compagnie::incidents;
use crate::importation::bulletins::DossierLu;
use import::tri::Sorte;
use droit::contexte::Contexte;
use socle::texte::sans_accent;

/// L'endroit, dans le journal des incidents.
const OU: &str = "importation";
/// La trace d'un incident tient en 4 000 caracteres chez le serveur.
const TRACE_MAX: usize = 4000;

/// Les mots des pieces que la table de lecture des bulletins ne porte pas (AEM, certificat Congés Spectacles, AER
/// Cinéma Spectacle), et les mots de liaison du francais : ils ne designent personne.
const MOTS_DES_PIECES: &[&str] = &[
    "A", "AU", "AUX", "DE", "DES", "DU", "D", "EN", "ET", "L", "LA", "LE", "LES", "OU", "PAR", "POUR", "SUR", "UN", "UNE",
    "N", "NO", "NUM", "NUMERO", "NE", "NEE", "OUI", "NON", "TOTAL", "PAGE", "SUR",
    "ATTESTATION", "ATTESTATIONS", "EMPLOYEUR", "MENSUELLE", "AEM", "AER", "CERTIFICAT", "EMPLOI", "CONGES", "SPECTACLES",
    "SPECTACLE", "CINEMA", "AUDIENS", "FRANCE", "TRAVAIL", "POLE", "ARTISTE", "ARTISTES", "TECHNICIEN", "TECHNICIENS",
    "INTERMITTENT", "INTERMITTENTS", "SALARIE", "SALARIEE", "NOM", "NOMS", "PRENOM", "PRENOMS", "NAISSANCE", "ADRESSE",
    "COMMUNE", "CODE", "POSTAL", "SECURITE", "SOCIALE", "IDENTIFICATION", "IDENTIFIANT", "ADHERENT", "SIRET", "SIREN",
    "APE", "NAF", "URSSAF", "CONVENTION", "COLLECTIVE", "IDCC", "LICENCE", "OBJET", "CONTRAT", "CONTRATS", "DATE",
    "DATES", "DEBUT", "FIN", "PERIODE", "MOIS", "ANNEE", "CACHET", "CACHETS", "HEURE", "HEURES", "JOUR", "JOURS",
    "SALAIRE", "SALAIRES", "BRUT", "BRUTS", "NET", "MONTANT", "CADRE", "NATURE", "MOTIF", "RUPTURE", "SIGNATURE",
    "CACHET", "RAISON", "SOCIALE", "ENTREPRISE", "ETABLISSEMENT", "ORGANISME", "CAISSE", "RETRAITE", "PREVOYANCE",
    "EMPLOYE", "EMPLOYEE", "QUALIFICATION", "FONCTION", "CATEGORIE", "PROFESSIONNELLE", "TRAVAILLES", "EFFECTUES",
    "VERSES", "VERSE", "CERTIFIE", "EXACTES", "INFORMATIONS", "FAIT", "LE", "CACHET",
    // Les mots qui disent ce qu'est un document qui n'est pas un bulletin (un recapitulatif de DSN, un document unique du
    // GUSO, un contrat) : des mots de liaison et de declaration, aucun prenom ni nom de famille.
    "CE", "CECI", "CET", "CETTE", "CES", "EST", "SONT", "IL", "ILS", "ELLE", "AGIT", "PAS", "QUI", "QUE", "QU", "DONT",
    "SE", "SA", "SES", "LEUR", "LEURS", "VOTRE", "NOTRE", "NOS", "AVEC", "SANS", "DANS", "APRES", "AVANT",
    "ENTRE", "MEME", "TOUT", "TOUS", "TOUTE", "TOUTES", "AUTRE", "AUTRES", "CI", "DESSUS", "DESSOUS", "VAUT", "ETRE",
    "PEUT", "DOIT", "NOUS", "VOUS", "DSN", "PDF", "FICHIER", "DEPOSER", "DEPOT", "ETAT", "RECAPITULATIF", "DECLARATION",
    "DECLARATIONS", "DECLARANT", "TYPE", "NORMALE", "REEL", "ENVOI", "VERSION", "NORME", "TAUX", "BASE", "ASSIETTE",
    "CONTRIBUTION", "CONTRIBUTIONS", "CONTRIB", "COTISATION", "COTISATIONS", "REGIME", "GENERAL", "ABATTEMENT",
    "PLAFONNEE", "DEPLAFONNEE", "CHOMAGE", "ASSURANCE", "MALADIE", "VIEILLESSE", "ALLOCATIONS", "FAMILIALES", "ACCIDENTS",
    "MALADIES", "PROFESSIONNELLES", "FORMATION", "DOCUMENT", "UNIQUE", "SIMPLIFIE", "GUSO", "ORGANISATEUR",
    "ORGANISATEURS", "ARTICLE", "ARTICLES", "DUREE", "DETERMINEE", "INDETERMINEE", "USAGE", "PREVUES", "PREVU",
    "OBLIGATIONS", "EXEMPLAIRE", "APPROUVE", "PRECISE", "INITIATIVE", "COMMUN", "ACCORD", "MENTIONS",
    "REMUNERATION", "RETENUE", "SOURCE", "IMPOT", "REVENU", "PRELEVEMENT", "BULLETIN", "PAIE", "REPRESENTATION",
    "REPRESENTATIONS", "REPETITION", "REPETITIONS", "VIVANT", "ACTIVITE", "PRINCIPALE", "ENTREPRENEUR", "ENTREPRENEURS",
    "IMPOSABLE", "PAYER", "VERSEMENT", "COMPLEMENTAIRE", "CSG", "CRDS", "TRANCHE", "PLAFOND", "SANTE", "MUTUELLE",
];

/// Un code de rubrique DSN, ou un mot (lettres et chiffres d'un seul tenant).
fn jeton() -> &'static Regex {
    static J: OnceLock<Regex> = OnceLock::new();
    J.get_or_init(|| Regex::new(r"S\d{2}\.G\d{2}\.\d{2}(?:\.\d{3})?|[\p{L}\p{N}]+").expect("motif d'un mot"))
}

/// Un mot tel que le vocabulaire le compare : en capitales, sans accent.
fn plie(mot: &str) -> String {
    sans_accent(mot).to_uppercase()
}

/// Le vocabulaire : chaque mot des textes de la table de lecture livree (`bulletin_lu::textes_de_la_table`), et
/// `MOTS_DES_PIECES`. Une table qui ne se lit pas se refuse : rien ne se masque sans elle.
fn vocabulaire() -> socle::echec::R<&'static HashSet<String>> {
    static V: OnceLock<HashSet<String>> = OnceLock::new();
    if let Some(v) = V.get() {
        return Ok(v);
    }
    let mut v: HashSet<String> = MOTS_DES_PIECES.iter().map(|m| m.to_string()).collect();
    for s in import::bulletin_lu::textes_de_la_table()? {
        for m in jeton().find_iter(&s) {
            if m.as_str().chars().all(char::is_alphabetic) {
                v.insert(plie(m.as_str()));
            }
        }
    }
    Ok(V.get_or_init(|| v))
}

fn masquer_avec(texte: &str, vocabulaire: &HashSet<String>) -> String {
    let mut sortie = String::with_capacity(texte.len());
    let mut fin = 0;
    for m in jeton().find_iter(texte) {
        sortie.push_str(&texte[fin..m.start()]);
        let mot = m.as_str();
        let garde = (mot.starts_with('S') && mot.contains(".G")) || (mot.chars().all(char::is_alphabetic) && vocabulaire.contains(&plie(mot)));
        if garde {
            sortie.push_str(mot);
        } else {
            sortie.extend(mot.chars().map(|c| if c.is_numeric() { '9' } else { 'X' }));
        }
        fin = m.end();
    }
    sortie.push_str(&texte[fin..]);
    sortie
}

/// La famille d'un document : la suite des mots du vocabulaire de sa premiere page, et le logiciel reconnu.
fn famille(premiere_page: Option<&str>, logiciel: Option<&str>, voc: &HashSet<String>) -> String {
    let mots: Vec<String> = premiere_page.into_iter().flat_map(|p| jeton().find_iter(p)).map(|m| plie(m.as_str())).filter(|m| voc.contains(m)).collect();
    let mut h = Sha256::new();
    if let Some(l) = logiciel {
        h.update(l.as_bytes());
    }
    h.update(b"\n");
    h.update(mots.join(" ").as_bytes());
    h.finalize().iter().take(6).map(|b| format!("{:02x}", b)).collect()
}

/// `s[:n]` sur des points de code.
fn tete(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

/// A chaque import : chaque document accepte et pas lu, et chaque valeur qu'une DSN porte sans qu'elle se lise, un par
/// famille, note masque au journal des incidents, puis
/// l'envoi ordinaire (`incidents::envoyer`, qui ne part que si l'envoi a l'editeur est actif sur ce poste). Un incident
/// qui ne s'ecrit pas ne change rien a l'import ; une table de lecture qui ne se lit plus (l'import vient de la lire), si.
/// Rend le nombre d'incidents notes.
pub(crate) fn noter_les_non_lus(ctx: &Contexte, lu: &DossierLu) -> socle::echec::R<usize> {
    let voc = vocabulaire()?;
    let cr = &lu.ap.reponse.tri.fichiers;
    let deja: BTreeSet<incidents::CleDIncident> = incidents::lire(&ctx.racine)?
        .iter()
        .map(|l| l.empreinte.clone())
        .collect();
    let mut vues: HashSet<incidents::CleDIncident> = HashSet::new();
    let mut notes = 0;
    for (f, c) in lu.tri.fichiers.iter().zip(cr.iter()) {
        // LES PAGES QUE LE LECTEUR N'A PAS LUES (`PourLEditeur::Lecteur`), et elles seules : une page lue (reprise, ou mise
        // de cote pour ce qu'elle dit : un salarie sans nom, deux bulletins qui different) n'apprend rien a la table de
        // lecture. Un document dont rien ne se lit page par page (son texte ne se releve pas) part entier.
        let non_lues: BTreeSet<usize> = c
            .pages
            .iter()
            .filter(|p| matches!(p.pour_l_editeur, Some(import::reponse::PourLEditeur::Lecteur(_))))
            .map(|p| p.page)
            .collect();
        let tout = c.pages.is_empty();
        if f.sorte != Sorte::PdfTexte || !(if tout { c.sort.non_repris() } else { !non_lues.is_empty() }) {
            continue;
        }
        // Un texte que la fabrique ne releve pas part tel : la raison, masquee comme le reste.
        let pages: Vec<(usize, String)> = match fabrique_pdf::lecture::texte(&f.disque) {
            Ok((pages, _)) => pages
                .iter()
                .enumerate()
                .map(|(k, p)| (k + 1, fabrique_pdf::texte::TexteDePage::montre(p)))
                .filter(|(n, _)| tout || non_lues.contains(n))
                .collect(),
            Err(r) => vec![(1, format!("le texte du document ne se relève pas : {}", r.phrase))],
        };
        let logiciel = c.pages.iter().find_map(|p| p.infos.logiciel.clone());
        let logiciel = logiciel.as_ref().map(engagement::importe::LogicielDUnBulletin::as_str);
        // La famille se tire de la premiere page non lue : c'est sa forme que la table de lecture ne connait pas.
        let genre = format!("document non lu : famille {}", famille(pages.first().map(|(_, p)| p.as_str()), logiciel, voc));
        let empreinte = incidents::empreinte(incidents::LOGICIEL, OU, &genre);
        if deja.contains(&empreinte) || !vues.insert(empreinte) {
            continue;
        }
        let forme: Vec<FormeDePage> = c
            .pages
            .iter()
            .filter(|p| tout || non_lues.contains(&p.page))
            .map(|p| {
                use import::reponse::PourLEditeur;
                let (raison, deux_bulletins) = match &p.pour_l_editeur {
                    Some(PourLEditeur::Lecteur(detail)) => (detail.as_str(), None),
                    Some(PourLEditeur::DeuxBulletins(d)) => ("un autre bulletin donne d'autres montants pour la même paie", Some(*d)),
                    None => (p.raison.as_str(), None),
                };
                FormeDePage { page: p.page, sort: p.sort, raison: masquer_avec(raison, voc), deux_bulletins, releve: f.pages.get(p.page.saturating_sub(1)) }
            })
            .collect();
        let detail = Detail { sort: c.sort, logiciel, pages: c.pages.len().max(pages.len()), forme, raison: masquer_avec(&c.raison, voc) };
        let texte: Vec<String> = pages.iter().map(|(n, p)| format!("--- page {} ---\n{}", n, masquer_avec(p.trim_end(), voc))).collect();
        let trace = tete(&texte.join("\n"), TRACE_MAX);
        let resume = match tout || non_lues.len() == c.pages.len() {
            true => format!("Import : un document accepté n'a pas été lu (« {} »). Sa forme, masquée.", c.sort.en_mots().1),
            false => format!("Import : {} page(s) d'un document de {} pages n'ont pas été lues. Leur forme, masquée.", non_lues.len(), c.pages.len()),
        };
        let note = incidents::Note {
            nature: incidents::LOGICIEL,
            resume: &resume,
            ou: OU,
            quoi: &genre,
            detail,
            trace: Some(&trace),
            sans_contexte: true,
        };
        match incidents::noter(&ctx.racine, &note) {
            Ok(Some(_)) => notes += 1,
            Ok(None) => {}
            Err(e) => eprintln!("Un document non lu ne se note pas au journal des incidents : {}", e.en_lignes()),
        }
    }
    // CE QU'UNE DSN PORTE ET QUI NE SE LIT PAS (`dsn_lue::NonLue`), celle dont le mois ne se lit pas comprise : une
    // famille par rubrique et ce qu'elle attendait ; ce qui est ecrit part masque, a sa place.
    for f in &lu.tri.fichiers {
        for n in &f.non_lues {
            let (genre, resume) = match n {
                declarations::dsn_lue::NonLue::Valeur { .. } => (
                    format!("valeur non lue d'une DSN : {}", n.genre()),
                    format!("Import : une DSN porte une valeur qui ne se lit pas ({}) ; sa case reste vide.", n.genre()),
                ),
                declarations::dsn_lue::NonLue::Rubrique { .. } => (
                    format!("ligne non lue d'une DSN : {}", n.genre()),
                    format!("Import : une DSN porte une ligne qui ne se lit pas ({}) ; elle ne dit rien.", n.genre()),
                ),
            };
            let empreinte = incidents::empreinte(incidents::LOGICIEL, OU, &genre);
            if deja.contains(&empreinte) || !vues.insert(empreinte) {
                continue;
            }
            let detail = ValeurNonLue { ecrit: masquer_avec(n.ecrit(), voc), mois: f.mois };
            let note = incidents::Note { nature: incidents::LOGICIEL, resume: &resume, ou: OU, quoi: &genre, detail, trace: None, sans_contexte: true };
            match incidents::noter(&ctx.racine, &note) {
                Ok(Some(_)) => notes += 1,
                Ok(None) => {}
                Err(e) => eprintln!("Une valeur non lue d'une DSN ne se note pas au journal des incidents : {}", e.en_lignes()),
            }
        }
    }
    // UN FICHIER QUI COMMENCE COMME UNE DSN SANS PORTER CE QUE TOUTE DSN PORTE (`PasUneDsn::Manque`) : une famille par
    // rubrique qui manque ; le fichier part masque, en tete. Celui qui ne commence pas comme une DSN n'en dit rien.
    for f in &lu.tri.fichiers {
        let Some(declarations::dsn_lue::PasUneDsn::Manque(rubrique, quoi)) = &f.pas_une_dsn else { continue };
        let genre = format!("fichier qui commence comme une DSN sans {} ({})", quoi, rubrique);
        let empreinte = incidents::empreinte(incidents::LOGICIEL, OU, &genre);
        if deja.contains(&empreinte) || !vues.insert(empreinte) {
            continue;
        }
        let texte = match socle::fichiers::octets(&f.disque) {
            Ok(octets) => masquer_avec(&socle::texte::texte_latin1(&octets), voc),
            Err(e) => format!("le fichier ne se relit pas : {}", e),
        };
        let trace = tete(&texte, TRACE_MAX);
        let resume = format!("Import : un fichier commence comme une DSN, mais ne porte pas {} ({}) ; il n'est pas lu. Sa forme, masquée.", quoi, rubrique);
        let detail = PasUneDsnNotee { manque: *rubrique };
        let note = incidents::Note { nature: incidents::LOGICIEL, resume: &resume, ou: OU, quoi: &genre, detail, trace: Some(&trace), sans_contexte: true };
        match incidents::noter(&ctx.racine, &note) {
            Ok(Some(_)) => notes += 1,
            Ok(None) => {}
            Err(e) => eprintln!("Un fichier qui n'est pas une DSN ne se note pas au journal des incidents : {}", e.en_lignes()),
        }
    }
    if notes > 0 && incidents::envoi_actif(&ctx.racine) {
        incidents::envoyer(&ctx.racine);
    }
    Ok(notes)
}

/// UN CONTRAT QU'UNE AEM, UN BULLETIN OU UN CERTIFICAT ET LA DSN DATENT AUTREMENT : un bulletin dont la periode ne tient
/// pas dans le contrat que la DSN declare, une AEM ou un certificat qui ressemble a un contrat declare sans en avoir les
/// dates (`importation::ecrite::engagements_importes`). La DSN vaut, rien ne se demande a la compagnie (Léandre,
/// 19/11/2026 : « a priori, ça n'existe pas […] ce qu'il faut, c'est juste qu'on ait des retours ») : la piece part chez
/// l'editeur, rien d'autre.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub(crate) struct ContratDitAutrement {
    pub(crate) piece: engagement::importe::Attestation,
}

/// A l'ecriture d'un import : chaque piece qui date autrement un contrat (`dits`), une fois au journal des incidents,
/// puis l'envoi ordinaire. Une sorte deja au journal ne se note plus. Rien ne refuse l'import : un journal qui ne se lit
/// pas, ou un incident qui ne s'ecrit pas, se dit et l'import continue. Rend le nombre d'incidents notes.
pub(crate) fn noter_les_contrats_dits_autrement(ctx: &Contexte, dits: &[ContratDitAutrement]) -> usize {
    use engagement::importe::Attestation;
    if dits.is_empty() {
        return 0;
    }
    let deja: BTreeSet<incidents::CleDIncident> = match incidents::lire(&ctx.racine) {
        Ok(lignes) => lignes.iter().map(|l| l.empreinte.clone()).collect(),
        Err(e) => {
            eprintln!("Le journal des incidents ne se lit pas : un contrat daté autrement ne s'y note pas : {}", e.en_lignes());
            return 0;
        }
    };
    let mut notes = 0;
    for d in dits {
        let piece = match d.piece {
            Attestation::Aem => "une AEM",
            Attestation::Bulletin => "un bulletin",
            Attestation::Certificat => "un certificat Congés Spectacles",
        };
        let genre = format!("contrat dit autrement : ses dates ({})", piece);
        if deja.contains(&incidents::empreinte(incidents::LOGICIEL, OU, &genre)) {
            continue;
        }
        let resume = format!("Import : {} et la DSN datent autrement un même contrat ; la DSN vaut.", piece);
        let note = incidents::Note { nature: incidents::LOGICIEL, resume: &resume, ou: OU, quoi: &genre, detail: d, trace: None, sans_contexte: true };
        match incidents::noter(&ctx.racine, &note) {
            Ok(Some(_)) => notes += 1,
            Ok(None) => {}
            Err(e) => eprintln!("Un contrat dit autrement ne se note pas au journal des incidents : {}", e.en_lignes()),
        }
    }
    if notes > 0 && incidents::envoi_actif(&ctx.racine) {
        incidents::envoyer(&ctx.racine);
    }
    notes
}

/// A l'ecriture d'un import : ce que l'import n'a pas ecrit d'une fiche (`FicheNonEcrite`), une fois par sorte au journal
/// des incidents, puis l'envoi ordinaire : l'editeur ameliore le lecteur, et comme les pieces restent dans `import/`, un
/// import d'apres les reprend. Un salarie sans nom se dit en clair (rien de lui n'y est) ; la phrase d'un refus se masque
/// comme une piece (`masquer_avec`) : elle peut porter une valeur lue. Un incident qui ne s'ecrit pas, ou un journal qui
/// ne se lit pas, se dit et l'import continue ; une table de lecture qui ne se lit plus (l'import vient de la lire), non.
/// Rend le nombre d'incidents notes.
pub(crate) fn noter_les_fiches_non_ecrites(ctx: &Contexte, non_ecrites: &[import::reponse::FicheNonEcrite]) -> socle::echec::R<usize> {
    use import::reponse::FicheNonEcrite;
    if non_ecrites.is_empty() {
        return Ok(0);
    }
    let voc = vocabulaire()?;
    let deja: BTreeSet<incidents::CleDIncident> = match incidents::lire(&ctx.racine) {
        Ok(lignes) => lignes.iter().map(|l| l.empreinte.clone()).collect(),
        Err(e) => {
            eprintln!("Le journal des incidents ne se lit pas : une fiche que l'import n'a pas écrite ne s'y note pas : {}", e.en_lignes());
            return Ok(0);
        }
    };
    let mut notes = 0;
    for n in non_ecrites {
        let (genre, resume, detail) = match n {
            FicheNonEcrite::SansNom => (
                "fiche non écrite : sans nom".to_string(),
                "Import : aucune pièce d'un salarié ne dit son nom ; sa fiche reste de côté, avec ses pièces.".to_string(),
                String::new(),
            ),
            FicheNonEcrite::PasCreee(phrase) => {
                let masquee = masquer_avec(phrase, voc);
                (format!("fiche non créée : {}", tete(&masquee, 120)), "Import : la fiche d'un salarié refuse de s'écrire ; elle reste de côté, avec ses pièces.".to_string(), masquee)
            }
            FicheNonEcrite::PasCompletee(phrase) => {
                let masquee = masquer_avec(phrase, voc);
                (format!("fiche non complétée : {}", tete(&masquee, 120)), "Import : une fiche qui existe refuse ce que l'import y ajoute ; elle reste telle quelle.".to_string(), masquee)
            }
        };
        if deja.contains(&incidents::empreinte(incidents::LOGICIEL, OU, &genre)) {
            continue;
        }
        let note = incidents::Note { nature: incidents::LOGICIEL, resume: &resume, ou: OU, quoi: &genre, detail: &detail, trace: None, sans_contexte: true };
        match incidents::noter(&ctx.racine, &note) {
            Ok(Some(_)) => notes += 1,
            Ok(None) => {}
            Err(e) => eprintln!("Une fiche que l'import n'a pas écrite ne se note pas au journal des incidents : {}", e.en_lignes()),
        }
    }
    if notes > 0 && incidents::envoi_actif(&ctx.racine) {
        incidents::envoyer(&ctx.racine);
    }
    Ok(notes)
}

/// Ce que l'incident dit d'un document non lu : son sort, le logiciel reconnu, ses pages, sa forme page par page et la
/// raison, masquees.
#[derive(serde::Serialize)]
struct Detail<'a> {
    sort: import::reponse::Sort,
    logiciel: Option<&'a str>,
    pages: usize,
    forme: Vec<FormeDePage<'a>>,
    raison: String,
}

/// Ce que l'incident dit d'une valeur non lue d'une DSN : ce qui est ecrit, masque, et le mois que la DSN declare.
#[derive(serde::Serialize)]
struct ValeurNonLue {
    ecrit: String,
    mois: Option<socle::mois::Mois>,
}

/// Ce que l'incident dit d'un fichier qui commence comme une DSN sans en etre une : la rubrique qui lui manque.
#[derive(serde::Serialize)]
struct PasUneDsnNotee {
    manque: droit::natures::RubriqueDeLaNorme,
}

/// Une page : son sort ; ce que le lecteur n'y a pas trouve (`PourLEditeur::Lecteur`), sinon la phrase que la personne
/// lit, masque ; deux bulletins de la meme paie, ce qui les rapproche ; et ce que la fabrique en a releve (ses mots, ses
/// polices, ses images, ses traits ; rien pour une page qu'elle n'a pas relevee).
#[derive(serde::Serialize)]
struct FormeDePage<'a> {
    page: usize,
    sort: import::reponse::Sort,
    raison: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    deux_bulletins: Option<import::reponse::DeuxBulletins>,
    #[serde(flatten)]
    releve: Option<&'a import::tri::PageLue>,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// LE MASQUE NE LAISSE PASSER AUCUN CHIFFRE NI AUCUN MOT HORS DU VOCABULAIRE : un nom, un NIR, un montant, une
    /// adresse deviennent leur forme ; un libelle et un code de rubrique DSN restent a leur place.
    #[test]
    fn le_masque_ne_laisse_passer_que_le_vocabulaire() {
        let voc: HashSet<String> = ["SALAIRE", "BRUT", "NOM", "CACHETS"].iter().map(|m| m.to_string()).collect();
        let page = "Nom : DUPONT Élodie  NIR 2 85 07 75 115 042 83\nSalaire brut   1 234,56 €  Cachets 3\n12 rue des Lilas 75011 Paris S21.G00.40.001";
        let m = masquer_avec(page, &voc);
        assert_eq!(
            m,
            "Nom : XXXXXX XXXXXX  XXX 9 99 99 99 999 999 99\nSalaire brut   9 999,99 €  Cachets 9\n99 XXX XXX XXXXX 99999 XXXXX S21.G00.40.001"
        );
        let sans_codes = m.replace("S21.G00.40.001", "");
        assert!(!sans_codes.chars().any(|c| c.is_numeric() && c != '9'), "{}", m);
        for mot in jeton().find_iter(&sans_codes) {
            let w = mot.as_str();
            assert!(voc.contains(&plie(w)) || w.chars().all(|c| c == 'X' || c == '9'), "{} a passe le masque", w);
        }
    }
}
