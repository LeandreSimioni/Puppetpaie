//! Les routes de l'import du passe d'une compagnie : ce qu'il ferait, rien d'ecrit (`importation-apercu`), ou en est
//! la boite aux lettres (`importation-etat`), l'import lui-meme (`importer`, `importation/ecrite.rs`) et la nature d'un
//! contrat importe (`importation-nature`).
//!
//! `importation-apercu` et `importer` lisent la boite aux lettres `import/` de la compagnie, et elle seule (`boite_d_import` ;
//! `import::bulletins`) : le tri, les DSN et AEM qu'il trouve (`import/dsn_aem.rs`, par `apercu_lu`), puis
//! les bulletins de paie.
//!
//! `contrats_nouveaux` : les contrats des AEM deposees que le registre de l'import retient (`import::attestes`) : un
//! contrat du meme salarie dont les dates chevauchent les siennes l'atteste deja.
//!
//! LES FICHES QUE L'IMPORT PROPOSE sont des fiches typees (`import::proposee::FicheProposee`), lues des formes des
//! pieces (`import::proposee::de`), avec la faute de chaque case qu'une piece portait hors de son type ; la convention
//! collective que les pieces declarent les accompagne (`Apercu::convention`), et c'est sous elle que les metiers se
//! resolvent.

use droit::fiche::Lue as _;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

use serde::Serialize;

use import::derniere_piece::DernierePiece;
use import::dsn_aem::{self, SalarieDeclare};
use import::proposee::{self, FicheProposee};
use import::reponse::{n_mots, DitPar, Ecart, EtatFiche, FicheImportee, FicheVisee, Importation, Origine, Source};
use crate::catalogue::{Acte, Fiche, Refus, FORME, OPERATION};
use crate::catalogue::Route;
use crate::catalogue::{Ecran, Place};
use crate::enveloppe::{self, en_json, Charge, Dite, Phrase, Porte, Rendu};
use droit::contexte::Contexte;
use droit::fiche::{ChampsEntreprise, ChampsSalarie, FauteDeCase, FicheEntrepriseDatee, FicheNommee, FicheSaisie, FicheSalarieDatee, Nir, NomDeFiche, NumeroObjetSpectacle, ValeurDeCase};
use socle::date::Jour;
use socle::echec::{Classe, R};
use socle::mois::MoisOuJour;
use crate::ecran::{ApresLeGeste, Depliant, DossierDuRang, EcranRendu, LigneDuDepliant, OuEstLeDossier, RangDeLEcran};
use socle::ecran::{EtatDEcran, Pastille};


/// Les routes de ce module, et leurs fiches : dans l'ordre d'un import (regarder, reprendre, dire la nature).
pub const ROUTES: &[Fiche] = &[
    Fiche {
        route: Route::ImportationEtat,
        geste: "Dire ce qui est repris d'un ancien logiciel, et la boîte où déposer.",
        charge: &super::SansCharge::CHARGE,
        exemple: r#"{}"#,
        rend: "phrase ; l'écran : encarts (la nature des contrats à dire), gestes (importer, avec la case compagnie et ses choix quand les pièces portent plusieurs entreprises et que rien ne dit laquelle est la compagnie ; importation-apercu, sous « Avancé »), rangs (le dossier d'import : tant que rien n'est repris, ce qu'on y met, ensuite ce qu'on fait d'un document oublié ; ce qui l'ouvre, et importation-deposer, qui y met des fichiers du poste, choisis ou lâchés sur l'écran ; l'historique repris ; pour démarrer, une fois l'historique repris, ce qui reste à remplir pour faire des paies, et enregistrer-fiche qui remplit dans sa boîte les cases des fiches ; par bloc, les personnes à reconnaître et leurs deux gestes importation-identite, la nature des contrats de chaque salarié (importation-nature : la nature à choisir parmi celles proposées, chacune avec les cases qu'elle ouvre) et le brut des paies que les pièces taisent (importation-brut), ce qui attend l'éditeur), replis (ce qu'on met dans le dossier d'import)",
        refus: &[OPERATION],
        acte: Acte::Lit,
        phrase: 0,
        // La porte de « Reprendre l'historique », visible dans la barre : c'est par la qu'une compagnie commence (`atelier/docs/IMPORT.md`,
        // « L'import ») ; une compagnie qui commence par l'import y arrive d'elle-même (`commencer_par_l_import`).
        ecran: Ecran::Rendu(Place::Configuration(droit::page::PageDeLaConfiguration::Import)),
    },
    Fiche {
        route: Route::ImportationApercu,
        geste: "Montre ce que l'import reprendrait (bulletins, DSN, AEM), sans rien écrire.",
        charge: &super::SansCharge::CHARGE,
        exemple: r#"{}"#,
        rend: "apres (poser_l_ecran) ; l'écran de importation-etat, et sous lui le compte rendu : encarts (combien de fichiers et leur sort, ce que chaque sorte de pièce donne, ce que la DSN qui arrive déclare autrement, ce qui le clôt), rangs (ce qui n'est pas repris et pourquoi, chaque fiche créée, complétée, ou dont il y a quelque chose à dire, et ses fautes), tableaux (fichier par fichier, replié : les fichiers d'un même sort et d'une même raison ensemble, les pages d'un PDF en détail ; les écarts des bulletins), gestes (« Reprendre », tant que rien n'est écrit)",
        refus: &[Refus { classe: Classe::Refuse, corriger: "les pièces que la phrase nomme" }, FORME],
        acte: Acte::Lit,
        phrase: 0,
        // Hors du chemin simple : on met les pieces dans `import/` et on importe (`importer` se rejoue). L'ecran de
        // l'import la rend en geste.
        ecran: Ecran::GesteAvance(Place::Configuration(droit::page::PageDeLaConfiguration::Import)),
    },
    Fiche {
        route: Route::Importer,
        geste: "Reprendre les pièces du dossier d'import : fiches, engagements importés.",
        charge: &ChargeImporter::CHARGE,
        exemple: r#"{}"#,
        rend: "ce que importation-apercu rend, écrit, et couleur, celle de la phrase : l'écran et son compte rendu (ce qui est repris, ce que la DSN qui arrive déclare autrement qu'une carte ou une fiche et ce qu'il en advient, les fichiers écrits et ses notes ; chaque fiche créée avec des valeurs fausses, et enregistrer-fiche qui corrige dans sa boîte ces seules cases ; avant d'écrire, ce que Reprendre reprendrait et les questions des personnes mises de côté) ; compagnie dite (des pièces de plusieurs entreprises) : l'import la prend pour la compagnie, sa fiche Employeur s'écrit avec le reste, et les pièces des autres sont « autre entreprise »",
        refus: &[Refus { classe: Classe::Refuse, corriger: "les pièces que la phrase nomme ; ou la compagnie, à choisir parmi les entreprises des pièces que la phrase nomme quand elles en portent plusieurs et que rien ne dit laquelle elle est ; dans une compagnie fictive, rien : elle ne reprend pas de pièces ; rien n'est écrit" }, FORME],
        acte: Acte::Ecrit,
        phrase: 0,
        // L'ecran de l'import la rend en geste.
        ecran: Ecran::Geste(Place::Configuration(droit::page::PageDeLaConfiguration::Import)),
    },
    Fiche {
        route: Route::ImportationNature,
        geste: "Dire la nature des contrats repris qu'aucune pièce ne dit.",
        charge: &crate::importation::nature::ChargeNature::CHARGE,
        exemple: r#"{"salarie":"TARTEMPION","nature":"cdi"}"#,
        rend: "ecrits, a_dire (ce qui reste à dire), permanents_declares ; ce que la charge tait se prend sur la DSN reprise",
        refus: &[Refus { classe: Classe::Refuse, corriger: "le salarié, la nature ou le champ que la phrase nomme ; dans une compagnie fictive, rien : elle ne reprend pas de pièces ; rien n'est écrit" }, FORME],
        acte: Acte::Ecrit,
        phrase: 0,
        // importation-etat la rend en geste (`ADire::enregistrer`).
        ecran: Ecran::Geste(Place::Configuration(droit::page::PageDeLaConfiguration::Import)),
    },
    Fiche {
        route: Route::ImportationBrut,
        geste: "Donner ou changer le salaire brut que les pièces d'une paie reprise taisent.",
        charge: &crate::importation::brut::ChargeBrut::CHARGE,
        exemple: r#"{"salarie":"TARTEMPION","mois":"2025-05","paie":{"bulletin":"15/2025"},"brut":"640.00"}"#,
        rend: "phrase, a_dire (les paies reprises dont les pièces ne disent pas le brut) ; le brut s'écrit à côté des pièces, une pièce qui le dit fait foi",
        refus: &[Refus { classe: Classe::Refuse, corriger: "la paie ou le brut que la phrase nomme ; dans une compagnie fictive, rien : elle ne reprend pas de pièces ; rien n'est écrit" }, FORME],
        acte: Acte::Ecrit,
        phrase: 0,
        // importation-etat la rend en geste (`BrutADire::enregistrer`).
        ecran: Ecran::Geste(Place::Configuration(droit::page::PageDeLaConfiguration::Import)),
    },
    Fiche {
        route: Route::ImportationIdentite,
        geste: "Dire si la personne d'une DSN est le salarié d'une fiche sans numéro (NIR).",
        charge: &crate::importation::identite::ChargeIdentite::CHARGE,
        exemple: r#"{"nir":"2850799999124","salarie":"TARTEMPION","reponse":"autre"}"#,
        rend: "phrase",
        refus: &[Refus { classe: Classe::Refuse, corriger: "le salarié ou la réponse que la phrase nomme ; dans une compagnie fictive, rien : elle ne reprend pas de pièces ; rien n'est écrit" }, FORME],
        acte: Acte::Ecrit,
        phrase: 0,
        ecran: Ecran::Geste(Place::Configuration(droit::page::PageDeLaConfiguration::Import)),
    },
    Fiche {
        route: Route::ImportationDeposer,
        geste: "Mettre des pièces dans le dossier d'import, sans rien reprendre.",
        charge: &ChargeDesPieces::CHARGE,
        exemple: r#"{"pieces":[{"nom":"bulletin-mars.pdf","contenu":"JVBERi0xLjQK"}]}"#,
        rend: "phrase (les pièces mises, et le nom de celle qui en prend un autre parce que le dossier en a déjà une de ce nom, différente) ; puis ce que importation-apercu rend du dossier, à la place de l'écran de l'import ; un aperçu qui refuse : sa phrase suit, et l'écran de l'import se relit",
        refus: &[Refus { classe: Classe::Refuse, corriger: "la pièce que la phrase nomme (vide, ou illisible) ; dans une compagnie fictive, rien : elle ne reprend pas de pièces ; rien n'est écrit" }, FORME],
        acte: Acte::Ecrit,
        phrase: 0,
        // L'ecran de l'import la rend en geste : son bouton fait choisir les fichiers, et ce qu'on lache sur l'ecran part
        // par elle.
        ecran: Ecran::Geste(Place::Configuration(droit::page::PageDeLaConfiguration::Import)),
    },
];

/// Une route de ce module.
pub fn route(porte: &Porte, charge: &Charge) -> R<Rendu> {
    // Chaque PDF de la boite aux lettres se releve une fois pour toute la route (`import::releve`).
    let _releves = import::releve::Releves::ouvrir();
    let ctx = porte.ctx;
    match porte.route {
        // La boite aux lettres `import/` entiere, bulletins compris (`import::bulletins`).
        Route::ImportationApercu => {
            let super::SansCharge {} = charge.lire()?;
            let (lu, a_dire) = crate::importation::bulletins::apercu_dossier(ctx)?;
            // Les entreprises des pieces viennent d'etre lues : l'ecran ne relit pas les pieces pour les connaitre.
            let ecran = etat_importation(ctx, Some(&a_dire))?.ecran;
            en_json(CompteRenduDeLImport::de(ctx, ecran, lu, &a_dire, None)?)
        }
        Route::ImportationEtat => {
            let _: super::SansCharge = charge.lire()?;
            en_json(etat_importation(ctx, None)?)
        }
        // Les mots lus sur les pieces scannees se rangent d'abord, l'import les lit ; s'il refuse, rien ne reste ecrit.
        Route::Importer => {
            import_ouvert(ctx)?;
            let c: ChargeImporter = charge.lire()?;
            let ecrites = match &c.lu_sur_image {
                Some(lus) => ranger_les_mots_lus(ctx, lus)?,
                None => Vec::new(),
            };
            let lu = match crate::importation::ecrite::importer(ctx, c.compagnie.as_ref()) {
                Ok(lu) => lu,
                Err(e) => return Err(remettre(e, ecrites)),
            };
            // L'ECRAN DE L'IMPORT SUR LA COMPAGNIE QUE L'IMPORT A LAISSEE : rouverte, elle porte ce qu'il vient d'ecrire.
            // L'import est ecrit : ce qui ne se relit pas ne le refuse pas, le compte rendu le dit a la place de l'ecran.
            let apres = crate::ouvrir(porte.options, None);
            let ecran = match apres.as_ref().map_err(Clone::clone).and_then(|c| etat_importation(c, None)) {
                Ok(e) => e.ecran,
                Err(e) => ecran_qui_ne_se_relit_pas(e),
            };
            en_json(CompteRenduDeLImport::de(ctx, ecran, lu, &BTreeMap::new(), apres.as_ref().ok())?)
        }
        // La nature des contrats repris qu'aucun bulletin ne dit.
        Route::ImportationNature => {
            import_ouvert(ctx)?;
            en_json(crate::importation::nature::dire(ctx, &charge.lire()?)?)
        }
        // Le brut d'une paie reprise que ses pieces taisent.
        Route::ImportationBrut => {
            import_ouvert(ctx)?;
            en_json(crate::importation::brut::dire(ctx, &charge.lire()?)?)
        }
        // La reponse a une question d'identite (`importation::identite`).
        Route::ImportationIdentite => {
            import_ouvert(ctx)?;
            en_json(crate::importation::identite::repondre(ctx, &charge.lire()?)?)
        }
        Route::ImportationDeposer => {
            import_ouvert(ctx)?;
            let mises = deposer(ctx, &charge.lire::<ChargeDesPieces>()?.pieces)?;
            match crate::importation::bulletins::apercu_dossier(ctx) {
                Ok((mut lu, a_dire)) => {
                    let ecran = etat_importation(ctx, Some(&a_dire))?.ecran;
                    lu.phrase = socle::phrase!("{} {}", mises, lu.phrase);
                    en_json(CompteRenduDeLImport::de(ctx, ecran, lu, &a_dire, None)?)
                }
                // Les pieces sont mises : un apercu qui refuse le dit apres elles, et l'ecran de l'import se relit.
                Err(e) if e.dit_un_manque() => en_json(PiecesMises { phrase: socle::phrase!("{} {}", mises, e.phrase) }),
                Err(e) => Err(e),
            }
        }
        autre => Err(enveloppe::route_inconnue(autre.nom())),
    }
}

/// Le dossier que `importation-apercu` et `importer` lisent : la boite aux lettres `import/` a la racine de la compagnie,
/// et elle seule (un seul dossier, pas de choix : `atelier/docs/IMPORT.md`, « L'import »).
///
/// LA BOITE AUX LETTRES DE LA COMPAGNIE SE CREE VIDE : `import/` qui n'existe pas encore est cree, et l'apercu (ou
/// l'import) n'a rien a reprendre, au lieu de refuser « dossier absent ».
pub(crate) fn boite_d_import(ctx: &Contexte) -> R<PathBuf> {
    let boite = ctx.racine.join(import::BOITE_AUX_LETTRES);
    if !boite.exists() {
        std::fs::create_dir_all(&boite).map_err(|e| socle::echec::du_disque(&boite, &e).reclasser(Classe::Disque))?;
    }
    Ok(boite)
}

// METTRE DES PIECES DANS LE DOSSIER D'IMPORT (Léandre, 13/12/2026 : « qu'on puisse cliquer déposer sur toute la page […]
// mettre un truc parcourir […] il n'y a pas besoin de case spéciale ») : la route ne fait que les copier ; reprendre
// reste le geste d'`importer`. Les pieces sont en lecture seule (`atelier/docs/IMPORT.md`, « L'import ») : une piece du
// dossier n'est jamais reecrite.

/// UN FICHIER CHOISI OU GLISSE DEPUIS LE POSTE (`catalogue::Forme::Fichiers`) : son nom sur le poste, un nom seul, et
/// ses octets en base64.
///
/// Un fichier choisi ou glissé depuis le poste, son nom et ses octets en base64 : une case `fichiers`,
/// `catalogue::Forme::Fichiers`, en porte plusieurs) ; ceux d'`importation-deposer` se copient dans le dossier
/// d'import, sa charge `ChargeDesPieces`.
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct FichierDuPoste {
    #[serde(deserialize_with = "socle::fichiers::ecrit_ailleurs::nom")]
    nom: socle::fichiers::NomDeFichier,
    contenu: String,
}

impl crate::declaration::ValeurDeLaCharge<crate::declaration::ParSaForme> for Vec<FichierDuPoste> {
    const FORME: crate::catalogue::Forme = crate::catalogue::Forme::Fichiers;
}

crate::declaration::charge! {
    /// La charge d'`importation-deposer` : les pieces a mettre dans le dossier d'import.
    #[derive(Debug, Clone)]
    pub(crate) struct ChargeDesPieces {
        pieces: Vec<FichierDuPoste> = crate::declaration::dit("Pièces", "les fichiers à mettre dans le dossier d'import, chacun son nom et ses octets en base64"),
    }
}

/// Ce qu'`importation-deposer` rend quand l'apercu du dossier refuse : la phrase, l'ecran de l'import se relit.
#[derive(Debug, Serialize)]
struct PiecesMises {
    phrase: Phrase,
}

impl Dite for PiecesMises {
    fn phrase(&self) -> &Phrase {
        &self.phrase
    }
}

/// LE GESTE QUI MET DES PIECES DANS LE DOSSIER D'IMPORT (`importation-deposer`, sous « Parcourir ») : son bouton fait
/// choisir les fichiers sur le poste, et ceux qu'on lache sur l'ecran de l'import partent par lui.
fn geste_deposer() -> GesteDeLEcranDeLImport {
    crate::imprevus::GesteDeRoute::avec_cases(Route::ImportationDeposer, crate::SansCharge {}, PARCOURIR, vec![crate::declaration::cle!(ChargeDesPieces, pieces)], crate::SansCharge {}, ChoixDeLImport { compagnie: None })
        .prenant_les_fichiers(LACHER)
        .parmi(ChargeDUnGesteDeLImport::Sans, ValeursDUnGesteDeLImport::Sans, ChoixDUnGesteDeLImport::Import)
}

const PARCOURIR: crate::catalogue::Affiche = crate::catalogue::Affiche::new("Parcourir…");
/// Ce que le dossier d'import dit de la facon d'y mettre des fichiers.
const GLISSER: &str = "Glissez vos fichiers sur la page, ou choisissez-les sur ce poste.";
/// Ce que dit l'ecran de l'import pendant qu'on y glisse des fichiers.
const LACHER: &str = "Lâchez pour les déposer dans le dossier d'import";

/// COPIE `pieces` DANS LE DOSSIER D'IMPORT, et dit ce qui y est mis, en nombres : la phrase est pour l'ecran, qui ne nomme
/// pas de fichier (`affiche::defaut`), et la personne voit ses pieces dans le compte rendu de l'import. Toutes se lisent
/// avant que rien ne s'ecrive : une piece vide ou illisible refuse. Une piece du meme nom qu'une piece du dossier : les
/// memes octets, elle y est deja ; d'autres, elle prend le premier nom libre (« bulletin (2).pdf »), et la phrase le dit.
fn deposer(ctx: &Contexte, pieces: &[FichierDuPoste]) -> R<String> {
    let lues = pieces
        .iter()
        .enumerate()
        .map(|(k, p)| match compagnie::problemes::base64_strict(&p.contenu) {
            None => Err(socle::refus!("La pièce n° {} ne se lit pas : rien n'est mis dans le dossier d'import.", k + 1)),
            Some(o) if o.is_empty() => Err(socle::refus!("La pièce n° {} est vide : rien n'est mis dans le dossier d'import.", k + 1)),
            Some(o) => Ok((&p.nom, o)),
        })
        .collect::<R<Vec<_>>>()?;
    if lues.is_empty() {
        return Err(socle::refus!("Aucune pièce à mettre dans le dossier d'import."));
    }
    let boite = boite_d_import(ctx)?;
    let (mut mises, mut deja, mut renommees) = (0usize, 0usize, 0usize);
    for (nom, octets) in lues {
        let mut ici = nom.clone();
        let mut rang = 1;
        loop {
            let chemin = boite.join(ici.texte());
            if !disque::fichiers::existe_lu(&chemin)? {
                disque::ecriture::ecrire_octets_sur_le_disque(&chemin, &octets)?;
                mises += 1;
                if rang > 1 {
                    renommees += 1;
                }
                break;
            }
            if disque::fichiers::octets(&chemin).map_err(|e| socle::echec::du_disque(&chemin, &e).reclasser(Classe::Disque))? == octets {
                deja += 1;
                break;
            }
            rang += 1;
            let p = Path::new(nom.texte());
            let suite = match (p.file_stem(), p.extension()) {
                (Some(s), Some(x)) => format!("{} ({}).{}", s.to_string_lossy(), rang, x.to_string_lossy()),
                _ => format!("{} ({})", nom.texte(), rang),
            };
            ici = socle::fichiers::NomDeFichier::lire(&suite)?;
        }
    }
    let mut dit = Vec::new();
    match mises {
        0 => {}
        1 => dit.push("Une pièce déposée dans le dossier d'import.".to_string()),
        n => dit.push(format!("{} pièces déposées dans le dossier d'import.", n)),
    }
    match renommees {
        0 => {}
        1 => dit.push("L'une portait le nom d'une autre pièce du dossier : son nom est suivi d'un numéro.".to_string()),
        n => dit.push(format!("{} portaient le nom d'une autre pièce du dossier : leur nom est suivi d'un numéro.", n)),
    }
    match deja {
        0 => {}
        1 => dit.push("Une pièce y était déjà.".to_string()),
        n => dit.push(format!("{} pièces y étaient déjà.", n)),
    }
    Ok(dit.join(" "))
}

/// LE LECTEUR DES PIECES EN IMAGE que la fenetre sert (`LECTEUR`, `importation::lecteur`).
pub use crate::importation::lecteur;

/// UNE PIECE DU DOSSIER D'IMPORT de la compagnie de racine `racine`, par son chemin dans le dossier (`chemin`, tel que le
/// geste « Lire les pièces scannées » le nomme), et ce qu'elle est pour le navigateur : ses octets, que la page lit pour
/// en reconnaitre les mots. Une piece qui n'est ni un PDF ni une image d'une page (`importation::lecture`), un chemin qui
/// sort du dossier, ou une piece qui n'y est plus, se refuse.
pub fn piece_de_l_import(racine: &Path, chemin: &str) -> R<(Vec<u8>, &'static str)> {
    let disque = piece_dans_la_boite(&racine.join(import::BOITE_AUX_LETTRES), chemin)?;
    let mime = match crate::importation::lecture::image_d_une_page(&disque)? {
        Some(i) => i.mime(),
        None => "application/pdf",
    };
    let octets = disque::fichiers::octets(&disque).map_err(|e| socle::echec::du_disque(&disque, &e).reclasser(Classe::Disque))?;
    if mime == "application/pdf" && !octets.starts_with(b"%PDF") {
        return Err(socle::echec::refus(format!("La pièce {} n'est ni un PDF ni une image : elle ne se lit pas ici.", chemin)));
    }
    Ok((octets, mime))
}

/// LA PIECE `texte` DE LA BOITE D'IMPORT `boite`, sur le disque : un chemin relatif (`CheminRelatif`), qui reste sous
/// la boite, nom par nom. Un chemin qui en sort (sous Windows, `C:/x.pdf` : la lettre d'un disque remplace la boite) se
/// refuse ; une piece qui n'y est plus le dit ; le disque qui refuse de le dire remonte tel quel.
fn piece_dans_la_boite(boite: &Path, texte: &str) -> R<PathBuf> {
    let chemin = socle::fichiers::CheminRelatif::lire(texte).map_err(|e| e.reclasser(Classe::Refuse))?;
    let disque = chemin.dans(boite);
    if !disque.starts_with(boite) {
        return Err(socle::echec::refus(format!("{} n'est pas une pièce du dossier d'import. Rien n'est lu.", texte)));
    }
    if !disque::fichiers::existe_lu(&disque)? {
        return Err(socle::echec::refus(format!("La pièce {} n'est plus dans le dossier d'import : relancez l'import.", texte)));
    }
    Ok(disque)
}

/// Un dossier de travail temporaire du systeme, propre a cet appel (a effacer avant de rendre).
pub(crate) fn dossier_de_travail() -> PathBuf {
    // Les nanosecondes depuis 1970 (avant : leur distance) font la marque.
    let marque = match std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH) {
        Ok(d) => d.as_nanos(),
        Err(e) => e.duration().as_nanos(),
    };
    disque::fichiers::dossier_temporaire().join(format!("puppetpaie-tri-{}-{}", socle::processus::numero(), marque))
}

/// Chaque mot d'un texte avec sa première lettre en capitale ; rien s'il manque.
pub(crate) fn titre_de(v: Option<&str>) -> Option<String> {
    v.map(str::trim).filter(|t| !t.is_empty()).map(declarations::champs::titre)
}

/// Les champs DECLARES que la DSN disait autrement que la fiche.
fn ecarts<P: FicheSaisie>(fiche: &P, declare: &P, mois: socle::mois::Mois) -> R<Vec<Ecart>> {
    let mut out = Vec::new();
    for c in droit::cases_des_fiches::fiche(P::NOM)?.into_iter().filter(|c| c.declare) {
        let (Some(b), Some(a)) = (declare.valeur_ecrite(c.cle), fiche.valeur_ecrite(c.cle)) else { continue };
        // Une case vide ou « A COMPLETER » n'est pas un ecart : l'import la complete (`import::completer`).
        if crate::fiches::case_vide(Some(&a)) || a.en_mots() == b.en_mots() {
            continue;
        }
        // Une structure (la banque) ne differe que par ce que la DSN en declare : ses notes et autres cases restent.
        if let (Some(x), Some(y)) = (a.cases(), b.cases()) {
            let dans_la_fiche = |k: &str| x.iter().find(|(xk, _)| xk == k).and_then(|(_, v)| v.as_ref()).map(ValeurDeCase::en_mots);
            if y.iter().all(|(k, v)| dans_la_fiche(k) == v.as_ref().map(ValeurDeCase::en_mots)) {
                continue;
            }
        }
        out.push(Ecart::new(c.cle, a, DitPar::Dsn { dsn: b, mois }));
    }
    Ok(out)
}

/// Ce qu'une fiche neuve recoit d'une DSN, et la faute de chaque case que la DSN porte hors de son type.
fn fiche_salarie(decl: &SalarieDeclare) -> R<(ChampsSalarie, Vec<FauteDeCase>)> {
    let emploi = decl.emploi.as_ref();
    // Le statut de bareme se lit au metier du code emploi France Travail, a defaut au code PCS dont la fiche deposee le
    // fonde (`CodePcsEse::statut_de_sa_fiche`) ; sinon rien ne le dit, la case reste vide et le calcul la demande.
    let m = match emploi.and_then(|e| e.code_emploi_ft.as_ref()) {
        Some(code) => droit::emplois::metier(code)?,
        None => None,
    };
    let statut = match (&m, emploi.and_then(|e| e.pcs_ese.as_ref())) {
        (Some(m), _) => Some(m.statut()),
        (None, Some(pcs)) => pcs.statut_de_sa_fiche(),
        (None, None) => None,
    };
    // L'EMPLOI EN CLAIR d'un metier : son libelle, au feminin pour une salariee (le sexe que porte son NIR), comme quand
    // on le choisit dans la fiche (`routes::mois::emploi`) ; la forme declaree reste celle de la DSN. Le metier est celui
    // du code emploi, sinon celui du catalogue que nomme l'intitule declare (S21.G00.40.006), s'il en nomme un seul
    // (`emplois::par_intitule`, comme pour un bulletin). Le libelle ne depend ni de la convention ni de la qualite de
    // cadre : il se lit sur le metier.
    let du_catalogue = match m {
        Some(m) => Some(m),
        None => match emploi.and_then(|e| e.emploi.as_deref()) {
            Some(intitule) => match droit::emplois::par_intitule(intitule)? {
                Some((m, _)) => Some(m),
                None => None,
            },
            None => None,
        },
    };
    let femme = decl.individu.identite.nir.as_ref().and_then(Nir::sexe) == Some(droit::fiche::Sexe::Feminin);
    let emploi_affichage = du_catalogue.map(|m| if femme { m.feminin() } else { m.libelle() }).filter(|l| !l.is_empty());
    // Ce que la fiche neuve recoit d'une DSN, a cote de son identite et de son emploi (`SalarieDeclare::fiche`).
    let (mut f, fautes) = decl.fiche()?;
    let de_la_dsn = ChampsSalarie {
        nir: decl.individu.identite.nir.clone(),
        nir_cle: decl.individu.identite.nir.as_ref().and_then(droit::fiche::CleNir::du_nir),
        initiales_contrat: Some(decl.initiales.clone()).filter(|i| !i.is_empty()),
        date_anciennete: decl.premier_contrat,
        statut,
        emploi_affichage,
        ..ChampsSalarie::default()
    };
    f.fondre(&de_la_dsn);
    Ok((crate::fiches::comblee::<FicheSalarieDatee>(&f)?, fautes))
}

/// La fiche Employeur `f`, comblee de ses formes lisibles ; son nom en clair, celui de sa raison sociale en capitales
/// initiales, quand rien ne le dit.
pub(crate) fn entreprise_comblee(f: &ChampsEntreprise) -> R<ChampsEntreprise> {
    let mut f = crate::fiches::comblee::<FicheEntrepriseDatee>(f)?;
    if f.nom_affichage.remplie().is_none() {
        if let Some(t) = titre_de(f.raison_sociale.portee()) {
            f.nom_affichage = Some(t);
        }
    }
    Ok(f)
}

/// LA FICHE ENTREPRISE QUE LES DSN DONNENT : ce qu'elles declarent de l'entreprise, son Siret, sa licence, son nom en
/// clair. La fiche porte un numero de licence, comme quand on le saisit : le premier que les pieces donnent (`licences` :
/// chaque numero lu, avec le mois ou il apparait, du plus ancien au plus recent), qui vaut de tout temps ; ceux qui le
/// suivent se datent du mois ou les pieces le changent, a l'ecriture (`Apercu::licences`,
/// `routes::fiches::dater_licences_suivantes`), comme un numero renouvele se saisit « a partir du ».
fn fiche_entreprise(lecture: &dsn_aem::LectureDsn) -> R<(ChampsEntreprise, Vec<FauteDeCase>)> {
    let (mut e, fautes) = dsn_aem::fiche_entreprise(&lecture.entreprise)?;
    if let (Some(s), Some(n)) = (&lecture.entreprise.siren, &lecture.entreprise.nic) {
        e.siret = Some(droit::fiche::Siret::de(s, n));
    }
    if let Some((_, l)) = lecture.licences.first() {
        e.licence_spectacle = Some(l.clone());
    }
    Ok((entreprise_comblee(&e)?, fautes))
}

/// Une fiche que l'import creerait : ou elle va dans la reponse, ce qu'elle porte, et les fautes des cases que ses pieces
/// portaient hors de leur type (elles se redemandent tant que la case reste vide).
pub(crate) struct ACreer {
    /// Le rang dans `salaries` ou `spectacles` de la reponse ; rien pour l'entreprise.
    pub(crate) rang: Option<usize>,
    pub(crate) donnees: FicheProposee,
    pub(crate) fautes: Vec<FauteDeCase>,
}

impl ACreer {
    /// Le NIR de la fiche d'un salarie a creer.
    pub(crate) fn nir(&self) -> Option<&Nir> {
        self.donnees.salarie().and_then(|s| s.nir.as_ref())
    }
}

/// Ce que l'import ferait : la reponse (`sortie_json.importation`), et ce dont l'ecriture a besoin.
pub(crate) struct Apercu {
    pub(crate) reponse: Importation,
    pub(crate) a_creer: Vec<ACreer>,
    /// Les fiches existantes que l'import completerait (`import::completer`).
    pub(crate) a_completer: Vec<crate::importation::completer::ACompleter>,
    pub(crate) contrats: Vec<dsn_aem::ContratAtteste>,
    /// Les versements declares par les DSN, rattaches a une fiche (`None` : a creer).
    pub(crate) paies: Vec<engagement::importe::PaieLue>,
    /// LES CONTRATS QUE L'IMPORT RETIENT, de toutes les pieces (AEM deposees, AEM en PDF, bulletins, certificats) : le
    /// registre de l'import les a dits nouveaux (`import::attestes`). Chacun avec le NIR qui le rattache (`salarie` est
    /// `None` tant que la fiche n'existe pas) et le bloc du compte rendu qui le compte.
    pub(crate) contrats_attestes: Vec<import::attestes::Retenu>,
    /// CE QUE L'IMPORT CHANGE AUX CONTRATS DE L'HISTORIQUE : le contrat qu'un certificat atteste, reduit aux mois qu'il atteste
    /// seul ou retire, celui d'une AEM que le bulletin remplace (`import::attestes`).
    pub(crate) contrats_changes: Vec<import::attestes::Change>,
    /// La suite des licences que les pieces donnent (mois, numero), la plus ancienne d'abord.
    pub(crate) licences: Vec<(socle::mois::Mois, String)>,
    /// Les contrats que la DSN declare payes sans que les nets de leur versement se rattachent a eux (`PaieDuContrat::nets`).
    pub(crate) sans_nets: Vec<SansNets>,
    /// LA CONVENTION COLLECTIVE QUE LES DSN DECLARENT pour l'entreprise (S21.G00.11.022, a defaut S21.G00.40.017 :
    /// `declarations::dsn_lue`), la plus recente ; rien si aucune ne la dit.
    pub(crate) convention: Option<droit::fiche::Idcc>,
    /// Les versements des individus mis de cote (`Importation::identites`), par nom de la DSN qui les declare.
    pub(crate) paies_en_question: HashMap<String, usize>,
    /// LE MATRICULE QUE LA DERNIERE DSN DECLARE POUR LE SALARIE D'UNE FICHE QUI EXISTE (S21.G00.30.019), quand elle en
    /// declare un : `importation::matricules` en fait foi.
    pub(crate) matricules_declares: Vec<(droit::contexte::IdSalarie, droit::fiche::Matricule)>,
    /// LA PIECE QUI DONNE SON MATRICULE A UNE FICHE NEUVE, par le NIR de la fiche : la premiere qui le porte (la DSN
    /// passe avant les bulletins, qui completent ce qu'elle cree) ; `importation::matricules` la nomme.
    pub(crate) matricules_lus_dans: HashMap<Option<Nir>, Source>,
    /// CE QUE LES PIECES DISENT DE LA DERNIERE FOIS QU'ELLES PORTENT UN SALARIE, par son NIR (aucun pour un individu que
    /// la DSN declare sans lui) : ses contrats des DSN et des AEM deposees ici ; les bulletins, les certificats et les AEM
    /// en PDF s'y ajoutent (`importation::bulletins`), puis chaque fiche de salarie a creer en est rangee, active ou
    /// archivee (`importation::bulletins::ranger_les_salaries`).
    pub(crate) derniere_piece: HashMap<Option<Nir>, DernierePiece>,
}

/// Les paies de l'historique, par ce qui les reconnait d'un import a l'autre (`engagement::importe::PaieLue::cle`).
pub(crate) type DejaReprises = HashSet<(socle::mois::Mois, Option<droit::contexte::IdSalarie>, engagement::importe::CleDePaieVersee)>;

impl Apercu {
    /// RIEN A FAIRE, LA SEULE REGLE : aucune fiche a creer ni a completer, et chaque paie de l'apercu est deja dans
    /// l'historique (`deja`). L'apercu des DSN la pose (`apercu_lu`) ; l'import des bulletins la repose apres avoir retire
    /// de l'apercu les paies deja payees ici (`importation::bulletins`).
    pub(crate) fn rien_a_faire(&self, deja: &DejaReprises) -> bool {
        self.a_creer.is_empty() && self.a_completer.is_empty() && self.paies.iter().all(|x| deja.contains(&x.cle()))
    }
}

/// UN CONTRAT QUE LA DSN DECLARE SANS SES NETS : son versement paie aussi d'autres contrats (`avec`), ou plusieurs
/// versements le paient (`avec` vide). La DSN lui attribue son brut et ses bases ; ses nets et son prelevement viennent de
/// son bulletin, et sans lui l'apercu le dit (`phrase`).
#[derive(Clone, Debug)]
pub(crate) struct SansNets {
    pub(crate) mois: socle::mois::Mois,
    pub(crate) nir: Option<Nir>,
    pub(crate) contrat: engagement::numeros::NumeroContrat,
    pub(crate) qui: String,
    pub(crate) avec: Vec<engagement::numeros::NumeroContrat>,
}

impl SansNets {
    /// Ce que l'apercu dit d'un tel contrat qu'aucun bulletin ne complete.
    pub(crate) fn phrase(&self) -> String {
        let pourquoi = match self.avec.as_slice() {
            [] => "plusieurs versements de la DSN le paient".to_string(),
            [un] => format!("son versement dans la DSN paie aussi le contrat {}", un),
            autres => format!("son versement dans la DSN paie aussi les contrats {}", autres.iter().map(engagement::numeros::NumeroContrat::as_str).collect::<Vec<_>>().join(", ")),
        };
        format!(
            "{}, contrat {} ({}) : {}, sans dire ses nets ni son prélèvement à la source, et aucun bulletin ne les donne. L'engagement est repris sans ses nets : importez son bulletin.",
            self.qui,
            self.contrat,
            self.mois.libelle(socle::mois::Graphie::Accentuee),
            pourquoi
        )
    }
}

/// Le salarie qu'une DSN declare, en clair : son nom, son prenom.
fn libelle_de(i: &declarations::dsn_lue::IndividuDeclare) -> String {
    [i.identite.nom.clone(), i.identite.prenoms.as_deref().map(declarations::champs::titre)].into_iter().flatten().collect::<Vec<_>>().join(" ")
}

/// LE NOM QUE LA PERSONNE A DONNE A LA COMPAGNIE (« Ajouter une compagnie ») reste le sien : la fiche que l'import cree
/// garde son nom et sa raison sociale, que les pieces ecrivent en capitales (S21.G00.06.003) ; changer le nom d'une
/// fiche demande une date d'effet que l'import ne devine pas.
pub(crate) fn garder_le_nom(ctx: &Contexte, e: &mut ChampsEntreprise) {
    if let Some(n) = ctx.entreprise.nom_affichage.remplie().filter(|v| !v.trim().is_empty()) {
        e.nom_affichage = Some(n.to_string());
    }
    if ctx.entreprise.raison_sociale.remplie().is_some_and(|v| !v.trim().is_empty()) {
        e.raison_sociale = ctx.entreprise.raison_sociale.clone();
    }
}

/// Les paies versees des engagements importes, une par mois.
pub(crate) fn paies_historique(ctx: &Contexte) -> R<Vec<engagement::importe::PaieRelue>> {
    engagement::importe::paies_lues(&ctx.lu)
}

/// UN CONTRAT QU'UN VERSEMENT DE LA DSN PAIE, EN PAIE VERSEE : ses dates, et ce que la DSN lui attribue
/// (`dsn_aem::PaieDeclaree`), tel qu'elle l'ecrit (`declarations::dsn_lue::lire` : un montant ou une date qui ne se lit
/// pas reste vide). Son activite du mois (S21.G00.53 de type 01, hors rappel : `dsn_lue::Mesures`) y passe telle
/// qu'elle est declaree, au centieme pres (`PaieVersee::heures`) ; une mesure nulle ne dit rien. Le contrat d'usage
/// qu'elle declare (S21.G00.40.007 et .021) y pose sa nature (`droit::natures::d_usage_declaree`).
fn paie_declaree(p: &dsn_aem::PaieDeclaree, periode: Option<socle::date::PeriodeOuverte>, objet: Option<NumeroObjetSpectacle>) -> R<engagement::importe::PaieVersee> {
    use engagement::importe::{CleDePaieVersee, PaieVersee};
    let (c, d) = (p.contrat.as_ref(), &p.paie);
    let mut x = PaieVersee::vide(CleDePaieVersee::Dsn(d.numero.clone()));
    x.nir = d.nir.clone();
    x.numero_objet = objet;
    (x.periode, x.verse_le, x.quotite, x.motif_recours) = (periode, d.verse_le, c.and_then(|c| c.quotite), c.and_then(|c| c.motif_recours));
    x.nature = match c {
        Some(c) => droit::natures::d_usage_declaree(c.nature_dsn.as_deref(), c.motif_recours)?,
        None => None,
    };
    (x.brut, x.bases, x.assiette_taxe_apprentissage) = (d.mesures.brut, d.bases.clone(), d.taxe_apprentissage);
    let m = &d.mesures;
    (x.heures, x.cachets, x.jours) = (Some(m.heures).filter(|h| !h.est_nul()), Some(m.cachets).filter(|c| !c.est_nul()), Some(m.jours).filter(|j| !j.est_nul()));
    // Un taux que la DSN n'ecrit pas comme la norme n'en est pas un : vide (`dsn_lue`).
    if let Some(n) = &d.nets {
        x.nets = n.clone();
    }
    (x.depose_le, x.fichier, x.etablissement) = (p.depot, p.fichier.clone(), p.etablissement.clone());
    // L'emploi que la DSN declare pour ce contrat, sans ce que sa nature fixe (`EmploiDeclare::du_salarie`).
    x.emploi_declare = match c {
        Some(c) => c.emploi.du_salarie()?.ecrit(),
        None => None,
    };
    Ok(x)
}

/// UN SPECTACLE QUE L'IMPORT CREE d'un numero d'objet qu'aucune fiche ne porte : sans titre (les pieces n'en impriment
/// pas, ou il se propose a valider : la note `titre_propose` de la fiche), actif s'il a ete declare dans l'annee.
#[derive(Serialize)]
pub(crate) struct SpectacleDesPieces {
    pub(crate) titre: &'static str,
    pub(crate) numero_objet: NumeroObjetSpectacle,
    pub(crate) actif: bool,
    pub(crate) note: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) code_analytique: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) titre_propose: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) titre_lu_dans: Option<&'static str>,
}

/// L'apercu de ce qu'un dossier de DSN et un dossier d'AEM donneraient (l'un ou l'autre peut manquer : rien n'en
/// vient). `a_venir` : des NIR dont une fiche sera creee d'ailleurs (les bulletins) -- un contrat atteste qui les
/// porte n'est pas « sans fiche ».
pub(crate) fn apercu_lu(
    ctx: &Contexte,
    dsn: Option<&Path>,
    aem: Option<&Path>,
    aujourdhui: socle::date::Jour,
    a_venir: &HashSet<Nir>,
) -> R<Apercu> {
    let lecture = match &dsn {
        Some(d) => dsn_aem::lire_dsn(d)?,
        None => dsn_aem::LectureDsn::aucune(),
    };
    let mut avertissements: Vec<String> = lecture.illisibles.iter().map(|f| format!("DSN illisible, ignorée : {}", f)).collect();
    // DES DSN DE PLUSIEURS ETABLISSEMENTS : la paie reprise de chacun compte a son etablissement quand la fiche Employeur
    // le porte, sinon au siege (`engagement::importe::PaieVersee::etablissement_dans`) ; ce qui manque a la fiche se dit.
    if lecture.etablissements.len() > 1 {
        avertissements.push(format!(
            concat!("les DSN déclarent plusieurs établissements (S21.G00.11.001 : {}) : ajoutez à la fiche Employeur ceux qu'elle ne porte pas (", droit::page!(Employeur), " › Avancé, « Autres établissements ») ; d'ici là, leurs paies comptent au siège"),
            lecture.etablissements.iter().map(|n| &**n).collect::<Vec<_>>().join(", ")
        ));
    }
    if lecture.nics_siege.iter().any(|n| !lecture.etablissements.contains(n)) && !lecture.etablissements.is_empty() {
        avertissements.push(format!(
            "le siège de l'entreprise (S21.G00.06.002 : {}) n'est pas l'établissement déclaré (S21.G00.11.001) : la fiche Employeur porte l'établissement, et le moteur déclare son NIC aux deux places",
            lecture.nics_siege.iter().map(|n| &**n).collect::<Vec<_>>().join(", ")
        ));
    }
    // LES CONVENTIONS QUI DIVERGENT, d'un contrat a l'autre ou d'une DSN a l'autre (`dsn_aem::LectureDsn::conventions`).
    avertissements.extend(lecture.conventions_divergentes());

    // 1. L'entreprise : seulement si la fiche est vide.
    let mut entreprise: Option<FicheImportee> = None;
    let mut a_creer_liste: Vec<ACreer> = Vec::new();
    let mut a_completer: Vec<crate::importation::completer::ACompleter> = Vec::new();
    if !lecture.entreprise.est_vide() {
        let (mut e, fautes) = fiche_entreprise(&lecture)?;
        garder_le_nom(ctx, &mut e);
        if ctx.entreprise.siren.is_none() {
            let libelle = match e.raison_sociale.en_texte() {
                Some(r) => r,
                None => "L'employeur, sans raison sociale".to_string(),
            };
            let e = FicheProposee::Entreprise(e);
            let anomalies = crate::importation::fiches::verifier_comme_a_l_ecriture(&e, &fautes)?;
            entreprise = Some(FicheImportee::new(FicheVisee::ACreer(NomDeFiche::Entreprise), &libelle, EtatFiche::ACreer, Vec::new(), anomalies, &e));
            a_creer_liste.push(ACreer { rang: None, donnees: e, fautes });
        } else {
            let libelle = match ctx.entreprise.raison_sociale.portee() {
                Some(r) => r.to_string(),
                None => "L'employeur, sans raison sociale".to_string(),
            };
            let fiche: &ChampsEntreprise = &ctx.entreprise;
            // L'entreprise ne se lit que dans les DSN : sans DSN, rien a quoi comparer la fiche.
            let mut ec = Vec::new();
            if let Some(m) = lecture.dernier_mois {
                ec = ecarts(fiche, &dsn_aem::fiche_entreprise(&lecture.entreprise)?.0, m)?;
            }
            let mut f = FicheImportee::new(FicheVisee::Nommee(FicheNommee::Entreprise), &libelle, EtatFiche::Existante, ec, Vec::new(), &FicheProposee::vide(NomDeFiche::Entreprise));
            let champs = FicheProposee::Entreprise(crate::importation::completer::champs_a_completer::<FicheEntrepriseDatee>(fiche, &e)?);
            f.noter(&champs.valeurs_dites(), &Origine::dsn(lecture.dernier_mois));
            f.ajouter_anomalies(crate::importation::fiches::redemandees(fiche, &fautes)?);
            entreprise = Some(f);
            crate::importation::completer::ajouter(&mut a_completer, FicheNommee::Entreprise, &champs)?;
        }
    }

    // 2. Les salaries, par NIR.
    let mut par_nir: HashMap<Nir, droit::contexte::IdSalarie> = HashMap::new();
    for (cle, s) in &ctx.salaries {
        if let Some(n) = s.nir.dite() {
            par_nir.insert(n.clone(), cle.clone());
        }
    }
    // UN INDIVIDU QUI RESSEMBLE AU SALARIE D'UNE FICHE SANS NIR ne se cree pas : l'import demande si c'est la meme
    // personne, et n'ecrit rien de lui (ni fiche, ni contrat, ni paie) tant que la compagnie n'a pas repondu
    // (`importation::identite`).
    let identites = crate::importation::identite::questions(ctx, &lecture.salaries, a_venir)?;
    let en_question: HashSet<Nir> = identites.iter().map(|q| q.nir.clone()).collect();
    let mut ordre: Vec<&SalarieDeclare> = lecture.salaries.iter().collect();
    ordre.sort_by(|a, b| a.mois.cmp(&b.mois));
    let mut salaries = Vec::new();
    // Les NIR des fiches a creer ; aucun pour un individu que la DSN declare sans NIR.
    let mut cles_a_venir: HashSet<Option<Nir>> = HashSet::new();
    let mut matricules_declares = Vec::new();
    let mut matricules_lus_dans: HashMap<Option<Nir>, Source> = HashMap::new();
    for decl in ordre {
        if decl.individu.identite.nir.as_ref().is_some_and(|n| en_question.contains(n)) {
            continue;
        }
        let libelle = libelle_de(&decl.individu);
        if let Some(cle) = decl.individu.identite.nir.as_ref().and_then(|n| par_nir.get(n)) {
            if let Some(m) = &decl.individu.code_salarie {
                matricules_declares.push((cle.clone(), m.clone()));
            }
            let fiche = &ctx.salaries[cle].champs;
            let ec = ecarts(fiche, &decl.fiche()?.0, decl.mois)?;
            let mut entree = FicheImportee::new(FicheVisee::Nommee(FicheNommee::Salarie(cle.clone())), &libelle, EtatFiche::Existante, ec, Vec::new(), &FicheProposee::vide(NomDeFiche::Salarie));
            let (proposee, fautes) = fiche_salarie(decl)?;
            let champs = FicheProposee::Salarie(crate::importation::completer::champs_a_completer::<FicheSalarieDatee>(fiche, &proposee)?);
            entree.noter(&champs.valeurs_dites(), &Origine::dsn(Some(decl.mois)));
            entree.ajouter_anomalies(crate::importation::fiches::redemandees(fiche, &fautes)?);
            crate::importation::completer::ajouter(&mut a_completer, FicheNommee::Salarie(cle.clone()), &champs)?;
            salaries.push(entree);
            continue;
        }
        let (donnees, fautes) = fiche_salarie(decl)?;
        if donnees.code_salarie.as_ref().is_some_and(|m| !m.trim().is_empty()) {
            matricules_lus_dans.entry(decl.individu.identite.nir.clone()).or_insert(Source::Dsn);
        }
        let donnees = FicheProposee::Salarie(donnees);
        let anomalies = crate::importation::fiches::verifier_comme_a_l_ecriture(&donnees, &fautes)?;
        salaries.push(FicheImportee::new(FicheVisee::ACreer(NomDeFiche::Salarie), &libelle, EtatFiche::ACreer, Vec::new(), anomalies, &donnees));
        a_creer_liste.push(ACreer { rang: Some(salaries.len() - 1), donnees, fautes });
        cles_a_venir.insert(decl.individu.identite.nir.clone());
    }

    cles_a_venir.extend(a_venir.iter().filter(|n| !par_nir.contains_key(*n)).cloned().map(Some));

    // 3. Les spectacles, par numero d'objet -- ceux des DSN et ceux des AEM.
    let (contrats, illisibles, fautes) = match &aem {
        Some(d) => dsn_aem::lire_aem(d)?,
        None => (Vec::new(), Vec::new(), Vec::new()),
    };
    avertissements.extend(illisibles.iter().map(|f| format!("AEM illisible, ignorée : {}", f)));
    avertissements.extend(fautes.iter().map(|f| format!("AEM : {}", f)));
    let n_aem = contrats.iter().map(|c| c.fichier.clone()).collect::<HashSet<_>>().len();
    // Ce que les DSN et les AEM deposees disent de la derniere fois qu'elles portent chaque salarie : le contrat.
    let mut derniere_piece: HashMap<Option<Nir>, DernierePiece> = HashMap::new();
    for decl in &lecture.salaries {
        derniere_piece.entry(decl.individu.identite.nir.clone()).or_default().suivre(decl.derniere_piece);
    }
    for c in &contrats {
        derniere_piece.entry(Some(c.nir.clone())).or_default().contrat(c.periode.fin());
    }
    struct Objet {
        numero: NumeroObjetSpectacle,
        premier: socle::mois::Mois,
        dernier: socle::mois::Mois,
        contrats: usize,
        aem: bool,
    }
    let mut objets: Vec<Objet> = lecture
        .objets
        .iter()
        .map(|o| Objet { numero: o.numero.clone(), premier: o.premier_mois, dernier: o.dernier_mois, contrats: o.contrats, aem: o.source == Source::Aem })
        .collect();
    for c in &contrats {
        let Some(numero) = &c.numero_objet else {
            continue;
        };
        let m = c.periode.fin().mois_civil();
        let i = match objets.iter().position(|o| o.numero == *numero) {
            Some(i) => i,
            None => {
                objets.push(Objet { numero: numero.clone(), premier: m, dernier: m, contrats: 0, aem: true });
                objets.len() - 1
            }
        };
        if objets[i].aem {
            if m > objets[i].dernier {
                objets[i].dernier = m;
            }
            objets[i].contrats += 1;
        }
    }
    let mut connus: HashMap<String, droit::contexte::IdSpectacle> = HashMap::new();
    for (cle, sp) in &ctx.spectacles {
        if let Some(n) = sp.numero_objet.portee() {
            connus.insert(n.to_uppercase(), cle.clone());
        }
    }
    objets.sort_by(|a, b| a.premier.cmp(&b.premier));
    let mut spectacles = Vec::new();
    for o in &objets {
        if let Some(cle) = connus.get(&o.numero.to_uppercase()) {
            let titre = match ctx.spectacles[cle].titre.portee() {
                Some(t) => t.to_string(),
                None => "Spectacle sans titre".to_string(),
            };
            spectacles.push(FicheImportee::new(FicheVisee::Nommee(FicheNommee::Spectacle(cle.clone())), &format!("{} ({})", titre, o.numero), EtatFiche::Existante, Vec::new(), Vec::new(), &FicheProposee::vide(NomDeFiche::Spectacle)));
            continue;
        }
        let source = if o.aem { "AEM" } else { "DSN" };
        let sp = SpectacleDesPieces {
            titre: import::proposee::A_COMPLETER,
            numero_objet: o.numero.clone(),
            actif: import::derniere_piece::recente(o.dernier, aujourdhui)?,
            note: format!("{} de {} a {} ({} contrat(s))", source, o.premier, o.dernier, o.contrats),
            code_analytique: None,
            titre_propose: None,
            titre_lu_dans: None,
        };
        let (donnees, fautes) = proposee::de(&sp)?;
        let donnees = FicheProposee::Spectacle(donnees);
        let anomalies = crate::importation::fiches::verifier_comme_a_l_ecriture(&donnees, &fautes)?;
        spectacles.push(FicheImportee::new(
            FicheVisee::ACreer(NomDeFiche::Spectacle),
            &format!("numéro d'objet {}, sans titre (déclarations de {} à {})", o.numero, o.premier, o.dernier),
            EtatFiche::ACreer,
            Vec::new(),
            anomalies,
            &donnees,
        ));
        a_creer_liste.push(ACreer { rang: Some(spectacles.len() - 1), donnees, fautes });
    }

    // 4. L'historique : les contrats attestes, rattaches par NIR aux fiches -- existantes ou a creer. Lesquels sont
    // nouveaux, c'est le registre de l'import qui le dit (`import::attestes`).
    // Ceux d'un individu mis de cote (une question d'identite) attendent la reponse : ils ne sont pas « sans fiche ».
    let sans_fiche = contrats.iter().filter(|c| !par_nir.contains_key(&c.nir) && !cles_a_venir.contains(&Some(c.nir.clone())) && !en_question.contains(&c.nir)).count();
    let contrats_du = contrats.iter().map(|c| c.periode.debut()).min();
    let contrats_au = contrats.iter().map(|c| c.periode.fin()).max();
    if sans_fiche > 0 {
        avertissements.push(format!(
            "{} contrat(s) attesté(s) portent un NIR qu'aucune DSN ne déclare : ils ne seront pas rattachés à une fiche, donc pas comptés dans les droits. Créer la fiche à la main, puis réimporter.",
            sans_fiche
        ));
    }

    // 5. Les paies declarees par les DSN : ce que chaque versement a porte.
    let deja_paies: DejaReprises = paies_historique(ctx)?.into_iter().map(|p| p.a_l_apercu().cle()).collect();
    // La cle de la fiche du NIR ; `None` : sa fiche est a creer.
    let cle_de = |nir: &Option<Nir>| nir.as_ref().and_then(|n| par_nir.get(n)).cloned();
    let a_une_fiche = |nir: &Option<Nir>| nir.as_ref().is_some_and(|n| par_nir.contains_key(n)) || cles_a_venir.contains(nir);
    // DEUX SOURCES POUR UNE LIGNE -- les montants viennent de la DSN, le numero d'objet peut
    // venir de l'AEM (rapprochee sur salarie, debut, fin).
    let objets_aem: HashMap<(Nir, socle::date::Periode), NumeroObjetSpectacle> =
        contrats.iter().filter_map(|c| Some(((c.nir.clone(), c.periode), c.numero_objet.clone()?))).collect();
    let mut paies: Vec<engagement::importe::PaieLue> = Vec::new();
    let mut sans_nets: Vec<SansNets> = Vec::new();
    // Les versements d'un individu mis de cote, par DSN : ils attendent la reponse (le sort de leur DSN le dit).
    let mut paies_en_question: HashMap<String, usize> = HashMap::new();
    for ((_, qui, _), v) in &lecture.paies {
        if let (Some(n), Some(f)) = (qui.nir(), &v.fichier) {
            if en_question.contains(n) {
                *paies_en_question.entry(f.texte().to_string()).or_default() += 1;
            }
        }
    }
    for ((mois, qui, contrat), v) in &lecture.paies {
        let nir = &qui.nir().cloned();
        if !a_une_fiche(nir) {
            continue;
        }
        let mois = *mois;
        let c = v.contrat.as_ref();
        // Les dates du contrat que le versement paie ; aucune quand il ne paie aucun contrat declare.
        let periode = c.map(|c| c.periode);
        let objet = c.and_then(|c| c.objet.clone()).or_else(|| objets_aem.get(&(nir.clone()?, periode?.fermee()?)).cloned());
        if v.paie.nets.is_none() {
            // Chaque paie lue est celle d'un individu de sa DSN, que `lecture.salaries` porte.
            let qui = match (lecture.salaries.iter().find(|s| s.qui == *qui), nir) {
                (Some(s), _) => libelle_de(&s.individu),
                (None, Some(n)) => n.to_string(),
                (None, None) => format!("Le salarié du contrat {}", contrat),
            };
            sans_nets.push(SansNets { mois, nir: nir.clone(), contrat: contrat.clone(), qui, avec: v.paie.avec.clone() });
        }
        // 50.004 est le net verse, pas le net a payer : la DSN ne declare pas celui-ci, un bulletin le donnera.
        let paie = paie_declaree(v, periode, objet)?;
        paies.push(engagement::importe::PaieLue { mois, salarie: cle_de(nir), paie });
    }
    let reponse = Importation {
        dsn: lecture.fichiers,
        aem: n_aem,
        premier_mois: lecture.premier_mois,
        dernier_mois: lecture.dernier_mois,
        entreprise,
        salaries,
        spectacles,
        contrats: contrats.len(),
        contrats_du,
        contrats_au,
        contrats_sans_fiche: sans_fiche,
        avertissements,
        rien_a_faire: false,
        phrase: Phrase::fixe(""),
        contrats_nouveaux: 0,
        ecrit: false,
        fichiers: Vec::new(),
        tri: import::reponse::TriVu::aucun(),
        bulletins: import::reponse::BlocBulletins::aucun(),
        certificats: None,
        aem_pdf: None,
        parametrage: Vec::new(),
        declarations_dit: String::new(),
        contrats_gagnes: 0,
        reprendre: String::new(),
        encart: None,
        couleur: None,
        identites,
        dsn_fait_foi: Vec::new(),
    };
    let mut ap = Apercu {
        reponse,
        a_creer: a_creer_liste,
        a_completer,
        contrats,
        paies,
        contrats_attestes: Vec::new(),
        contrats_changes: Vec::new(),
        licences: lecture.licences.clone(),
        sans_nets,
        convention: lecture.entreprise.idcc.clone(),
        paies_en_question,
        matricules_declares,
        matricules_lus_dans,
        derniere_piece,
    };
    ap.reponse.rien_a_faire = ap.rien_a_faire(&deja_paies);
    Ok(ap)
}

/// `etat_importation` : ce qui a deja ete repris, d'apres les engagements importes, pour que la page le dise :
/// - `importe_le`, `contrats`, `salaries`, `objets`, `du`, `au` : les contrats attestes ;
/// - `dossier` : la boite aux lettres `import/` de la compagnie, que la page preremplit ;
/// - `reprises` : chaque source reprise -- `DSN` (les versements declares par une DSN ; `declarations` : une DSN par
///   mois declare), `AEM` (les contrats attestes par une AEM), `bulletins` (les paies qu'un bulletin a ecrites ou
///   completees, les contrats qu'il atteste, les PDF copies dans `historique/bulletins/`) --, avec combien, de quand a
///   quand, et le jour de la reprise ;
/// - `editeur` : ce qui attend l'editeur -- les incidents et les signalements partis (ou a partir) de ce poste qui
///   parlent de l'import, sans valeur personnelle (ils ont ete caviardes avant d'etre ecrits) ; `attend_editeur` en
///   compte ceux qui n'ont pas de reponse. Un journal des incidents ou une boite des messages qui ne se lit pas se
///   refuse.
/// `lues` : les entreprises des pieces, quand le geste vient de les lire (`importation-apercu`) ; sinon, l'ecran les lit
/// lui-meme, et seulement pour une compagnie qui n'a rien repris.
fn etat_importation(ctx: &Contexte, lues: Option<&BTreeMap<droit::fiche::Siren, declarations::identite::EmployeurLu>>) -> R<EtatImportation> {
    let racine = &ctx.racine;
    let contrats = engagement::importe::contrats_lus(&ctx.lu)?;
    let paies = engagement::importe::paies_lues(&ctx.lu)?;
    let importe_le = contrats.iter().filter_map(|c| c.contrat.importe_le).chain(paies.iter().filter_map(|p| p.paie.importe_le)).max();
    let debut = contrats.iter().filter_map(|c| c.periode).map(|p| p.debut()).min();
    let fin = contrats.iter().filter_map(|c| c.periode).filter_map(|p| p.fin()).max();
    let salaries: HashSet<&droit::contexte::IdSalarie> = contrats.iter().map(|c| &c.salarie).collect();
    let editeur = attend_l_editeur(racine)?;
    let reprises = reprises_faites(racine, &contrats, &paies)?;
    // LE GESTE QUI IMPORTE demande la compagnie quand les pieces portent plusieurs entreprises (`entreprises_a_dire`).
    // La question ne se pose qu'avant la premiere reprise : une entreprise choisie, l'import ecrit la fiche Employeur
    // avec son Siren, qui fait ensuite la reference ; les pieces ne se relisent donc que pour une compagnie qui n'a rien
    // repris. Regarder n'est jamais refuse : des pieces qui ne se lisent pas, le geste le dit dans sa boite, et
    // `importer`, qui les relit, le refusera de meme ; une panne remonte.
    let rien_de_repris = contrats.is_empty() && paies.is_empty() && reprises.is_empty();
    // DANS UNE FICTIVE, l'import est ferme (`compagnie::demo::import_ferme`) : ni geste, ni dossier ; l'ecran le dit,
    // et montre ce qui est deja repris.
    let ferme = compagnie::demo::import_ferme(racine)?;
    let importer = match (ferme, rien_de_repris, lues) {
        (Some(_), _, _) => None,
        (None, false, _) => Some(geste_importer(IMPORTER, &BTreeMap::new())),
        (None, true, Some(a_dire)) => Some(geste_importer(IMPORTER, a_dire)),
        (None, true, None) => match entreprises_a_dire(ctx) {
            Ok(a_dire) => Some(geste_importer(IMPORTER, &a_dire)),
            Err(e) if e.dit_un_manque() => Some(geste_importer(IMPORTER, &BTreeMap::new()).disant(vec![e.phrase.clone()])),
            Err(e) => return Err(e),
        },
    };
    // L'historique repris en une ligne (`repris_dit`), et son titre : le jour de la derniere reprise.
    let nombre = |source: Source| -> usize { reprises.iter().filter(|r| r.source == source).map(|r| r.nombre).sum() };
    let declarations: usize = reprises.iter().filter(|r| r.source == Source::Dsn).filter_map(|r| r.declarations).sum();
    let quoi: Vec<String> = [
        n_mots(nombre(Source::Bulletin), "bulletin"),
        n_mots(declarations + nombre(Source::Aem), "déclaration"),
        n_mots(nombre(Source::Certificat), "certificat"),
        n_mots(contrats.len(), "contrat"),
    ]
    .into_iter()
    .filter(|x| !x.is_empty())
    .collect();
    let mut bornes: Vec<socle::mois::Mois> = debut
        .iter()
        .chain(fin.iter())
        .map(Jour::mois_civil)
        .chain(reprises.iter().flat_map(|r| r.du.iter().chain(r.au.iter())).map(|x| x.mois()))
        .collect();
    bornes.sort();
    let en_clair = |m: &socle::mois::Mois| m.libelle(socle::mois::Graphie::Accentuee);
    let periode = match bornes.as_slice() {
        // Aucune borne : la phrase ne dit pas de periode.
        [] => String::new(),
        [seul] => format!(", en {}", en_clair(seul)),
        [du, .., au] if du == au => format!(", en {}", en_clair(du)),
        [du, .., au] => format!(", {} à {}", socle::texte::de(&en_clair(du)), en_clair(au)),
    };
    let repris_dit = (!quoi.is_empty()).then(|| format!("{}{}", quoi.join(", "), periode));
    let le = importe_le.iter().chain(reprises.iter().filter_map(|r| r.le.as_ref())).max();
    let repris_titre = match le {
        Some(l) => format!("Historique repris le {}", l.jj_mm_aaaa()),
        None => "Historique repris".to_string(),
    };
    let phrase = match (&importe_le, &debut, &fin) {
        (Some(le), Some(du), Some(au)) => {
            socle::phrase!("Repris le {} : {} contrats, {} salariés, du {} au {}.", le.jj_mm_aaaa(), contrats.len(), salaries.len(), du.jj_mm_aaaa(), au.jj_mm_aaaa())
        }
        (Some(le), _, _) => socle::phrase!("Repris le {} : {} contrats, {} salariés.", le.jj_mm_aaaa(), contrats.len(), salaries.len()),
        (None, _, _) => match ferme {
            // L'encart dit pourquoi.
            Some(_) => Phrase::fixe("Rien n'est repris d'un ancien logiciel."),
            None => Phrase::fixe("Rien n'est repris d'un ancien logiciel : mettez ses bulletins de paie et une DSN déposée dans le dossier d'import, puis importez."),
        },
    };
    // UN HISTORIQUE EST REPRIS des qu'une reprise ou un contrat l'est : la phrase qui dit quoi faire n'a plus a se dire.
    let repris = !reprises.is_empty() || !contrats.is_empty();
    let guide = import::guide::guide();
    // CE QUI RESTE A DIRE d'un import (la nature, le brut, les personnes a reconnaitre) : une fictive, ou l'import est
    // ferme, ne le demande pas.
    let (a_dire, (titre_identites, non_relues, questions)): (Vec<ChoseADire>, _) = match ferme {
        Some(_) => (Vec::new(), (crate::importation::identite::LA_MEME_PERSONNE, None, Vec::new())),
        None => (
            crate::importation::nature::a_dire(ctx)?.into_iter().map(ChoseADire::Nature).chain(crate::importation::brut::a_dire(ctx)?.into_iter().map(ChoseADire::Brut)).collect(),
            crate::importation::identite::en_attente(ctx)?.en_parties(),
        ),
    };
    let mut encarts = Vec::new();
    if let Some(p) = ferme {
        encarts.push(crate::Encart::de(EtatDEcran::Information, "Version démo", p));
    }
    if let Some(p) = non_relues {
        encarts.push(crate::Encart::de(EtatDEcran::AFaire, "", p.to_string()));
    }
    if !a_dire.is_empty() {
        encarts.push(crate::Encart::de(EtatDEcran::AFaire, NATURES, crate::ouverture::aide("import_natures")?));
    }
    // LE DOSSIER D'IMPORT : tant que rien n'est repris, l'essentiel de ce qu'on y met ; ensuite, ce qu'on fait d'un
    // document oublie. Les fichiers s'y mettent en les glissant sur l'ecran, ou par « Parcourir » ; le dossier s'ouvre.
    // Puis l'historique repris.
    let mut rangs = Vec::new();
    if ferme.is_none() {
        let dossier = DossierDuRang { dit: racine.join(import::BOITE_AUX_LETTRES).display().to_string(), ou: OuEstLeDossier::Poste { chemin: racine.join(import::BOITE_AUX_LETTRES) }, ouvrir: guide.ouvrir };
        let dit_du_dossier = match repris {
            false => guide.essentiel.to_vec(),
            true => vec![guide.rejouer],
        };
        let dit_du_dossier = dit_du_dossier.into_iter().chain([GLISSER]).map(String::from).collect();
        let mut r = rang(None, "Dossier d'import".to_string(), dit_du_dossier, Pastille::de(EtatDEcran::Information, "sur ce poste"), vec![geste_deposer()]);
        r.dossiers = vec![dossier];
        rangs.push(r);
    }
    if let Some(dit) = repris_dit {
        rangs.push(rang(None, repris_titre, vec![dit], Pastille::de(EtatDEcran::Fait, "fait"), Vec::new()));
    }
    // CE QUI RESTE A DIRE : les personnes a reconnaitre, la nature des contrats et le brut des paies, chacun son geste.
    let a_dire_pastille = || Pastille::de(EtatDEcran::AFaire, "à dire");
    for (qui, question, gestes) in questions {
        let gestes = gestes.into_iter().map(|g| g.parmi(ChargeDUnGesteDeLImport::Identite, ValeursDUnGesteDeLImport::Depart, ChoixDUnGesteDeLImport::Cases)).collect();
        rangs.push(rang(Some(titre_identites), qui, vec![question.to_string()], a_dire_pastille(), gestes));
    }
    for x in a_dire {
        let (nom, dit, geste) = match x {
            ChoseADire::Nature(a) => {
                let dit = std::iter::once(a.dit).chain(a.en_cours_dit).chain(a.dsn_non_relue.map(|p| p.to_string())).collect();
                (a.nom, dit, a.enregistrer.parmi(ChargeDUnGesteDeLImport::Nature, ValeursDUnGesteDeLImport::Nature, ChoixDUnGesteDeLImport::Nature))
            }
            ChoseADire::Brut(b) => (b.nom, vec![b.dit], b.enregistrer.parmi(ChargeDUnGesteDeLImport::Brut, ValeursDUnGesteDeLImport::Brut, ChoixDUnGesteDeLImport::Cases)),
        };
        rangs.push(rang(Some(NATURES), nom, dit, a_dire_pastille(), vec![geste]));
    }
    // POUR DÉMARRER, UNE FOIS L'HISTORIQUE REPRIS : ce qui reste a remplir pour faire des paies. Les cases d'une fiche se
    // remplissent ici, dans la boite de « Remplir » ; une autre ligne dit ou elle se remplit.
    if repris {
        let (ici, dits) = crate::rappels::a_remplir(ctx)?;
        if !dits.is_empty() {
            let remplir = (!ici.is_empty()).then(|| crate::imprevus::GesteDeRoute::corrigeant(REMPLIR, ici).parmi(ChargeDUnGesteDeLImport::Sans, ValeursDUnGesteDeLImport::Depart, ChoixDUnGesteDeLImport::Cases));
            rangs.push(rang(None, POUR_DEMARRER.to_string(), dits, Pastille::de(EtatDEcran::AFaire, "à remplir"), remplir.into_iter().collect()));
        }
    }
    for m in editeur {
        rangs.push(rang(Some("Ce qui attend l'éditeur"), m.titre_dit, vec![m.resume], m.pastille, Vec::new()));
    }
    let gestes = match importer {
        Some(importer) => vec![importer.principal(), geste_de_l_import(Route::ImportationApercu, APERCU)].into_iter().map(GesteDeLImport::dans_l_ecran).collect(),
        None => Vec::new(),
    };
    let ecran = EcranRendu {
        encarts,
        gestes,
        rangs,
        // Le guide dit quoi mettre dans le dossier d'import : une fictive, ou l'import est ferme, ne le montre pas.
        replis: if ferme.is_none() { vec![depliant_du_guide(&guide)] } else { Vec::new() },
        ..EcranRendu::vide()
    };
    Ok(EtatImportation { phrase, ecran })
}

/// L'ecran de l'import qui ne se relit pas apres un import ecrit : ce qui l'en empeche, seul.
fn ecran_qui_ne_se_relit_pas(e: socle::echec::Echec) -> EcranDeLImport {
    EcranRendu {
        encarts: vec![crate::Encart::de(EtatDEcran::AFaire, "", e.phrase)],
        ..EcranRendu::vide()
    }
}

/// Le titre des choses que l'historique repris ne dit pas.
const NATURES: &str = "Nature de ces contrats";

/// Un rang de l'ecran de l'import, dans le groupe `bloc` : rien ne s'y regarde, aucun dossier.
fn rang(bloc: Option<&str>, titre: String, dit: Vec<String>, pastille: Pastille, gestes: Vec<GesteDeLEcranDeLImport>) -> RangDeLEcran<ChargeDUnGesteDeLImport, ValeursDUnGesteDeLImport, ChoixDUnGesteDeLImport> {
    RangDeLEcran { pastille_ouvre: None, papiers: Vec::new(), bloc: bloc.map(String::from), titre, dit, pastille: Some(pastille), etat: None, montre: None, dossiers: Vec::new(), gestes, deplie: None, ouvre: None, actions: Vec::new(), coche: None, redire: None, remplir: None }
}

/// LE GUIDE DE L'IMPORT, replie (`import::guide`) : les pieces essentielles, chacune ce qu'elle est, ou la trouver et ce
/// qui s'en lit ; ce qu'on peut mettre si des documents manquent ; puis ce que l'import accepte et garde.
fn depliant_du_guide(g: &import::guide::Guide) -> Depliant {
    let piece = |p: &import::guide::Piece| LigneDuDepliant { titre: Some(p.quoi.to_string()), dit: vec![p.ou.to_string(), format!("{} : {}.", g.ce_qui_s_en_lit, p.lu.join(" ; "))] };
    let phrase = |t: &str| LigneDuDepliant { titre: None, dit: vec![t.to_string()] };
    let lignes = g.essentielles.iter().map(piece)
        .chain(std::iter::once(phrase(g.si_manquent)))
        .chain(g.autres.iter().map(piece))
        .chain([g.accepte, g.reste, g.rien_n_est_perdu].into_iter().map(phrase))
        .collect();
    Depliant::de(g.replie.to_string(), lignes)
}

/// LES SORTES DE GESTES DE L'ECRAN DE L'IMPORT, ses rangs en ayant de plusieurs routes : la charge, ce que les cases
/// montrent d'abord et ce qu'elles offrent, de l'import, de la nature d'un contrat, du brut d'une paie, d'une question
/// d'identite.
#[derive(Debug, Serialize)]
#[serde(untagged)]
enum ChargeDUnGesteDeLImport {
    Sans(crate::SansCharge),
    Nature(crate::importation::nature::NatureDuSalarie),
    Brut(crate::importation::brut::PaieDesignee),
    Identite(crate::importation::identite::ChargeIdentite),
}

#[derive(Debug, Serialize)]
#[serde(untagged)]
enum ValeursDUnGesteDeLImport {
    Sans(crate::SansCharge),
    Nature(crate::importation::nature::ValeursDeLaNature),
    Brut(crate::importation::brut::ValeursDuBrut),
    Depart(crate::imprevus::ValeursDeDepart),
}

#[derive(Debug, Serialize)]
#[serde(untagged)]
enum ChoixDUnGesteDeLImport {
    Import(ChoixDeLImport),
    Nature(crate::importation::nature::ChoixDeLaNature),
    Cases(crate::imprevus::ChoixDesCases),
}

/// Un geste de l'ecran de l'import.
type GesteDeLEcranDeLImport = crate::imprevus::GesteDeRoute<ChargeDUnGesteDeLImport, ValeursDUnGesteDeLImport, ChoixDUnGesteDeLImport>;

/// L'ECRAN DE L'IMPORT (`importation-etat`, et, sous lui, le compte rendu d'`importer` et de l'apercu).
type EcranDeLImport = EcranRendu<ChargeDUnGesteDeLImport, droit::fiche::CaseDeFiche, ValeursDUnGesteDeLImport, ChoixDUnGesteDeLImport>;

impl GesteDeLImport {
    /// Le geste parmi ceux de l'ecran.
    fn dans_l_ecran(self) -> GesteDeLEcranDeLImport {
        self.parmi(ChargeDUnGesteDeLImport::Sans, ValeursDUnGesteDeLImport::Sans, ChoixDUnGesteDeLImport::Import)
    }
}

/// UNE CHOSE QUE L'HISTORIQUE REPRIS NE DIT PAS, une ligne du bloc « Nature de ces contrats » (`a_dire`
/// d'`importation-etat`) : la nature des contrats repris d'un salarie (`importation-nature`), ou le brut d'une paie
/// reprise (`importation-brut`). Chaque ligne a la meme forme : son nom, sa phrase (`dit`), son geste (`enregistrer`).
#[derive(Debug, Serialize)]
#[serde(untagged)]
enum ChoseADire {
    Nature(crate::importation::nature::ADire),
    Brut(crate::importation::brut::BrutADire),
}

/// L'IMPORT OUVERT, avant que rien ne s'ecrive dans le dossier d'import ou dans la compagnie de `ctx` : une fictive ne
/// reprend pas de pieces, hors de la fabrique des fictives (`compagnie::demo::import_ferme`) ; elle le dit.
fn import_ouvert(ctx: &Contexte) -> R<()> {
    match compagnie::demo::import_ferme(&ctx.racine)? {
        Some(phrase) => Err(socle::echec::refus(phrase)),
        None => Ok(()),
    }
}

/// UN GESTE DE L'IMPORT (`imprevus::GesteDeRoute`) : il part sans case, sauf `importer` quand la compagnie doit dire
/// laquelle des entreprises des pieces elle est (`ChoixDeLImport`).
type GesteDeLImport = crate::imprevus::GesteDeRoute<crate::SansCharge, crate::SansCharge, ChoixDeLImport>;

/// Les choix de la case d'un geste de l'import : les entreprises des pieces, quand la compagnie doit dire laquelle elle
/// est (`compagnie`) ; aucun sinon.
#[derive(Debug, Clone, Serialize)]
struct ChoixDeLImport {
    #[serde(skip_serializing_if = "Option::is_none")]
    compagnie: Option<Vec<crate::ouverture::Choix>>,
}

// Les libelles des gestes de l'import, en constantes : un texte fautif ne compile pas (`Affiche::new`).
const IMPORTER: crate::catalogue::Affiche = crate::catalogue::Affiche::new("Importer");
const APERCU: crate::catalogue::Affiche = crate::catalogue::Affiche::new("Aperçu, sans rien écrire");

/// Le geste de l'import vers `route`, sous `libelle` : sans charge ni case.
fn geste_de_l_import(route: Route, libelle: crate::catalogue::Affiche) -> GesteDeLImport {
    crate::imprevus::GesteDeRoute::avec_cases(route, crate::SansCharge {}, libelle, Vec::new(), crate::SansCharge {}, ChoixDeLImport { compagnie: None })
}

/// LE GESTE QUI IMPORTE (`importer`, sous `libelle`) : quand les pieces portent plusieurs entreprises et que rien ne dit
/// laquelle est la compagnie (`a_dire`, non vide), sa boite le lui demande : la case `compagnie`, a choisir parmi elles
/// (chacune par son Siren, nommee par ce qu'une piece en imprime) ; sinon il part sans case.
fn geste_importer(libelle: crate::catalogue::Affiche, a_dire: &BTreeMap<droit::fiche::Siren, declarations::identite::EmployeurLu>) -> GesteDeLImport {
    if a_dire.is_empty() {
        return geste_de_l_import(Route::Importer, libelle);
    }
    let combien = match a_dire.len() {
        2 => "deux".to_string(),
        3 => "trois".to_string(),
        n => n.to_string(),
    };
    let choix = a_dire.iter().map(|(siren, e)| crate::ouverture::Choix::de(siren, nom_de_l_entreprise(siren, e))).collect();
    crate::imprevus::GesteDeRoute::avec_cases(
        Route::Importer,
        crate::SansCharge {},
        libelle,
        vec![crate::declaration::cle!(ChargeImporter, compagnie)],
        crate::SansCharge {},
        ChoixDeLImport { compagnie: Some(choix) },
    )
    .disant(vec![format!("Les pièces viennent de {} entreprises. Laquelle est la compagnie ?", combien)])
}

// LIRE LES PIECES SCANNEES (Léandre, 12/12/2026 : « si on détecte des images, on dit vous avez mis des PDF scannés dans
// le fichier import […] Est-ce que vous désirez les lire ? Et si les gens disent oui, ça télécharge des petits
// ingénieurs et ça les lit et ça les importe du mieux possible »).
const LIRE_LES_SCANS: crate::catalogue::Affiche = crate::catalogue::Affiche::new("Lire les pièces scannées");
const LIRE: crate::catalogue::Affiche = crate::catalogue::Affiche::new("Lire");

/// L'ADRESSE OU LA FENETRE SERT LE LECTEUR DES PIECES EN IMAGE (la reconnaissance du site, `atelier/site/droits/
/// reconnaissance.js`, et ses fichiers sous `ocr/` a cote) : pris au depot a la version installee la premiere fois
/// qu'on s'en sert, puis gardes sur le poste (`moteur::interface::lecture`). Le logiciel ne l'embarque pas.
pub const LECTEUR: &str = "/lecture/reconnaissance.js";

/// Ce qui se dit quand le lecteur ne se telecharge pas (`lecteur::fichier`, et la page qui le charge).
pub const LECTEUR_INJOIGNABLE: &str = "Le lecteur des pièces scannées ne se télécharge pas : vérifiez la connexion à Internet, puis relancez la lecture.";

/// Ce que dit la lecture d'une piece qui ne se lit pas sur cet ordinateur.
const PIECE_PAS_LUE: &str = "La pièce {} ne s'est pas lue sur cet ordinateur : le lecteur n'a pas pu prendre ses fichiers (vérifiez la connexion à Internet), ou la pièce est abîmée. Rien n'est importé.";

/// L'adresse sous laquelle la fenetre sert chaque fichier du lecteur (`lecteur::FICHIERS`), par son nom.
pub const DOSSIER_DU_LECTEUR: &str = "/lecture/";

/// L'ADRESSE OU LA FENETRE SERT LES OCTETS D'UNE PIECE DU DOSSIER D'IMPORT DE LA COMPAGNIE OUVERTE, son chemin dans le
/// dossier en parametre `f` : la page les lit pour en reconnaitre les mots.
pub const PIECE_DE_L_IMPORT: &str = "/import/piece";

/// LES PIECES SCANNEES QUE LA PAGE LIT AVANT DE FAIRE PARTIR LE GESTE (« Lire les pièces scannées ») : la page charge le lecteur
/// (`lecteur`), lit chaque piece a l'adresse ou la fenetre la sert (`pieces`) en disant ou elle en est (`en_cours`, ses
/// deux trous : les pieces lues, et toutes), puis fait partir le geste, les mots reconnus dans sa charge
/// (`lu_sur_image`, chacun sous le nom de sa piece). La lecture est le confort de la main : c'est l'import qui lit les
/// mots, et decide de ce qui se reprend.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct LectureDesImages {
    lecteur: &'static str,
    /// Ce que la page dit quand le lecteur ne se charge pas.
    injoignable: &'static str,
    /// Ce que la page dit quand une piece ne se lit pas (`{}` : son chemin) : le lecteur prend ses fichiers en lisant la
    /// premiere, et une piece peut etre abimee ; la page ne sait pas laquelle des deux.
    pas_lue: &'static str,
    en_cours: &'static str,
    pieces: Vec<PieceALire>,
}

/// Une piece a lire : son chemin dans le dossier d'import (ce que la charge redit), et l'adresse de ses octets.
#[derive(Debug, Clone, Serialize)]
struct PieceALire {
    fichier: String,
    adresse: String,
}

/// LE GESTE QUI LIT LES PIECES SCANNEES DU DOSSIER D'IMPORT (un PDF scanne, une photo : `importation::lecture`), puis
/// importe (`importer`, les mots dans sa charge) : quand le
/// compte rendu `fichiers` en porte que l'import n'a pas lus (« sans texte »), hors d'une archive (la fenetre ne sert que
/// les fichiers du dossier) et hors d'un doublon. Aucun sinon. Sa boite pose la question.
fn geste_lire_les_scans(fichiers: &[import::reponse::FichierVu]) -> Option<GesteDeLImport> {
    let pieces: Vec<PieceALire> = fichiers
        .iter()
        .filter(|f| f.sort == import::reponse::Sort::SansTexte && f.archive.is_none() && f.doublon_de.is_none())
        .map(|f| PieceALire { fichier: f.chemin.texte().to_string(), adresse: format!("{}?f={}", PIECE_DE_L_IMPORT, socle::html::pourcent(f.chemin.texte(), "/")) })
        .collect();
    let question = match pieces.len() {
        0 => return None,
        1 => "Vous avez mis une pièce scannée dans le dossier d'import. Voulez-vous la lire ?".to_string(),
        n => format!("Vous avez mis {} pièces scannées dans le dossier d'import. Voulez-vous les lire ?", n),
    };
    let lecture = LectureDesImages { lecteur: LECTEUR, injoignable: LECTEUR_INJOIGNABLE, pas_lue: PIECE_PAS_LUE, en_cours: "Lecture des pièces scannées : {} sur {}", pieces };
    Some(
        geste_de_l_import(Route::Importer, LIRE_LES_SCANS)
            .disant(vec![question, "La lecture se fait sur cet ordinateur : les pièces n'en sortent pas. La première fois, le lecteur se télécharge (4 Mo).".to_string()])
            .parti_par(LIRE)
            .lisant(lecture),
    )
}

/// Une entreprise des pieces, telle que la liste la nomme : sa raison sociale si une piece l'imprime, et son Siret (son
/// Siren, quand aucune piece n'imprime son Siret).
fn nom_de_l_entreprise(siren: &droit::fiche::Siren, e: &declarations::identite::EmployeurLu) -> String {
    let numero = match &e.siret {
        Some(s) => format!("Siret {}", s),
        None => format!("Siren {}", siren),
    };
    match e.raison_sociale.as_deref().map(str::trim).filter(|r| !r.is_empty()) {
        Some(r) => format!("{} ({})", r, numero),
        None => numero,
    }
}

/// LES ENTREPRISES QUE LA COMPAGNIE DOIT DEPARTAGER : celles des pieces du dossier quand rien ne dit laquelle elle est
/// (`importation::bulletins::entreprises_du_dossier`) ; aucune quand la fiche Employeur dit son Siren, qui fait la
/// reference de l'import (`import::dsn_aem::siren_de_reference`).
fn entreprises_a_dire(ctx: &Contexte) -> R<BTreeMap<droit::fiche::Siren, declarations::identite::EmployeurLu>> {
    if ctx.entreprise.siren.is_some() {
        return Ok(BTreeMap::new());
    }
    let (reference, entreprises) = crate::importation::bulletins::entreprises_du_dossier(ctx)?;
    Ok(match reference {
        Some(_) => BTreeMap::new(),
        None => entreprises,
    })
}

crate::declaration::charge! {
    /// La charge d'`importer` : rien, sauf quand les pieces portent plusieurs entreprises et que rien ne dit laquelle
    /// est la compagnie : son Siren, parmi ceux que le geste propose.
    #[derive(Debug, Clone, Serialize)]
    pub(crate) struct ChargeImporter {
        #[serde(skip_serializing_if = "Option::is_none")]
        compagnie: Option<EntrepriseChoisie> = crate::declaration::dit("La compagnie", "l'entreprise des pièces qu'est la compagnie, parmi celles que le geste propose, quand elles en portent plusieurs"),
        #[serde(skip_serializing)]
        lu_sur_image: Option<Vec<import::lu_sur_image::PieceLueSurImage>> = crate::declaration::dit("Pièces scannées lues", "les mots reconnus (OCR) sur les pièces scannées du dossier d'import que le geste « Lire les pièces scannées » nomme (`lire`) : le fichier, tel que le geste le nomme, et page par page la taille de l'image en pixels et chaque mot avec sa boîte [x0, y0, x1, y1] en pixels (origine en haut à gauche) ; ils se rangent dans la compagnie sous l'empreinte de la pièce, puis l'import se fait ; absente : rien de neuf n'est lu"),
    }
}

/// LES MOTS LUS QUE LA CHARGE D'`importer` PORTE, RANGES (`import::lu_sur_image::ranger`) avant l'import : chaque
/// fichier se retrouve dans la boite d'import par le nom que le geste lui donne (`lire`), et ses mots se rangent sous son
/// empreinte. Rend ce qu'il faut remettre si l'import refuse : chaque feuille ecrite, et ce qu'elle portait avant (rien :
/// elle n'existait pas). Un fichier que la boite n'a pas, ou hors d'elle, refuse avant toute ecriture.
fn ranger_les_mots_lus(ctx: &Contexte, lus: &[import::lu_sur_image::PieceLueSurImage]) -> R<Vec<(PathBuf, Option<Vec<u8>>)>> {
    let boite = boite_d_import(ctx)?;
    let mut a_ranger = Vec::new();
    for p in lus {
        let disque = piece_dans_la_boite(&boite, &p.fichier)?;
        let octets = disque::fichiers::octets(&disque).map_err(|e| socle::echec::du_disque(&disque, &e).reclasser(Classe::Disque))?;
        a_ranger.push((socle::fichiers::Empreinte::des_octets(&octets).courte(), &p.pages));
    }
    let mut ecrites = Vec::new();
    for (empreinte, pages) in a_ranger {
        let avant = import::lu_sur_image::feuille(&ctx.racine, &empreinte)?;
        let ancienne = match disque::fichiers::existe_lu(&avant)? {
            true => Some(disque::fichiers::octets(&avant).map_err(|e| socle::echec::du_disque(&avant, &e).reclasser(Classe::Disque))?),
            false => None,
        };
        match import::lu_sur_image::ranger(&ctx.racine, &empreinte, pages) {
            Ok(f) => ecrites.push((f, ancienne)),
            Err(e) => return Err(remettre(e, ecrites)),
        }
    }
    Ok(ecrites)
}

/// Remet chaque feuille ecrite `ecrites` comme elle etait, apres le refus `e`, qu'il rend ; une feuille qui ne se remet
/// pas s'ajoute a sa phrase.
fn remettre(e: socle::echec::Echec, ecrites: Vec<(PathBuf, Option<Vec<u8>>)>) -> socle::echec::Echec {
    let mut pannes = Vec::new();
    for (f, avant) in ecrites {
        let remise = match avant {
            Some(o) => disque::ecriture::ecrire_octets_sur_le_disque(&f, &o),
            None => disque::fichiers::effacer(&f),
        };
        if let Err(p) = remise {
            pannes.push(p.phrase);
        }
    }
    match pannes.is_empty() {
        true => e,
        false => e.reformuler(|p| format!("{} (et les mots lus ne se remettent pas : {})", p, pannes.join(" ; "))),
    }
}

/// L'ENTREPRISE DES PIECES CHOISIE : celle, parmi les entreprises que portent les pieces du dossier d'import, que la
/// compagnie dit etre quand rien d'autre ne le dit (le geste « Importer », `ChoixDeLImport`) ; elle se dit par son Siren
/// et fait la reference de l'import (`importation::bulletins::lire_pour_l_import`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(transparent)]
pub(crate) struct EntrepriseChoisie(droit::fiche::Siren);

impl EntrepriseChoisie {
    pub(crate) fn siren(&self) -> &droit::fiche::Siren {
        &self.0
    }
}

/// Dans une charge, l'entreprise des pieces se choisit parmi celles que la route rend a cote (`ChoixDeLImport`).
impl crate::declaration::ValeurDeLaCharge<crate::declaration::ParSaForme> for EntrepriseChoisie {
    const FORME: crate::catalogue::Forme = crate::catalogue::Forme::ChoixRendu;
}

/// LA COMPAGNIE DITE, devant les pieces lues (`importation::ecrite::importer`, avant d'ecrire) : la reference des pieces
/// (`reference`, celle de la fiche Employeur ou des pieces) et les entreprises a departager quand rien ne tranche
/// (`a_dire`). Sans choix, des entreprises a departager se nomment, et rien ne s'ecrit. Un choix n'est admis que parmi
/// ce que le geste propose ; redire la reference ne change rien ; une reference deja tranchee ne se renverse pas.
pub(crate) fn la_compagnie_dite(
    ctx: &Contexte,
    reference: Option<&droit::fiche::Siren>,
    a_dire: &BTreeMap<droit::fiche::Siren, declarations::identite::EmployeurLu>,
    choisie: Option<&EntrepriseChoisie>,
) -> R<()> {
    let lues = || a_dire.iter().map(|(s, e)| nom_de_l_entreprise(s, e)).collect::<Vec<String>>().join(", ");
    let phrase = match (choisie, reference) {
        (None, _) if a_dire.is_empty() => return Ok(()),
        (None, _) => format!("La compagnie : à choisir parmi les entreprises des pièces ({}). Rien n'a été écrit.", lues()),
        (Some(c), _) if a_dire.contains_key(c.siren()) => return Ok(()),
        (Some(c), Some(r)) if r == c.siren() => return Ok(()),
        (Some(c), Some(r)) => match ctx.entreprise.siren.is_some() {
            true => format!("La fiche Employeur dit déjà le Siren {} : c'est lui qui dit la compagnie, pas {}. Rien n'a été écrit.", r, c.siren()),
            false => format!("Les pièces disent déjà la compagnie, Siren {} : pas {}. Rien n'a été écrit.", r, c.siren()),
        },
        (Some(c), None) if a_dire.is_empty() => format!("Aucune pièce du dossier d'import ne porte de Siren à choisir, pas même {} : rien n'a été écrit.", c.siren()),
        (Some(c), None) => format!("Le Siren {} n'est pas celui d'une entreprise des pièces ({}) : rien n'a été écrit.", c.siren(), lues()),
    };
    Err(socle::echec::erreur(Classe::Refuse, phrase))
}

// Le libelle du geste qui reprend ce que l'apercu a lu.
const REPRENDRE: crate::catalogue::Affiche = crate::catalogue::Affiche::new("Reprendre");

/// CE QUE `importation-apercu` ET `importer` RENDENT : l'ecran, et lui seul : celui de l'import (`importation-etat`), le
/// compte rendu de ce que l'import lit, ou a ecrit (`Importation`), sous lui, et ses
/// gestes : reprendre ce que l'apercu a lu (`importer`, sous le libelle « Reprendre »), tant que rien n'est ecrit et
/// qu'il y a quelque chose a reprendre, et lire les pieces scannees ; sinon, ceux de l'ecran de l'import.
#[derive(Debug, Serialize)]
struct CompteRenduDeLImport {
    phrase: Phrase,
    /// La couleur de la phrase, une fois l'import ecrit.
    #[serde(skip_serializing_if = "Option::is_none")]
    couleur: Option<&'static str>,
    /// Le compte rendu se pose a la place de l'ecran de l'import, ou le geste s'est fait.
    apres: ApresLeGeste,
    #[serde(flatten)]
    ecran: EcranDeLImport,
}

impl CompteRenduDeLImport {
    /// `a_dire` : les entreprises des pieces que la compagnie doit departager (`entreprises_a_dire`) ; « Reprendre » le
    /// lui demande.
    /// `ecran` : celui de l'import, sur la compagnie telle que le geste la laisse.
    /// `apres` : la compagnie que l'import laisse, quand il a ecrit ; une fiche creee avec des valeurs fausses s'y corrige.
    /// `ctx` : la compagnie du geste.
    fn de(ctx: &Contexte, mut ecran: EcranDeLImport, mut lu: Importation, a_dire: &BTreeMap<droit::fiche::Siren, declarations::identite::EmployeurLu>, apres: Option<&Contexte>) -> R<CompteRenduDeLImport> {
        let mots = MOTS_DU_COMPTE_RENDU;
        let a_reprendre = !(lu.ecrit || lu.rien_a_faire);
        // Dans une fictive, l'import est ferme (`compagnie::demo::import_ferme`) : ni « Reprendre », ni la lecture.
        let ouvert = compagnie::demo::import_ferme(&ctx.racine)?.is_none();
        let mut gestes: Vec<GesteDeLImport> = match (ouvert, a_reprendre) {
            (true, true) => vec![geste_importer(REPRENDRE, a_dire).principal()],
            (true, false) | (false, _) => Vec::new(),
        };
        if ouvert {
            gestes.extend(geste_lire_les_scans(&lu.tri.fichiers));
        }
        if !gestes.is_empty() {
            ecran.gestes = gestes.into_iter().map(GesteDeLImport::dans_l_ecran).collect();
        }
        let info = |titre: &str, phrase: String| crate::Encart::de(EtatDEcran::Information, titre, phrase);
        let attention = |titre: &str, phrase: String| crate::Encart::de(EtatDEcran::AFaire, titre, phrase);
        let mut encarts = Vec::new();
        // CE QUI N'EST PAS REPRIS, et que l'import se rejoue ; puis le tri entier, ce qui est mis de cote.
        let tri = &lu.tri;
        if let Some(nr) = tri.non_repris.as_ref().filter(|nr| !nr.fichiers.is_empty()) {
            encarts.push(attention(mots.non_repris, nr.phrase.to_string()));
            for f in &nr.fichiers {
                let (etat, quoi) = f.sort.en_mots();
                ecran.rangs.push(rang(Some(mots.non_repris), f.chemin.to_string(), vec![f.raison.clone()], Pastille::de(etat, quoi), Vec::new()));
            }
        }
        let comptes: Vec<String> = import::reponse::Sort::TOUS.iter().filter_map(|s| {
            let n = *tri.comptes.clone().de(*s);
            (n > 0).then(|| format!("{} : {}", s.en_mots().1, n))
        }).collect();
        encarts.push(info("", match comptes.is_empty() {
            true => tri.dit.clone(),
            false => format!("{} — {}", tri.dit, comptes.join(", ")),
        }));
        encarts.extend(tri.mises_de_cote.iter().map(|m| attention("", m.clone())));
        // CE QUE CHAQUE SORTE DE PIECE DONNE, puis ce qu'il faut savoir.
        if !lu.declarations_dit.is_empty() {
            encarts.push(info(mots.declarations, lu.declarations_dit.clone()));
        }
        encarts.extend(lu.bulletins.dit.clone().map(|d| info(mots.bulletins, d)));
        encarts.extend(lu.certificats.as_ref().map(|c| info(mots.certificats, c.dit.clone())));
        encarts.extend(lu.aem_pdf.as_ref().map(|c| info(mots.aem_pdf, c.dit.clone())));
        encarts.extend(lu.avertissements.iter().map(|a| attention("", a.clone())));
        // CE QUI LE CLOT : les personnes mises de cote, ce qui est repris (les fichiers ecrits), ce que les DSN ont pose
        // dans la configuration et ce qu'elles declarent autrement, puis ses notes.
        if !lu.identites.is_empty() && !lu.ecrit {
            encarts.push(attention(mots.identites, lu.identites.iter().map(|q| q.question.to_string()).collect::<Vec<_>>().join(" ")));
        }
        let couleur = lu.encart.as_ref().map(|p| p.couleur);
        let mut clot = |titre: &str, phrase: String| {
            let mut e = info(titre, phrase);
            if let Some(c) = couleur {
                e.couleur = c.into();
            }
            encarts.push(e);
        };
        let notes: Vec<String> = match (lu.ecrit, lu.rien_a_faire) {
            (true, false) => {
                let n = std::mem::take(&mut lu.fichiers).len();
                clot("Repris", format!("{} écrit{} dans la compagnie.", socle::ecran::compte(n, "fichier", "fichiers"), if n > 1 { "s" } else { "" }));
                vec![crate::ouverture::aide("import_copies")?.to_string()]
            }
            (_, true) => vec![crate::ouverture::aide("import_rien")?.to_string()],
            (false, false) => vec![lu.reprendre.clone(), crate::ouverture::aide("import_avant_clic")?.to_string()],
        };
        if !lu.parametrage.is_empty() {
            clot(mots.pose, lu.parametrage.join(" "));
        }
        if !lu.dsn_fait_foi.is_empty() {
            clot(mots.dsn_fait_foi, lu.dsn_fait_foi.iter().map(|x| x.phrase.to_string()).collect::<Vec<_>>().join(" "));
        }
        for n in notes.into_iter().filter(|n| !n.is_empty()) {
            clot("", n);
        }
        // LES FICHES que l'import cree, complete ou laisse, chacune ce qu'il en dit ; celle qui existe et dont il n'a rien a
        // dire ne se montre pas.
        let mut fiches = |liste: Vec<FicheImportee>, bloc: &str| -> R<()> {
            for mut f in liste {
                f.dire_ce_qui_se_montre();
                // Creee avec des valeurs fausses : « Corriger » ouvre ses cases fausses dans une boite, l'ecran reste.
                // Reste de cote faute de nom : « Le nommer » (quand ses pieces portent son NIR) cree sa fiche, l'import d'apres y rattache ses pieces.
                let gestes = match (apres, f.a_completer, &f.non_ecrite) {
                    (Some(ctx), true, _) => geste_corriger(ctx, &f)?.into_iter().collect(),
                    (_, _, Some(import::reponse::FicheNonEcrite::SansNom)) if ouvert => geste_nommer(ctx, &f)?.into_iter().collect(),
                    (_, _, _) => Vec::new(),
                };
                let dit: Vec<String> = f.lu_dans_dit.iter().cloned()
                    .chain(f.completer.iter().map(|c| format!("{} : {}", c.champ, c.dit)))
                    .chain(f.ecarts.iter().map(|e| format!("{} : {}", e.champ, e.dit)))
                    .chain(f.fautes.iter().cloned())
                    .collect();
                if f.etat == EtatFiche::Existante && dit.is_empty() {
                    continue;
                }
                ecran.rangs.push(rang(Some(bloc), f.libelle, dit, f.pastille, gestes));
            }
            Ok(())
        };
        fiches(lu.entreprise.take().into_iter().collect(), mots.entreprise)?;
        fiches(std::mem::take(&mut lu.salaries), mots.salaries)?;
        fiches(std::mem::take(&mut lu.spectacles), mots.spectacles)?;
        // LES TABLEAUX : le tri, fichier par fichier (les pages d'un PDF en detail) ; les ecarts des bulletins.
        ecran.tableaux = tableaux_du_tri(&lu.tri, &mots, &mut encarts)?;
        encarts.extend(std::mem::take(&mut ecran.encarts));
        ecran.encarts = encarts;
        Ok(CompteRenduDeLImport { phrase: lu.phrase, couleur: lu.couleur, apres: ApresLeGeste::PoserLEcran, ecran })
    }
}

/// « CORRIGER » UNE FICHE QUE L'IMPORT A CREEE AVEC DES VALEURS FAUSSES (`FicheImportee::a_completer`) : sa boite montre
/// ses cases fausses, remplies de ce que l'import a lu, et les enregistre dans la fiche (`GesteDeRoute::corrigeant`).
/// Aucun geste quand la fiche n'est plus dans la compagnie, ou qu'aucune de ses cases fausses ne se saisit.
fn geste_corriger(ctx: &Contexte, f: &FicheImportee) -> R<Option<GesteDeLEcranDeLImport>> {
    use declarations::champs::Gravite;
    use droit::cases_des_fiches::{CheminDeFiche, FicheAJuger};
    let Some(nommee) = f.fiche.nommee() else { return Ok(None) };
    let listes = std::cell::OnceCell::new();
    let mut cases = Vec::new();
    // Chaque case fausse une fois, quand plusieurs anomalies la visent.
    let mut fausses: Vec<droit::fiche::CaseDeFiche> = Vec::new();
    for a in f.anomalies.iter().filter(|a| a.gravite == Gravite::Erreur) {
        if fausses.contains(&a.champ) {
            continue;
        }
        fausses.push(a.champ);
        let chemin = CheminDeFiche::de(a.champ);
        let case = match nommee {
            FicheNommee::Entreprise => {
                let e = &ctx.entreprise;
                crate::fiches::case_a_remplir(ctx, &listes, FicheAJuger::Entreprise(e), &chemin, e.valeur_ecrite(a.champ), &|k, ch| e.ecrite_au_chemin(k, ch))?
            }
            FicheNommee::Salarie(k) => match ctx.salaries.get(k) {
                Some(s) => {
                    let s = &s.champs;
                    crate::fiches::case_a_remplir(ctx, &listes, FicheAJuger::Salarie(s), &chemin, s.valeur_ecrite(a.champ), &|k, ch| s.ecrite_au_chemin(k, ch))?
                }
                None => None,
            },
            FicheNommee::Spectacle(k) => match ctx.spectacles.get(k) {
                Some(s) => crate::fiches::case_a_remplir(ctx, &listes, FicheAJuger::Spectacle(s), &chemin, s.valeur_ecrite(a.champ), &|k, ch| s.ecrite_au_chemin(k, ch))?,
                None => None,
            },
        };
        cases.extend(case.map(|c| crate::redire::CaseDUneFiche::de(nommee, c)));
    }
    Ok((!cases.is_empty()).then(|| {
        crate::imprevus::GesteDeRoute::corrigeant(CORRIGER, cases).parmi(ChargeDUnGesteDeLImport::Sans, ValeursDUnGesteDeLImport::Depart, ChoixDUnGesteDeLImport::Cases)
    }))
}

/// « LE NOMMER » : UN SALARIE QUE SES PIECES NE NOMMENT PAS (`FicheNonEcrite::SansNom`) reste de cote ; sa boite montre son
/// nom et son prenom, vides, et son numero de securite sociale et sa cle tels que ses pieces les disent, et cree sa fiche
/// (`EnregistrerLaCase::de_la_neuve`). L'import d'apres retrouve ce salarie par son numero, et y rattache ses pieces.
fn geste_nommer(ctx: &Contexte, f: &FicheImportee) -> R<Option<GesteDeLEcranDeLImport>> {
    use droit::fiche::CaseSalarie;
    let Some(s) = f.donnees.salarie() else { return Ok(None) };
    // Sans NIR, la fiche creee ne rattrape pas ses pieces : l'import suivant les laisserait encore de cote.
    if s.valeur_ecrite(droit::fiche::CaseDeFiche::from(CaseSalarie::Nir)).is_none() {
        return Ok(None);
    }
    let a_montrer = [CaseSalarie::NomAffichage, CaseSalarie::PrenomAffichage, CaseSalarie::Nir, CaseSalarie::NirCle].map(droit::fiche::CaseDeFiche::from);
    let mut cases = Vec::new();
    for champ in a_montrer {
        let case = crate::fiches::case_de_la_neuve(ctx, NomDeFiche::Salarie, champ, s.valeur_ecrite(champ))?;
        cases.extend(case.map(|c| crate::redire::CaseDUneFiche::de_la_neuve(NomDeFiche::Salarie, c)));
    }
    // Toutes ses cases, ou pas de geste : nommer sans le NIR ne rattache rien.
    Ok((cases.len() == a_montrer.len()).then(|| {
        crate::imprevus::GesteDeRoute::corrigeant(NOMMER, cases).parmi(ChargeDUnGesteDeLImport::Sans, ValeursDUnGesteDeLImport::Depart, ChoixDUnGesteDeLImport::Cases)
    }))
}

const NOMMER: crate::catalogue::Affiche = crate::catalogue::Affiche::new("Le nommer");
const CORRIGER: crate::catalogue::Affiche = crate::catalogue::Affiche::new("Corriger");
const REMPLIR: crate::catalogue::Affiche = crate::catalogue::Affiche::new("Remplir");
const POUR_DEMARRER: &str = "Pour démarrer";

/// Le tableau du tri, fichier par fichier, replie : les fichiers qui ont le meme sort pour la meme raison s'y disent
/// ensemble, a la place du premier ; un PDF de plusieurs pages a sa rangee, et ses pages en detail. Puis celui des ecarts entre un bulletin et ce que la DSN ou l'historique disait
/// de la meme paie (le bulletin fait foi sur les montants : l'ecart est note, et l'encart qui le dit se pose).
fn tableaux_du_tri(tri: &import::reponse::TriVu, mots: &MotsDuCompteRenduDeLImport, encarts: &mut Vec<crate::Encart>) -> R<Vec<socle::ecran::TableauRendu>> {
    use socle::ecran::{ColonneRendue, Pastille, RangeeRendue, SorteDeRangee, TableauRendu};
    // Le sort d'un fichier ou d'une page : ses mots dans la colonne de l'etat, sa couleur sur la rangee.
    let rangee = |sorte, quoi: String, s: import::reponse::Sort, raison: &str| {
        let (etat, mots) = s.en_mots();
        RangeeRendue::de(sorte, vec![Some(quoi), Some(mots.to_string()), Some(raison.to_string())]).en_etat(&Pastille::de(etat, mots))
    };
    let mut fichiers = Vec::new();
    let mut ecarts = Vec::new();
    let mut ensemble: Vec<(import::reponse::Sort, &str, usize, Vec<String>)> = Vec::new();
    for f in &tri.fichiers {
        let chemin = format!("{}{}", f.chemin, f.de_dit.iter().map(|d| format!(" {}", d)).collect::<String>());
        if f.pages.len() > 1 {
            fichiers.push(rangee(SorteDeRangee::Ligne, chemin, f.sort, &f.raison));
            fichiers.extend(f.pages.iter().map(|p| rangee(SorteDeRangee::Detail, p.page_dit.clone(), p.sort, &p.raison)));
        } else if let Some((_, _, _, noms)) = ensemble.iter_mut().find(|(s, raison, _, _)| *s == f.sort && *raison == f.raison) {
            noms.push(chemin);
        } else {
            ensemble.push((f.sort, &f.raison, fichiers.len(), vec![chemin]));
            fichiers.push(rangee(SorteDeRangee::Ligne, String::new(), f.sort, &f.raison));
        }
        for p in &f.pages {
            for e in &p.infos.ecarts {
                let mois = p.infos.mois.map(|m| m.libelle(socle::mois::Graphie::Accentuee));
                ecarts.push(RangeeRendue::de(SorteDeRangee::Ligne, vec![Some(p.ou_dit.clone()), mois, Some(e.champ_dit.to_string()), Some(e.valeur.clone()), Some(e.bulletin.clone()), Some(e.pastille.mots.clone())]).en_etat(&e.pastille));
            }
        }
    }
    for (_, _, rang, noms) in ensemble {
        fichiers[rang].cellules[0] = Some(noms.join(", "));
    }
    let mut out = vec![TableauRendu {
        titre: None,
        colonnes: vec![ColonneRendue::de_texte(mots.fichier), ColonneRendue::de_l_etat(mots.sort), ColonneRendue::de_texte(mots.raison)],
        rangees: fichiers,
        saisie: None,
        replie: Some(mots.fichier_par_fichier.to_string()),
    }];
    if !ecarts.is_empty() {
        encarts.push(crate::Encart::de(EtatDEcran::Information, mots.ecarts, crate::ouverture::aide("import_ecarts")?.to_string()));
        out.push(TableauRendu {
            titre: Some(mots.ecarts),
            colonnes: vec![
                ColonneRendue::de_texte(mots.ecart_bulletin),
                ColonneRendue::de_texte(mots.ecart_mois),
                ColonneRendue::de_texte(mots.ecart_champ),
                ColonneRendue::de_nombres(mots.ecart_dsn),
                ColonneRendue::de_nombres(mots.ecart_imprime),
                ColonneRendue::de_l_etat(mots.sort),
            ],
            rangees: ecarts,
            saisie: None,
            replie: None,
        });
    }
    Ok(out)
}

/// LES TITRES DU COMPTE RENDU DE L'IMPORT, tels que la page les montre : chaque partie, chaque colonne de ses tableaux.
#[derive(Debug, Serialize)]
struct MotsDuCompteRenduDeLImport {
    /// Les pieces que l'import ne reprend pas, et pourquoi (`tri.non_repris`).
    non_repris: &'static str,
    /// Le tableau du tri, fichier par fichier (`tri.fichiers`), et ses trois colonnes.
    fichier_par_fichier: &'static str,
    fichier: &'static str,
    sort: &'static str,
    raison: &'static str,
    /// Ce que l'import dit de chaque sorte de piece (`Importation`).
    declarations: &'static str,
    bulletins: &'static str,
    certificats: &'static str,
    aem_pdf: &'static str,
    /// Les fiches creees, completees ou laissees (`entreprise`, `salaries`, `spectacles`).
    entreprise: &'static str,
    salaries: &'static str,
    spectacles: &'static str,
    /// Le tableau des ecarts entre un bulletin et ce que la DSN ou l'historique disait, et ses colonnes.
    ecarts: &'static str,
    ecart_bulletin: &'static str,
    ecart_mois: &'static str,
    ecart_champ: &'static str,
    ecart_dsn: &'static str,
    ecart_imprime: &'static str,
    /// Ce que les DSN ont pose dans la configuration (`parametrage`), ce qu'elles declarent autrement (`dsn_fait_foi`),
    /// et les personnes mises de cote (`cloture.questions`).
    pose: &'static str,
    dsn_fait_foi: &'static str,
    identites: &'static str,
}

const MOTS_DU_COMPTE_RENDU: MotsDuCompteRenduDeLImport = MotsDuCompteRenduDeLImport {
    non_repris: "Non repris",
    fichier_par_fichier: "Fichier par fichier",
    fichier: "Fichier",
    sort: "Sort",
    raison: "Raison",
    declarations: "Déclarations",
    bulletins: "Bulletins de paie",
    certificats: "Certificats Congés Spectacles",
    aem_pdf: "AEM en PDF",
    entreprise: "Employeur",
    salaries: "Salariés",
    spectacles: "Spectacles",
    ecarts: "Écarts des bulletins",
    ecart_bulletin: "Bulletin",
    ecart_mois: "Mois",
    ecart_champ: "Champ",
    ecart_dsn: "DSN ou historique",
    ecart_imprime: "Bulletin",
    pose: "Posé dans la configuration",
    dsn_fait_foi: "La DSN fait foi",
    identites: crate::importation::identite::LA_MEME_PERSONNE,
};

impl Dite for CompteRenduDeLImport {
    fn phrase(&self) -> &Phrase {
        &self.phrase
    }
}

/// `importation-etat` : l'ecran de l'import (`EcranDeLImport`), tel que la page le pose.
#[derive(Debug, Serialize)]
struct EtatImportation {
    phrase: Phrase,
    #[serde(flatten)]
    ecran: EcranDeLImport,
}

impl Dite for EtatImportation {
    fn phrase(&self) -> &Phrase {
        &self.phrase
    }
}

/// Une source reprise, telle que la page la lit.
#[derive(Debug, Serialize)]
struct RepriseVue {
    #[serde(serialize_with = "source_de_la_reprise")]
    source: Source,
    quoi: &'static str,
    nombre: usize,
    du: Option<MoisOuJour>,
    au: Option<MoisOuJour>,
    le: Option<Jour>,
    /// Les DSN reprises : une par mois declare.
    #[serde(skip_serializing_if = "Option::is_none")]
    declarations: Option<usize>,
    /// Les bulletins : les contrats qu'ils attestent, et les pieces copiees sous `historique/bulletins/`.
    #[serde(skip_serializing_if = "Option::is_none")]
    contrats: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    copies: Option<usize>,
}

/// La piece d'une reprise, ecrite comme l'etat de l'import la montre : `DSN`, `AEM`, `certificats`, `bulletins`.
fn source_de_la_reprise<S: serde::Serializer>(source: &Source, s: S) -> Result<S::Ok, S::Error> {
    s.serialize_str(match source {
        Source::Dsn => "DSN",
        Source::Aem => "AEM",
        Source::Certificat => "certificats",
        Source::Bulletin => "bulletins",
    })
}

/// CE QUI PARLE A L'EDITEUR : un incident de ce poste, ou un signalement que la compagnie lui a envoye ; ecrit
/// `incident`, `signalement`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
enum SorteDeMessage {
    Incident,
    Signalement,
}

/// Un incident ou un signalement de ce poste qui parle de l'import, tel que la page le lit.
#[derive(Debug, Serialize)]
struct MessageEditeur {
    canal: SorteDeMessage,
    #[serde(with = "socle::paris::ecrit::seconde")]
    quand: socle::paris::Moment,
    resume: String,
    parti: bool,
    repondu: bool,
    pastille: socle::ecran::Pastille,
    titre_dit: String,
}

/// Une source reprise : combien, de quand a quand, quel jour.
struct Reprise {
    nombre: usize,
    du: Option<MoisOuJour>,
    au: Option<MoisOuJour>,
    le: Option<Jour>,
}

impl Reprise {
    /// Rien de repris encore.
    fn aucune() -> Reprise {
        Reprise { nombre: 0, du: None, au: None, le: None }
    }
}

/// `reprises` de `importation-etat` : DSN, AEM, certificats Congés Spectacles, bulletins, dans cet ordre, celles qui ont
/// repris quelque chose.
fn reprises_faites(racine: &Path, contrats: &[engagement::importe::ContratRelu], paies: &[engagement::importe::PaieRelue]) -> R<Vec<RepriseVue>> {
    use engagement::importe::Attestation;
    let (mut aem, mut contrats_bulletins, mut certificats) = (Reprise::aucune(), Reprise::aucune(), Reprise::aucune());
    for c in contrats {
        let cible = match c.contrat.atteste_par {
            Attestation::Bulletin => &mut contrats_bulletins,
            Attestation::Certificat => &mut certificats,
            Attestation::Aem => &mut aem,
        };
        cible.voir(c.periode.map(|p| MoisOuJour::Jour(p.debut())), c.periode.and_then(|p| p.fin()).map(MoisOuJour::Jour), c.contrat.importe_le);
    }
    let (mut dsn, mut bulletins) = (Reprise::aucune(), Reprise::aucune());
    // Les DSN reprises : une par mois declare (la phrase de l'etat dit des declarations, pas des versements).
    let mut mois_dsn: BTreeSet<socle::mois::Mois> = BTreeSet::new();
    for x in paies {
        let le = x.paie.importe_le;
        let mois = Some(MoisOuJour::Mois(x.mois));
        // Une paie declaree par une DSN et completee par un bulletin compte des deux cotes : elle a les deux sources.
        if !x.paie.contrat.d_un_bulletin() {
            dsn.voir(mois, mois, le);
            mois_dsn.insert(x.mois);
        }
        if x.paie.contrat.d_un_bulletin() || x.paie.bulletin.is_some() {
            bulletins.voir(mois, mois, le);
        }
    }
    let copies = copies_reprises(racine)?;
    let mut out = Vec::new();
    let base = |source: Source, quoi: &'static str, r: &Reprise| RepriseVue {
        source,
        quoi,
        nombre: r.nombre,
        du: r.du,
        au: r.au,
        le: r.le,
        declarations: None,
        contrats: None,
        copies: None,
    };
    if dsn.nombre > 0 {
        out.push(RepriseVue { declarations: Some(mois_dsn.len()), ..base(Source::Dsn, "versements déclarés", &dsn) });
    }
    if aem.nombre > 0 {
        out.push(base(Source::Aem, "contrats attestés", &aem));
    }
    if certificats.nombre > 0 {
        out.push(base(Source::Certificat, "certificats Congés Spectacles", &certificats));
    }
    if bulletins.nombre > 0 || contrats_bulletins.nombre > 0 || copies > 0 {
        let mut b = RepriseVue { contrats: Some(contrats_bulletins.nombre), copies: Some(copies), ..base(Source::Bulletin, "bulletins de paie", &bulletins) };
        if b.le.is_none() {
            b.le = contrats_bulletins.le;
        }
        out.push(b);
    }
    Ok(out)
}

/// Les pieces copiees sous `historique/bulletins/` : aucune tant que le dossier n'existe pas. Un dossier qui ne se lit
/// pas se refuse.
fn copies_reprises(racine: &Path) -> R<usize> {
    let dossier = import::mois::dossier_des_bulletins(racine);
    if !disque::fichiers::existe_lu(&dossier)? {
        return Ok(0);
    }
    let disque = |e: std::io::Error| socle::echec::du_disque(&dossier, &e).reclasser(Classe::Disque);
    let mut n = 0;
    for e in std::fs::read_dir(&dossier).map_err(disque)? {
        if e.map_err(disque)?.path().is_file() {
            n += 1;
        }
    }
    Ok(n)
}

/// `editeur` de `importation-etat` : les incidents (`journal/incidents.json`) et les signalements partis de la compagnie
/// (la boite du poste, `problemes::boite_de`) qui parlent de l'import -- un incident de nature `refus` n'en est pas : la
/// phrase a ete dite a l'ecran. Rien que ce qu'ils portent deja (caviarde).
fn attend_l_editeur(racine: &Path) -> R<Vec<MessageEditeur>> {
    let parle_d_import = |t: &str| {
        let t = t.to_lowercase();
        t.contains("import") || t.contains("repris")
    };
    let mut out = Vec::new();
    for l in compagnie::incidents::lire(racine)? {
        // Les ecarts de calcul de l'import sont l'etude de l'editeur (`import::ecarts`) : rien n'y attend la compagnie.
        if l.ou == import::ecarts::OU {
            continue;
        }
        // Un refus (un dossier mal tape, un export absent) se dit a l'ecran ; il n'attend pas l'editeur.
        if l.quoi == compagnie::incidents::REFUS || !parle_d_import(&format!("{} {}", l.ou, l.genre)) {
            continue;
        }
        if l.envoi.etat == compagnie::incidents::SANS_OBJET {
            continue;
        }
        let parti = l.envoi.etat == compagnie::incidents::DEPOSE;
        let dit = if l.resume.is_empty() { l.genre } else { l.resume };
        out.push(message(SorteDeMessage::Incident, l.quand,Some(dit), parti, false));
    }
    // Ceux de la boite du poste qui sont partis de cette compagnie.
    let boite = compagnie::problemes::boite_de(racine);
    let ici = compagnie::installation::DossierRattache::de(boite.installation(), racine)?;
    for s in compagnie::problemes::signalements(&boite)? {
        if ici.is_none() || s.garde.compagnie != ici || !parle_d_import(&s.garde.texte) {
            continue;
        }
        let (parti, repondu) = (s.etat == compagnie::problemes::EtatDuMessage::Arrive, s.garde.reponse.is_some());
        out.push(message(SorteDeMessage::Signalement, s.garde.quand,Some(s.garde.texte), parti, repondu));
    }
    Ok(out)
}

/// Un message a l'editeur, son titre et sa pastille : la reponse recue, faite ; le reste attend l'editeur, rien que la
/// compagnie ait a faire.
fn message(canal: SorteDeMessage, quand: socle::paris::Moment,resume: Option<String>, parti: bool, repondu: bool) -> MessageEditeur {
    let quoi = match canal {
        SorteDeMessage::Signalement => "Message à l'éditeur",
        SorteDeMessage::Incident => "Incident",
    };
    let titre_dit = format!("{} du {}", quoi, quand.dit());
    let pastille = match (repondu, parti) {
        (true, _) => socle::ecran::Pastille::de(socle::ecran::EtatDEcran::Fait, "réponse reçue"),
        (false, true) => socle::ecran::Pastille::de(socle::ecran::EtatDEcran::Information, "attend l'éditeur"),
        (false, false) => socle::ecran::Pastille::de(socle::ecran::EtatDEcran::Information, "pas encore parti"),
    };
    let resume: String = resume.into_iter().collect();
    MessageEditeur { canal, quand, resume, parti, repondu, pastille, titre_dit }
}

impl Reprise {
    /// Une ligne de plus : ses dates, et le jour ou elle a ete reprise.
    fn voir(&mut self, debut: Option<MoisOuJour>, fin: Option<MoisOuJour>, le: Option<Jour>) {
        self.nombre += 1;
        if let Some(d) = debut {
            if self.du.as_ref().is_none_or(|x| &d < x) {
                self.du = Some(d);
            }
        }
        if let Some(f) = fin {
            if self.au.as_ref().is_none_or(|x| &f > x) {
                self.au = Some(f);
            }
        }
        if let Some(l) = le {
            if self.le.as_ref().is_none_or(|x| &l > x) {
                self.le = Some(l);
            }
        }
    }
}
