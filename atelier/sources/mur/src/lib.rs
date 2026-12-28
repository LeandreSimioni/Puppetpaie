//! Le mur : le dossier de la compagnie et le monde (les fichiers, l'horloge), lus et ecrits a un seul endroit. Il est
//! juste au-dessus de `engagement` : le calcul, en dessous, ne touche aucun fichier et recoit ses variables typees ;
//! seul le mur les lit dans le dossier de la compagnie et y ecrit ce que le calcul rend.
#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use droit::contexte::{Contexte, FichierEffectifs, LuDeLaCompagnie, EFFECTIFS, ENTREPRISE, ORGANISMES, SALARIES, SPECTACLES};
use droit::emplois::{MetierCree, MetiersCrees, CREES_ILLISIBLES, METIERS_CREES};
use droit::fiche::{Idcc, NomDeFiche};
use droit::organismes::{FichierOrganismes, Organismes};
use droit::texte_de_convention::TexteDeLaConvention;
use socle::date::Jour;
use socle::echec::R;
use socle::fichiers::CheminRelatif;

/// LE CONTEXTE DE LA COMPAGNIE `racine` a la date `date` : ce que le mur en lit (`lu`), et le jour qu'on est, lu une
/// fois a l'horloge du moteur (`droit::contexte::aujourdhui` : le temps simule, le jour pose, ou la montre).
/// Sans `date`, ce jour-la : une seule source pour les deux.
pub fn contexte(racine: &Path, date: Option<Jour>) -> R<Contexte> {
    let aujourdhui = droit::contexte::aujourdhui()?;
    let date = match date {
        Some(d) => d,
        None => aujourdhui,
    };
    Ok(Contexte::de(lu(racine)?, aujourdhui, date))
}

/// LE CONTEXTE DE LA COMPAGNIE `racine` AU JOUR `jour`, qui est aussi celui qu'on est (l'horloge de la compagnie
/// fictive : `routes::horloge`, le jour qu'elle joue).
pub fn contexte_au_jour(racine: &Path, jour: Jour) -> R<Contexte> {
    Ok(Contexte::de(lu(racine)?, jour, jour))
}

/// LE CONTEXTE `ctx` RELU : ce que le geste vient d'ecrire dans le dossier de la compagnie se lit, le jour qu'on est et la
/// date restent les siens.
pub fn relu(ctx: &Contexte) -> R<Contexte> {
    Ok(Contexte::de(lu(&ctx.racine)?, ctx.aujourdhui, ctx.date))
}

/// CE QUE LE CALCUL LIT DU DOSSIER DE LA COMPAGNIE `racine` (`LuDeLaCompagnie`), une fois par geste
/// (`disque::forme::une_fois_par_geste` : ce que le geste ecrit sous `config/` le fait relire) : les fiches, les effectifs
/// ecrits, les surcouches du bareme, le catalogue des rubriques et les metiers crees.
pub fn lu(racine: &Path) -> R<Arc<LuDeLaCompagnie>> {
    let cfg = racine.join(socle::fichiers::CONFIG);
    let fiches = [ENTREPRISE, SALARIES, SPECTACLES].map(|c| cfg.join(c.nom()));
    disque::forme::une_fois_par_geste(&cfg, || {
        Ok(LuDeLaCompagnie {
            racine: racine.to_path_buf(),
            entreprise: fiche_posee(&fiches[0], NomDeFiche::Entreprise)?,
            salaries: fiche_posee(&fiches[1], NomDeFiche::Salarie)?,
            spectacles: fiche_posee(&fiches[2], NomDeFiche::Spectacle)?,
            effectifs: effectifs_lus(racine),
            surcouches: surcouches(racine)?,
            catalogues: catalogues(racine),
            metiers_crees: metiers_crees(racine).map(Arc::new),
        })
    })
}

/// `config/effectifs.json` de la compagnie, lu par sa forme ; aucun s'il n'existe pas.
pub fn effectifs_lus(racine: &Path) -> R<Option<FichierEffectifs>> {
    let p = EFFECTIFS.dans(racine);
    if !disque::fichiers::existe_lu(&p)? {
        return Ok(None);
    }
    disque::forme::lire_fichier(&p, "Le fichier des effectifs de la compagnie (config/effectifs.json) ne se lit pas.").map(Some)
}

/// LES SURCOUCHES DU BAREME DE LA COMPAGNIE (`config/baremes/<an>.json`, `droit::contexte::surcouche`), par annee : chacune
/// lue par sa forme, ou son refus (la phrase dit ce que la compagnie corrige, la cle a part). Un fichier du dossier qui
/// ne nomme pas une annee n'en est pas une ; le disque qui refuse de lire le dossier se dit. Une `source` que la compagnie y a
/// ecrite quand aucune ne portait son lien se lit et ne dit rien (`sans_les_sources_sans_lien`).
fn surcouches(racine: &Path) -> R<BTreeMap<socle::mois::Annee, R<droit::forme_bareme::Surcouche>>> {
    let mut out = BTreeMap::new();
    for p in disque::fichiers::entrees(&droit::contexte::BAREMES.dans(racine))?.into_iter().flatten() {
        let Some(an) = droit::contexte::annee_de_la_surcouche(&CheminRelatif::sous(racine, &p)?) else { continue };
        const ILLISIBLE: &str = "Le barème propre à la compagnie (config/baremes) porte une clé ou une valeur que le moteur ne sait pas lire : la corriger dans ce fichier.";
        let lue = disque::forme::lire_fichier(&p, ILLISIBLE).or_else(|refus| {
            let mut ancienne: serde_json::Value = disque::forme::lire_fichier(&p, ILLISIBLE)?;
            sans_les_sources_sans_lien(&mut ancienne);
            socle::forme::lire(&ancienne, ILLISIBLE).map_err(|_| refus)
        });
        out.insert(an, lue);
    }
    Ok(out)
}

fn sans_les_sources_sans_lien(v: &mut serde_json::Value) {
    match v {
        serde_json::Value::Object(o) => {
            let sans_lien = |s: &serde_json::Value| match s.get("sources").and_then(serde_json::Value::as_array) {
                Some(plusieurs) => plusieurs.iter().any(|x| x.get("lien").is_none()),
                None => s.get("lien").is_none(),
            };
            if o.get("source").is_some_and(sans_lien) {
                o.remove("source");
            }
            o.values_mut().for_each(sans_les_sources_sans_lien);
        }
        serde_json::Value::Array(a) => a.iter_mut().for_each(sans_les_sources_sans_lien),
        _ => {}
    }
}

/// LA LECTURE DE `config/organismes.json`, la seule, une fois par geste (ce que le geste y ecrit le fait relire) ;
/// absent, il ne dit rien.
pub fn fichier_organismes(racine: &Path) -> R<Arc<FichierOrganismes>> {
    let p = ORGANISMES.dans(racine);
    disque::forme::une_fois_par_geste(&p, || match p.is_file() {
        true => lire_comme_une_fiche(&p, ORGANISMES.texte()),
        false => Ok(FichierOrganismes::default()),
    })
}

/// LA LECTURE DES FICHES D'UNE COMPAGNIE, la seule (`config/entreprise.json` en `FicheEntrepriseDatee`,
/// `config/salaries.json` en `Salaries`, `config/spectacles.json` en `Spectacles` ; `nom` dit laquelle) : le fichier
/// d'une installation posee (`disque::forme::lire_fichier_pose_en_phrase`). Une valeur qu'une case ne lit plus est tenue
/// pour non dite et se garde (`Datee::illisible`), une cle que la forme ne connait pas se garde et ne dit rien : ni l'une
/// ni l'autre ne ferme la compagnie (`routes::non_lus` les dit). Une fiche de salarie ou de spectacle dont la structure est
/// fausse (elle n'est pas un objet, une case n'est pas une liste datee, un jour `depuis` est illisible) se met de cote, seule
/// et telle qu'ecrite (`FichePosee::sauver`). Un fichier qui n'est pas du JSON, ou la fiche de l'employeur ainsi abimee, se refuse en mots d'administrateur (`droit::fiche::refus_de_fiche_posee`) ; le detail technique va a part.
pub fn lire_fiche_posee<T: droit::fiche::FichePosee>(chemin: &Path, nom: NomDeFiche) -> R<T> {
    fiche_posee(chemin, nom).map(Arc::unwrap_or_clone)
}

/// `lire_fiche_posee`, partagee : le contexte d'un geste la prend sans la copier (`lu`).
fn fiche_posee<T: droit::fiche::FichePosee>(chemin: &Path, nom: NomDeFiche) -> R<Arc<T>> {
    disque::forme::lire_fichier_pose_en_phrase(chemin, |_cle, _detail| droit::fiche::refus_de_fiche_posee(nom), T::sauver)
}

/// LA SEULE LECTURE de `config/metiers-crees.json` sous `racine` (`droit::emplois::MetiersCrees::verifies`), une fois par
/// geste par `lu` : aucun sans le fichier. Un fichier qui ne se lit pas, ou qui ne tient pas, est `Classe::Illisible` :
/// une lecture le passe et le dit (`routes::metiers`) ; le calcul ne le refuse qu'a un code cree
/// (`droit::emplois::CodeEmploi::metier`).
fn metiers_crees(racine: &Path) -> R<Vec<MetierCree>> {
    let illisible = |e: socle::echec::Echec| e.reclasser(socle::echec::Classe::Illisible);
    match disque::forme::partagee::<MetiersCrees>(&METIERS_CREES.dans(racine), CREES_ILLISIBLES).map_err(illisible)? {
        Some(lus) => lus.verifies(),
        None => Ok(Vec::new()),
    }
}

/// LA SEULE LECTURE DU CATALOGUE DE LA COMPAGNIE sous `racine` (`config/rubriques-compagnie.json`, stricte ; absent,
/// il ne dit aucune rubrique), toutes ses epoques (`droit::catalogue::Catalogues`), construit une fois par geste
/// (`disque::forme::une_fois_par_geste` : ce que le geste y ecrit le fait relire). Le calcul le recoit par `lu`
/// (`LuDeLaCompagnie::catalogues`) ; le demandent par la racine ce qui se lit sans compagnie, depuis l'installation (un
/// contrat depose, `routes::accueil::relecture_des_contrats` ; les bulletins de la page des droits,
/// `routes::accueil::droits_des_pieces`), les bulletins fabriques par l'atelier et les tests.
pub fn catalogues(racine: &Path) -> R<Arc<droit::catalogue::Catalogues>> {
    socle::compteurs::compter(socle::compteurs::Compteur::CataloguesDesRubriques);
    let p = droit::catalogue::RUBRIQUES_COMPAGNIE.dans(racine);
    // UNE FOIS PAR CONTENU : le meme fichier, aux memes octets (ou le meme absent), sous la meme racine, donne le meme
    // catalogue, dont les epoques deja construites servent encore (`Catalogues::au`).
    type Construits = std::sync::Mutex<std::collections::HashMap<std::path::PathBuf, (Option<Vec<u8>>, Arc<droit::catalogue::Catalogues>)>>;
    static CONSTRUITS: std::sync::OnceLock<Construits> = std::sync::OnceLock::new();
    let construits = CONSTRUITS.get_or_init(Default::default);
    let fait = disque::forme::une_fois_par_geste(&p, || {
        let octets = match disque::fichiers::octets(&p) {
            Ok(o) => Some(o),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => return Err(socle::fichiers::panne(&e, &p)),
        };
        if let Some((_, c)) = socle::memoire::tenu(construits).get(&p).filter(|(vus, _)| *vus == octets) {
            return Ok(c.clone());
        }
        let ecrites = match &octets {
            Some(_) => Some(lire_comme_une_fiche::<droit::catalogue::RubriquesDeLaCompagnie>(&p, droit::catalogue::RUBRIQUES_COMPAGNIE.texte())?),
            None => None,
        };
        let c = Arc::new(droit::catalogue::Catalogues::de(racine, ecrites)?);
        socle::fichiers::ranger(construits, p.clone(), (octets, c.clone()));
        Ok(c)
    })?;
    Ok((*fait).clone())
}

/// LE TEXTE DE LA CONVENTION `idcc` TEL QUE LE LOGICIEL L'ENVOIE, sous le dossier `conventions` du depot public
/// (`droit::texte_de_convention::DOSSIER_DU_DEPOT`, au chemin ou il est servi, `servi_sous`), lu dans sa forme stricte ;
/// aucun s'il n'y est pas. Le seul chemin vers le texte qu'une source cite sans fichier
/// (`droit::source::TexteCite::Convention`) : l'atelier et le test des sources y lisent chaque article cite.
pub fn texte_servi(conventions: &Path, idcc: &Idcc) -> R<Option<TexteDeLaConvention>> {
    let chemin = conventions.join(droit::texte_de_convention::servi_sous(idcc));
    match disque::fichiers::texte(&chemin) {
        Ok(t) => Ok(Some(socle::forme::lire_texte(&t, &format!("{} ne se lit pas.", chemin.display()))?)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(socle::echec::du_disque(&chemin, &e)),
    }
}

/// LES ORGANISMES ET CONTRATS DE LA DSN a la date du contexte `ctx`, composes depuis les textes livres et la
/// configuration de cette date (convention, bareme, `config/organismes.json` pour ce que la compagnie a saisi) :
/// `droit::organismes::composer`. Ce qu'un texte donne entier vaut sans que la compagnie ait rien enregistre.
pub fn organismes(ctx: &Contexte) -> R<Organismes> {
    let (saisi, prises) = droit::organismes::saisis(ctx, &*fichier_organismes(&ctx.racine)?)?;
    droit::organismes::composer(ctx, &saisi, prises, &BTreeMap::new(), None)
}

/// LA LECTURE D'UN FICHIER DE LA CONFIGURATION ECRIT COMME UNE FICHE (les organismes, les rubriques de la compagnie),
/// stricte : `fichier` le nomme dans les refus, qui disent la cle fautive jusqu'a sa case et quoi faire.
pub fn lire_comme_une_fiche<T: serde::de::DeserializeOwned>(chemin: &Path, fichier: &str) -> R<T> {
    disque::forme::lire_fichier_en_phrase(chemin, |cle, detail| droit::fiche::refus_de_fiche(fichier, cle, detail))
}
