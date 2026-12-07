//! Le mur : le dossier de la compagnie et le monde (les fichiers, l'horloge), lus et ecrits a un seul endroit. Il est
//! juste au-dessus de `engagement` : le calcul, en dessous, ne touche aucun fichier et recoit ses variables typees ;
//! seul le mur les lit dans le dossier de la compagnie et y ecrit ce que le calcul rend.
#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Arc, OnceLock};

use droit::contexte::{Contexte, FichierEffectifs, Lectures, LuDeLaCompagnie, MemoDesBaremes, EFFECTIFS, ENTREPRISE, ORGANISMES, SALARIES, SPECTACLES};
use droit::fiche::NomDeFiche;
use droit::organismes::{FichierOrganismes, Organismes};
use socle::date::Jour;
use socle::echec::R;
use socle::fichiers::CheminRelatif;

/// LE CONTEXTE DE LA COMPAGNIE `racine` a la date `date` : ce que le mur en lit (`lu`), et le jour qu'on est, lu une
/// fois a l'horloge du moteur (`droit::contexte::aujourdhui_sans_note` : le temps simule, le jour pose, ou la montre).
/// Sans `date`, ce jour-la : une seule source pour les deux.
pub fn contexte(racine: &Path, date: Option<Jour>) -> R<Contexte> {
    let aujourdhui = droit::contexte::aujourdhui_sans_note()?;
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
/// (`socle::forme::une_fois_par_geste` : ce que le geste ecrit sous `config/` le fait relire) : les fiches, les effectifs
/// ecrits et les surcouches du bareme. Servies sans relire, les fiches se notent quand meme au registre d'un calcul suivi ;
/// les effectifs et les surcouches gardent ce que leur lecture a note, que le contexte redit la ou il s'en sert.
pub fn lu(racine: &Path) -> R<Arc<LuDeLaCompagnie>> {
    let cfg = racine.join(socle::fichiers::CONFIG);
    let fiches = [ENTREPRISE, SALARIES, SPECTACLES].map(|c| cfg.join(c.nom()));
    let mut lues = false;
    let lu = socle::forme::une_fois_par_geste(&cfg, || {
        lues = true;
        let (effectifs, effectifs_lus) = notee(racine, || effectifs_lus(racine))?;
        Ok(LuDeLaCompagnie {
            racine: racine.to_path_buf(),
            entreprise: droit::fiche::lire_fiche_posee(&fiches[0], NomDeFiche::Entreprise)?,
            salaries: droit::fiche::lire_fiche_posee(&fiches[1], NomDeFiche::Salarie)?,
            spectacles: droit::fiche::lire_fiche_posee(&fiches[2], NomDeFiche::Spectacle)?,
            effectifs,
            effectifs_lus,
            surcouches: surcouches(racine)?,
            baremes: memo_des_baremes(),
        })
    })?;
    if !lues {
        fiches.iter().for_each(|p| socle::fichiers::noter_si_besoin(p));
    }
    Ok(lu)
}

/// Le memo des baremes du processus, que chaque lecture passe au contexte (`LuDeLaCompagnie::baremes`).
fn memo_des_baremes() -> Arc<MemoDesBaremes> {
    static MEMO: OnceLock<Arc<MemoDesBaremes>> = OnceLock::new();
    MEMO.get_or_init(Arc::default).clone()
}

/// CE QUE `lire` REND, et ce que sa lecture a note (`Lectures`), dans un registre qui lui est propre
/// (`socle::fichiers::suivre`) ; refermé quoi que `lire` rende, et redit au registre d'en dessous s'il en est un.
fn notee<T>(racine: &Path, lire: impl FnOnce() -> R<T>) -> R<(R<T>, Lectures)> {
    socle::fichiers::suivre(racine, &socle::fichiers::dossier_du_code());
    let lu = lire();
    Ok((lu, socle::fichiers::rendre()?))
}

/// `config/effectifs.json` de la compagnie, lu par sa forme ; aucun s'il n'existe pas.
pub fn effectifs_lus(racine: &Path) -> R<Option<FichierEffectifs>> {
    let p = EFFECTIFS.dans(racine);
    if !socle::fichiers::existe_lu(&p)? {
        return Ok(None);
    }
    socle::forme::lire_fichier(&p, "Le fichier des effectifs de la compagnie (config/effectifs.json) ne se lit pas.").map(Some)
}

/// LES SURCOUCHES DU BAREME DE LA COMPAGNIE (`config/baremes/<an>.json`, `droit::contexte::surcouche`), par annee : chacune
/// lue par sa forme, ou son refus (la phrase dit ce que la compagnie corrige, la cle a part), avec ce que sa lecture a
/// note. Un fichier du dossier qui ne nomme pas une annee n'en est pas une ; le disque qui refuse de lire le dossier se
/// dit.
fn surcouches(racine: &Path) -> R<BTreeMap<socle::mois::Annee, (R<droit::forme_bareme::Surcouche>, Lectures)>> {
    let mut out = BTreeMap::new();
    for p in socle::fichiers::entrees(&droit::contexte::BAREMES.dans(racine))?.into_iter().flatten() {
        let Some(an) = droit::contexte::annee_de_la_surcouche(&CheminRelatif::sous(racine, &p)?) else { continue };
        let lue = notee(racine, || {
            socle::fichiers::existe_lu(&p)?;
            socle::forme::lire_fichier(&p, "Le barème propre à la compagnie (config/baremes) porte une clé ou une valeur que le moteur ne sait pas lire : la corriger, ou le signaler au développeur.")
        })?;
        out.insert(an, lue);
    }
    Ok(out)
}

/// LA LECTURE DE `config/organismes.json`, la seule ; absent, il ne dit rien.
pub fn fichier_organismes(racine: &Path) -> R<FichierOrganismes> {
    let p = ORGANISMES.dans(racine);
    if !p.is_file() {
        return Ok(FichierOrganismes::default());
    }
    droit::fiche::lire_fichier(&p, ORGANISMES.texte())
}

/// LES ORGANISMES ET CONTRATS DE LA DSN a la date du contexte `ctx`, composes depuis les textes livres et la
/// configuration de cette date (convention, bareme, `config/organismes.json` pour ce que la compagnie a saisi) :
/// `droit::organismes::composer`. Ce qu'un texte donne entier vaut sans que la compagnie ait rien enregistre.
pub fn organismes(ctx: &Contexte) -> R<Organismes> {
    let (saisi, prises) = droit::organismes::saisis(ctx, &fichier_organismes(&ctx.racine)?)?;
    droit::organismes::composer(ctx, &saisi, prises, &BTreeMap::new(), None)
}
