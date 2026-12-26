//! L'AFFICHE D'UNE CARTE EN SAISIE : sa paie, gardee sur le disque avec son ETIQUETTE, l'empreinte de tout ce que son
//! calcul a lu. Tant que l'etiquette dit vrai, la paie se relit au lieu de se recalculer (`atelier/AGENTS.md`, « On ne
//! calcule que ce qu'on montre » : une affiche est juste tant qu'aucune de ses variables n'a change).
//!
//! UNE CARTE EN SAISIE SE CALCULE SEULE, avec les cartes validees de son mois (`seule`) : ce qui n'est pas valide n'existe
//! pas, une carte en saisie n'entre dans le calcul d'aucune autre (`engagements`, `duree::au_dela_des_maximums`,
//! `minima::compte_du_salarie`). Son etiquette dit donc tout ce qu'elle lit :
//! - la saisie qu'elle lit : elle-meme, les cartes validees de son mois, le taux du cachet du mois (`saisie`) ;
//! - ce que le contexte lui donne : la configuration de la compagnie, la fiche de son salarie, celle de son spectacle
//!   (`contexte`), et le moteur qui l'a calculee (`code`) ;
//! - l'age de son salarie, seule lecture du jour d'aujourd'hui dans un calcul (`solde::age`) ;
//! - chaque question que son calcul a posee a la porte de la compagnie (`VariablesDeLaCompagnie`), et l'empreinte de
//!   la reponse (`Note`). Tout ce qu'un calcul lit de ce que la compagnie a ecrit passe par elle : la noter, c'est
//!   noter tout ce qu'il a lu, sans liste a tenir a la main.
//!
//! Juger une etiquette, c'est reposer ses questions : des lectures, aucun calcul. Les gestes qui ecrivent refont les
//! affiches dont l'etiquette ne dit plus vrai (`refaire`, une marche) ; lire un mois ne fait que les lire (`poser`). Le
//! geste qui n'ecrit qu'une carte en saisie ne juge qu'elle (`se_juge`) : les autres ne la lisent pas.
//!
//! Chaque affiche a son fichier (`affiches/AAAA-MM/<empreinte de sa carte et de sa place>.json`) : le geste qui n'ecrit qu'une carte
//! ne refait que le sien. Ces fichiers ne sont pas une donnee de la compagnie : le moteur les tire d'elle et les refait.
//! Ce qui ne s'y lit pas (une autre forme, un autre moteur) n'est pas une affiche juste : la carte se calcule, et le
//! geste suivant qui ecrit la refait.

#[cfg(feature = "saisie")]
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};

#[cfg(feature = "saisie")]
use droit::contexte::Contexte;
use droit::contexte::IdSalarie;
#[cfg(feature = "saisie")]
use socle::echec::R;
use socle::fichiers::Empreinte;
use socle::mois::Mois;

#[cfg(feature = "saisie")]
use crate::calcul::Paie;
#[cfg(feature = "saisie")]
use crate::paie_ecrite::FormeDePaie;
use crate::saisie::{Carte, RangDansLeMois, VueDuMois};
#[cfg(feature = "saisie")]
use crate::variables::VariablesDeLaCompagnie;
#[cfg(feature = "saisie")]
use crate::Avis;

/// La forme du fichier d'une affiche : une autre ne se lit pas, sa carte se calcule.
#[cfg(feature = "saisie")]
const FORMAT: u64 = 5;

/// Le dossier des affiches, a la racine de la compagnie : hors des dossiers dont l'etat d'un mois prend l'empreinte, pour qu'ecrire une affiche ne perime aucun etat. Le moteur les tire de la compagnie : elles
/// ne montent pas sur le Drive (`compagnie::sauvegarde::ecarte`).
pub const DOSSIER: &str = "affiches";

/// UNE QUESTION QU'UN CALCUL POSE A LA PORTE DE SA COMPAGNIE (`VariablesDeLaCompagnie`), telle qu'elle se repose plus
/// tard (`VariablesDeLaCompagnie::reponse_a`) : une par lecture de la porte, avec ce qu'elle demande.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "snake_case", tag = "question")]
pub enum Question {
    VersementsDuMois { mois: Mois },
    ReprisesDuSalarie { mois: Mois, salarie: IdSalarie },
    ImporteQueContinue { carte: Carte },
    PremierEngagement { salarie: IdSalarie },
    MoisSaisis { courant: Mois },
    MensuelAvant { salarie: IdSalarie, mois: Mois },
    DebutDuService { carte: Carte },
    CdiALIssue { carte: Carte, fin: socle::date::Jour },
    CartesValidees { mois: Mois, salarie: IdSalarie },
    MoisValides { salarie: IdSalarie, jusqu_a: Mois },
    DebutsDesPaiesEcrites { mois: Mois, salarie: IdSalarie },
    DuMois { mois: Mois },
    EnSaisieAvant { mois: Mois, place: crate::stock::PlaceEcrite },
    SaisieDesRangs { mois: Mois, rangs: Vec<RangDansLeMois> },
    DuContrat { salarie: IdSalarie, numero: crate::numeros::NumeroContrat },
    /// `places` : la place de chaque carte de `data`, qui ne s'ecrit pas avec elle (`Carte::place`) et y designe sa paie ecrite.
    AvecLesPaiesEcrites { data: VueDuMois, places: Vec<Option<crate::stock::PlaceEcrite>> },
    PagesEcrites { salarie: IdSalarie, numero: crate::numeros::NumeroContrat },
    RappelsVersesAvant { salarie: IdSalarie, numero: crate::numeros::NumeroContrat, porteur: bool, r: Mois, verse: Mois },
    ImprevusDuSalarie { salarie: IdSalarie },
    ImprevusLus { salarie: IdSalarie },
    PasseDuMois { mois: Mois, salarie: IdSalarie },
    ApportsDuMois { mois: Mois, salarie: IdSalarie },
}

/// Une question et l'empreinte de la reponse que la porte lui a donnee.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Note {
    question: Question,
    reponse: Empreinte,
}

/// L'EMPREINTE D'UNE REPONSE, refus compris : celle de ce qu'elle dit, champ par champ (`Debug`). Deux reponses
/// differentes ont deux empreintes differentes ; deux reponses egales dont l'ordre d'une table changerait en ont deux
/// aussi, et la carte se recalcule une fois.
pub fn empreinte_de<T: std::fmt::Debug>(reponse: &T) -> Empreinte {
    use sha2::Digest;
    /// Le texte `Debug` hache au fil de son ecriture, sans etre garde : la meme empreinte que celle de ses octets.
    struct Hache(sha2::Sha256);
    impl std::fmt::Write for Hache {
        fn write_str(&mut self, s: &str) -> std::fmt::Result {
            self.0.update(s.as_bytes());
            Ok(())
        }
    }
    let mut h = Hache(sha2::Sha256::new());
    if std::fmt::write(&mut h, format_args!("{:?}", reponse)).is_err() {
        unreachable!("le texte Debug d'une réponse s'écrit toujours");
    }
    Empreinte::du_hachage(h.0)
}

/// LE CARNET D'UN CALCUL : ce que la porte a repondu pendant qu'il se faisait (`VariablesDeLaCompagnie::notant`). Une
/// question posee sous une validation en cours (une carte du mois calculee comme validee, dont les paies ne sont qu'en
/// memoire) se note par la reponse de la compagnie seule (`VariablesDeLaCompagnie::reponse_a`) : ce que la validation y
/// ajoute vient de cartes que l'etiquette tient deja (`Etiquette::saisie`). Une lecture qui ne se repose pas (un contrat
/// sans numero) le rend sans affiche : la carte se calculera a chaque fois.
#[derive(Clone)]
pub struct Carnet(Arc<Mutex<Tenu>>);

struct Tenu {
    notes: Vec<Note>,
    sous_validation: Vec<Question>,
    se_repose: bool,
}

impl Carnet {
    #[cfg(feature = "saisie")]
    pub(crate) fn neuf() -> Carnet {
        Carnet(Arc::new(Mutex::new(Tenu { notes: Vec::new(), sous_validation: Vec::new(), se_repose: true })))
    }

    /// Note la reponse `reponse` a `question`, lue sous la validation `validation`.
    pub(crate) fn noter<T: std::fmt::Debug>(&self, question: Option<Question>, reponse: &T, validation: &crate::etats::EnValidation) {
        let mut t = socle::memoire::tenu(&self.0);
        match question {
            Some(q) if validation.est_aucune() => {
                if !t.notes.iter().any(|n| n.question == q) {
                    t.notes.push(Note { question: q, reponse: empreinte_de(reponse) });
                }
            }
            Some(q) => {
                if !t.sous_validation.contains(&q) {
                    t.sous_validation.push(q);
                }
            }
            None => t.se_repose = false,
        }
    }

    #[cfg(feature = "saisie")]
    /// LES NOTES DU CARNET, si toutes se reposent : celles des questions posees sous une validation, par la reponse de
    /// la compagnie seule (`reponse_du_geste`).
    fn notes(&self, ctx: &Contexte, compagnie: &VariablesDeLaCompagnie) -> R<Option<Vec<Note>>> {
        let (mut notes, sous_validation) = {
            let t = socle::memoire::tenu(&self.0);
            if !t.se_repose {
                return Ok(None);
            }
            (t.notes.clone(), t.sous_validation.clone())
        };
        for question in sous_validation {
            if !notes.iter().any(|n| n.question == question) {
                let reponse = reponse_du_geste(ctx, compagnie, &question)?;
                notes.push(Note { question, reponse });
            }
        }
        Ok(Some(notes))
    }
}

/// CE QUE TOUTES LES ETIQUETTES D'UN GESTE PRENNENT DE MEME : le moteur (`code`, l'empreinte de ses sources) et la
/// configuration de la compagnie hors de ses fiches de salaries et de spectacles, que chaque etiquette prend une a une.
#[cfg(feature = "saisie")]
pub struct Commun {
    code: String,
    configuration: Empreinte,
}

/// Les fichiers de la configuration qu'aucun calcul de paie ne lit, ou qu'une etiquette prend fiche par fiche : les
/// fiches des salaries et des spectacles (`contexte`), les echeances cochees, les compteurs des numeros des documents.
#[cfg(feature = "saisie")]
const HORS_DU_CALCUL: [&str; 4] = ["salaries.json", "spectacles.json", "echeancier.json", "compteurs.json"];

#[cfg(feature = "saisie")]
impl Commun {
    /// Celui du moteur `code` sur la compagnie de `ctx` : le contenu de chaque fichier de sa configuration
    /// (`config/`, hors des sauvegardes, des fichiers caches et de `HORS_DU_CALCUL`), hache tel qu'il est ecrit : son
    /// nom, sa longueur et ses octets. UNE FOIS PAR GESTE (`disque::forme::une_fois_par_geste`) : chaque etiquette du geste
    /// le prend ; ce que le geste ecrit dans la configuration le defait.
    pub fn de(ctx: &Contexte, code: &str) -> R<Arc<Commun>> {
        let dossier = ctx.racine.join(socle::fichiers::CONFIG.texte());
        disque::forme::une_fois_par_geste(&dossier, || {
            let mut lus: Vec<(String, Vec<u8>)> = Vec::new();
            // Sans dossier de configuration, aucun fichier n'est lu : l'empreinte est celle d'une liste vide.
            let chemins = disque::fichiers::lister(&dossier)?;
            for chemin in chemins.iter().flatten() {
                // Un nom qui n'est pas de l'UTF-8 n'est pas un `.json` de la configuration.
                let Some(nom) = chemin.file_name().and_then(|n| n.to_str()) else { continue };
                if !chemin.is_file() || nom.starts_with('.') || !nom.ends_with(".json") || HORS_DU_CALCUL.contains(&nom) {
                    continue;
                }
                let octets = disque::fichiers::octets(chemin).map_err(|e| socle::echec::du_disque(chemin, &e))?;
                lus.push((nom.to_string(), octets));
            }
            lus.sort();
            let mut h = <sha2::Sha256 as sha2::Digest>::new();
            for (nom, octets) in &lus {
                for morceau in [nom.as_bytes(), &(nom.len() as u64).to_le_bytes(), &(octets.len() as u64).to_le_bytes(), octets] {
                    sha2::Digest::update(&mut h, morceau);
                }
            }
            Ok(Commun { code: code.to_string(), configuration: Empreinte::du_hachage(h) })
        })
    }
}

/// L'ETIQUETTE D'UNE AFFICHE : ce que son calcul a lu, en empreintes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Etiquette {
    code: String,
    saisie: Empreinte,
    contexte: Empreinte,
    age: Empreinte,
    notes: Vec<Note>,
}

/// LA CARTE DE RANG `j` DE `data` ENTRE-T-ELLE DANS LE CALCUL DE CELLE DE RANG `i` : elle-meme, ou une carte validee du
/// meme salarie. Une paie ne compte, des autres paies du mois, que celles de son salarie (`calcul::dfs_deja_deduite`, le
/// plafond et la retraite de l'annee, `minima::compte_du_salarie`) ; une carte en saisie n'entre dans aucune autre.
#[cfg(feature = "saisie")]
fn lue_par(data: &VueDuMois, i: usize, j: usize) -> bool {
    let salarie = data.engagements.get(i).map(|c| &c.salarie);
    j == i || data.engagements.get(j).is_some_and(|c| c.est_validee() && Some(&c.salarie) == salarie)
}

/// LA SAISIE QUE LA CARTE DE RANG `i` DE `data` LIT (`lue_par`) : elle et les cartes validees de son salarie, dans leur
/// ordre, et le taux du cachet du mois ; la place de la carte dans cette saisie.
#[cfg(feature = "saisie")]
pub(crate) fn seule(data: &VueDuMois, i: usize) -> (VueDuMois, usize) {
    let mut engagements = Vec::new();
    let mut place = 0;
    for (j, c) in data.engagements.iter().enumerate() {
        if j == i {
            place = engagements.len();
            engagements.push(c.clone());
        } else if lue_par(data, i, j) {
            engagements.push(c.clone());
        }
    }
    (VueDuMois { mois: data.mois, taux_cachet: data.taux_cachet.clone(), engagements }, place)
}

/// L'EMPREINTE DE LA SAISIE QUE LIT LA CARTE DE RANG `i` DE `data` (`seule`) : le mois, le taux du cachet du mois, et
/// chacune de ses cartes, dans leur ordre, par son empreinte et sa place ; `cartes` : au rang de chaque carte de `data`,
/// son empreinte. Chaque carte prend la sienne une fois par geste (`empreintes_des_cartes`), et non une
/// fois par carte qui la lit.
#[cfg(feature = "saisie")]
fn saisie_lue(data: &VueDuMois, i: usize, cartes: &EmpreintesDesCartes) -> Empreinte {
    let lues: Vec<(Empreinte, Option<crate::stock::PlaceEcrite>)> =
        data.engagements.iter().enumerate().filter(|(j, _)| lue_par(data, i, *j)).map(|(_, c)| (cartes.de(c), c.place)).collect();
    empreinte_de(&(data.mois, &data.taux_cachet, lues))
}

/// L'EMPREINTE DE CHAQUE CARTE telle qu'une affiche la garde (`sans_place`) : elle nomme le fichier de son affiche
/// (`chemin`) et entre dans les saisies qui la lisent (`saisie_lue`). Prise une fois par geste pour une meme carte
/// (`disque::forme::une_fois_par_geste`) : les lecteurs d'un geste (l'ecran, ce qui manque, l'affiche qui se refait)
/// lisent les memes cartes. La carte est sa propre cle : une carte changee n'y est pas encore.
#[cfg(feature = "saisie")]
#[derive(Default)]
struct EmpreintesDesCartes(Mutex<Vec<(Carte, Empreinte)>>);

#[cfg(feature = "saisie")]
impl EmpreintesDesCartes {
    fn de(&self, carte: &Carte) -> Empreinte {
        let sans = sans_place(carte);
        if let Some((_, e)) = socle::memoire::tenu(&self.0).iter().find(|(c, _)| *c == sans) {
            return e.clone();
        }
        let e = empreinte_de(&sans);
        socle::memoire::tenu(&self.0).push((sans, e.clone()));
        e
    }
}

#[cfg(feature = "saisie")]
fn empreintes_des_cartes(ctx: &Contexte) -> R<Arc<EmpreintesDesCartes>> {
    disque::forme::une_fois_par_geste(&ctx.racine, || Ok(EmpreintesDesCartes::default()))
}

/// L'etiquette de la carte `carte`, qui lit la saisie d'empreinte `saisie` (`saisie_lue`), sans ses notes.
#[cfg(feature = "saisie")]
fn etiquette_sans_notes(ctx: &Contexte, commun: &Commun, saisie: &Empreinte, carte: &Carte) -> Etiquette {
    let fiche = carte.salarie.as_ref().map(|s| ctx.lu.salaries.fiches.get(s));
    let spectacle = carte.spectacle.as_ref().map(|s| ctx.lu.spectacles.fiches.get(s));
    Etiquette {
        code: commun.code.clone(),
        saisie: saisie.clone(),
        contexte: empreinte_de(&(&commun.configuration, fiche, spectacle)),
        age: empreinte_de(&crate::solde::age(ctx, carte)),
        notes: Vec::new(),
    }
}

#[cfg(feature = "saisie")]
impl Etiquette {
    /// Dit-elle vrai pour la carte `carte`, qui lit la saisie d'empreinte `saisie`, au contexte `ctx` : ses empreintes
    /// sont-elles celles d'aujourd'hui, et la porte `compagnie` rend-elle a chacune de ses questions la reponse notee ?
    fn dit_vrai(&self, ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, commun: &Commun, saisie: &Empreinte, carte: &Carte) -> bool {
        if &self.saisie != saisie {
            return false;
        }
        let sans = etiquette_sans_notes(ctx, commun, saisie, carte);
        sans.code == self.code && sans.saisie == self.saisie && sans.contexte == self.contexte && sans.age == self.age && self.notes.iter().all(|n| reponse_du_geste(ctx, compagnie, &n.question).is_ok_and(|r| r == n.reponse))
    }
}

/// Les reponses que la porte a deja donnees pendant le geste, par question (`reponse_du_geste`).
#[cfg(feature = "saisie")]
#[derive(Default)]
struct ReponsesDuGeste(Mutex<Vec<(Question, Empreinte)>>);

/// LA REPONSE DE LA PORTE `compagnie` A `question`, UNE FOIS PAR GESTE (`disque::forme::une_fois_par_geste`) : les cartes
/// d'un mois posent pour la plupart les memes questions (le mois, son salarie) ; ce que le geste ecrit sous la compagnie
/// les defait.
#[cfg(feature = "saisie")]
fn reponse_du_geste(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, question: &Question) -> R<Empreinte> {
    let deja = disque::forme::une_fois_par_geste(&ctx.racine, || Ok(ReponsesDuGeste::default()))?;
    if let Some((_, r)) = socle::memoire::tenu(&deja.0).iter().find(|(q, _)| q == question) {
        return Ok(r.clone());
    }
    let r = compagnie.reponse_a(ctx, question);
    socle::memoire::tenu(&deja.0).push((question.clone(), r.clone()));
    Ok(r)
}

/// UNE AFFICHE : la carte, son etiquette, et ce que son calcul a rendu (`RenduDeLAffiche`).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg(feature = "saisie")]
struct Affiche {
    carte: Carte,
    etiquette: Etiquette,
    rendu: RenduDeLAffiche,
}

/// CE QUE LE CALCUL D'UNE CARTE A RENDU, tel que l'affiche le garde : sa paie, ou son refus, que l'ecran montre sur la
/// carte et dans ce qui lui manque (`crate::paies::RefusDuChapitre`, la forme ecrite d'un refus).
///
/// L'affiche d'une carte en saisie : `affiches/AAAA-MM/<empreinte>.json`) : ce que son calcul a rendu, sa paie
/// (`PaieAffichee`) ou son refus (`RefusDuChapitre`, la case à remplir comprise), et l'étiquette de ce qu'il a lu, qui
/// dit si elle est encore vraie ; refaite par le geste qui écrit, lue telle quelle par la lecture du mois.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg(feature = "saisie")]
enum RenduDeLAffiche {
    Paie(PaieAffichee),
    Refus(crate::paies::RefusDuChapitre),
}

/// LA PAIE D'UNE AFFICHE : sous sa forme ecrite (`relire::ecrire`), son prelevement a la source, et ce que le calcul a pose
/// pour l'ecran sur ses lignes de frais (`ligne::Marques`), que la forme ecrite ne garde pas.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg(feature = "saisie")]
struct PaieAffichee {
    paie: FormeDePaie<Avis>,
    pas: Option<droit::pas::Versement>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    marques: Vec<MarquesDUneLigne>,
}

/// LES MARQUES DE LA LIGNE DE RANG `ligne` parmi celles de l'engagement de la paie.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg(feature = "saisie")]
struct MarquesDUneLigne {
    ligne: usize,
    marques: crate::ligne::Marques,
}

#[cfg(feature = "saisie")]
impl Affiche {
    /// L'affiche est-elle celle de `carte` ? Sa place dans le fichier du mois ne s'ecrit pas (`Carte::place`) : elle ne
    /// compte pas ; la place de la carte entre dans l'etiquette (`Etiquette::saisie`).
    fn est_de(&self, carte: &Carte) -> bool {
        self.carte == sans_place(carte)
    }
}

/// `carte` telle qu'une affiche la garde : sans sa place dans le fichier du mois, qui ne s'ecrit pas.
#[cfg(feature = "saisie")]
fn sans_place(carte: &Carte) -> Carte {
    Carte { place: None, ..carte.clone() }
}

/// LE FICHIER D'UNE AFFICHE.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg(feature = "saisie")]
struct FichierDAffiche {
    format: u64,
    affiche: Affiche,
}

/// Le dossier des affiches de `mois`.
#[cfg(feature = "saisie")]
fn dossier(racine: &Path, mois: Mois) -> PathBuf {
    racine.join(DOSSIER).join(mois.to_string())
}

/// LE FICHIER DE L'AFFICHE D'UNE CARTE, dans le dossier de son mois : nomme par l'empreinte de la carte telle qu'une
/// affiche la garde (`EmpreintesDesCartes`) et par sa place dans le mois, que son etiquette lit (`saisie_lue`) : deux
/// cartes pareilles (une copie qu'on n'a pas encore changee) ont chacune la sienne. Une frappe ne refait que le sien.
#[cfg(feature = "saisie")]
fn chemin(racine: &Path, mois: Mois, cartes: &EmpreintesDesCartes, carte: &Carte) -> PathBuf {
    dossier(racine, mois).join(format!("{}.json", empreinte_de(&(cartes.de(carte), carte.place)).courte()))
}

/// L'affiche de `carte` (`chemin`), lue une fois par contenu (`disque::forme::partagee`) ; aucune quand son fichier n'est
/// pas la, ne se lit pas en sa forme, ou garde une autre carte (module).
#[cfg(feature = "saisie")]
fn lue(racine: &Path, mois: Mois, cartes: &EmpreintesDesCartes, carte: &Carte) -> Option<Arc<FichierDAffiche>> {
    match disque::forme::partagee::<FichierDAffiche>(&chemin(racine, mois, cartes, carte), "affiche") {
        Ok(Some(f)) if f.format == FORMAT && f.affiche.est_de(carte) => Some(f),
        _ => None,
    }
}

/// LA SEULE CARTE QU'UN GESTE A ECRITE, au rang `ecrite` de la saisie : elle se juge, ou se calcule ; les affiches des autres
/// cartes se lisent sans se juger. Ce qui n'est pas valide n'existe pas : la saisie d'une carte n'entre dans le calcul
/// d'aucune autre (module), et le geste n'a rien ecrit d'autre. `None` : chaque affiche se juge (une lecture du mois, le
/// fond), ce qui voit aussi ce qui s'est ecrit hors du geste.
#[cfg(feature = "saisie")]
fn se_juge(ecrite: Option<usize>, i: usize) -> bool {
    ecrite.is_none_or(|e| e == i)
}

/// LA PAIE QUE L'AFFICHE GARDE (`a`), relue sur la carte de rang `i` de `data` (`relire::paies`).
#[cfg(feature = "saisie")]
fn paie_de(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, data: &VueDuMois, i: RangDansLeMois, a: &PaieAffichee) -> R<Paie> {
    let une = crate::relire::saisie_d_un_engagement(data, i)?;
    let mut paie = crate::relire::paies(ctx, compagnie, &une, &[&a.paie])?.pop().ok_or_else(|| socle::echec::paie_illisible("paie"))?;
    paie.ecrire().pas = a.pas.clone();
    for m in &a.marques {
        let f = paie.ecrire().engagement.lignes.get_mut(m.ligne).and_then(crate::ligne::LignePaie::frais_mut).ok_or_else(|| socle::echec::paie_illisible("marques"))?;
        f.marques = m.marques.clone();
    }
    Ok(paie)
}

/// LES PAIES QUE LES AFFICHES DE `data` DONNENT : au rang de chaque carte en saisie dont une affiche dit vrai, sa paie,
/// posee dans `paies` (les cartes validees y ont deja la leur) ; rendu, au rang de chacune dont l'affiche dit vrai un
/// refus, ce refus. `ecrite` : la seule carte que le geste a ecrite (`se_juge`), qui n'y est pas posee. Rien ne se
/// calcule ni ne s'ecrit.
#[cfg(feature = "saisie")]
pub fn poser(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, commun: &Commun, data: &VueDuMois, ecrite: Option<usize>, paies: &mut [Option<Paie>]) -> R<Vec<Option<socle::echec::Echec>>> {
    let mut refus = vec![None; paies.len()];
    let cartes = empreintes_des_cartes(ctx)?;
    for (i, (rang, carte)) in RangDansLeMois::de_chacun(&data.engagements).enumerate() {
        // La carte que le geste a ecrite a refait son affiche du calcul du geste (`refaire`, `la_carte_seule`) : elle le
        // relit, sans se juger de nouveau.
        if carte.est_validee() || paies.get(i).is_some_and(Option::is_some) || ecrite == Some(i) {
            continue;
        }
        let Some(f) = lue(&ctx.racine, data.mois, &cartes, carte) else { continue };
        if se_juge(ecrite, i) && !f.affiche.etiquette.dit_vrai(ctx, compagnie, commun, &saisie_lue(data, i, &cartes), carte) {
            continue;
        }
        match (&f.affiche.rendu, paies.get_mut(i), refus.get_mut(i)) {
            (RenduDeLAffiche::Paie(a), Some(place), _) => *place = Some(paie_de(ctx, compagnie, data, rang, a)?),
            (RenduDeLAffiche::Refus(r), _, Some(place)) => *place = Some(r.echec()),
            _ => {}
        }
    }
    Ok(refus)
}

/// AU RANG DE CHAQUE CARTE DE `data` EN SAISIE DONT UNE AFFICHE DIT VRAI, ce que son calcul seul avec les cartes validees
/// du mois a rendu : une paie (`Ok`, rien ne lui manque) ou son refus ; `None` aux autres rangs. Rien ne se calcule ni ne
/// se relit.
#[cfg(feature = "saisie")]
pub fn affichees(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, commun: &Commun, data: &VueDuMois) -> R<Vec<Option<R<()>>>> {
    let cartes = empreintes_des_cartes(ctx)?;
    Ok((0..data.engagements.len()).map(|i| rendu_affiche(ctx, compagnie, commun, data, &cartes, i)).collect())
}

/// `affichees`, pour la seule carte de rang `i` de `data` : les autres ne se lisent pas.
#[cfg(feature = "saisie")]
pub fn affichee(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, commun: &Commun, data: &VueDuMois, i: usize) -> R<Option<R<()>>> {
    let cartes = empreintes_des_cartes(ctx)?;
    Ok(rendu_affiche(ctx, compagnie, commun, data, &cartes, i))
}

/// Ce que l'affiche de la carte en saisie de rang `i` de `data` dit, si elle dit vrai.
#[cfg(feature = "saisie")]
fn rendu_affiche(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, commun: &Commun, data: &VueDuMois, cartes: &EmpreintesDesCartes, i: usize) -> Option<R<()>> {
    let carte = data.engagements.get(i)?;
    let f = lue(&ctx.racine, data.mois, cartes, carte).filter(|f| !carte.est_validee() && f.affiche.etiquette.dit_vrai(ctx, compagnie, commun, &saisie_lue(data, i, cartes), carte))?;
    Some(match &f.affiche.rendu {
        RenduDeLAffiche::Paie(_) => Ok(()),
        RenduDeLAffiche::Refus(r) => Err(r.echec()),
    })
}

/// UNE CARTE EN SAISIE CALCULEE SEULE (`seule`) : sa paie ou son refus, et ce que son calcul a lu de la porte (`notes` ;
/// `None` : une lecture ne se repose pas).
#[cfg(feature = "saisie")]
pub struct CarteSeule {
    pub paie: R<Paie>,
    notes: Option<Vec<Note>>,
}

/// Les cartes que le geste a calculees seules, par leur cle (`la_carte_seule`).
#[cfg(feature = "saisie")]
#[derive(Default)]
struct SeulesDuGeste(Mutex<std::collections::HashMap<String, Arc<CarteSeule>>>);

/// LA CARTE EN SAISIE DE RANG `i` DE `data`, CALCULEE SEULE avec les cartes validees du mois (`seule`), sous une porte qui
/// note ce qu'elle lit : `relues`, au rang de chaque carte validee de `data`, sa paie ecrite relue. UNE FOIS PAR GESTE
/// (`disque::forme::une_fois_par_geste`) : l'affiche qui se refait, la paie que l'ecran montre et ce qui manque a la carte
/// lisent ce meme calcul. Sa cle : la carte et les cartes validees de son mois, les rangs dont la paie est relue (le
/// geste les relit telles qu'elles sont ecrites) et ce que le contexte du mois prend au calcul.
#[cfg(feature = "saisie")]
pub fn la_carte_seule(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, data: &VueDuMois, i: usize, relues: &[Option<Paie>]) -> R<Arc<CarteSeule>> {
    let (lue, place) = seule(data, i);
    let rangs: Vec<usize> = (0..data.engagements.len()).filter(|j| lue_par(data, i, *j)).collect();
    let relues_lue: Vec<Option<Paie>> = rangs.iter().map(|j| if *j == i { None } else { relues.get(*j).cloned().flatten() }).collect();
    let au_mois = ctx.du_mois(data.mois)?;
    let saisie = saisie_lue(data, i, &*empreintes_des_cartes(ctx)?);
    let cle = format!("{:?}", empreinte_de(&(&saisie, relues_lue.iter().map(Option::is_some).collect::<Vec<_>>(), au_mois.ce_que_prend_un_calcul())));
    let geste = disque::forme::une_fois_par_geste(&ctx.racine, || Ok(SeulesDuGeste::default()))?;
    if let Some(s) = socle::memoire::tenu(&geste.0).get(&cle) {
        return Ok(s.clone());
    }
    let (porte, carnet) = compagnie.notant();
    let paie = crate::paies_de_la_saisie(ctx, &porte, &lue, &relues_lue).and_then(|s| s.paies.into_iter().nth(place).ok_or_else(|| socle::echec::refus("le calcul de la carte n'a pas sa paie")));
    let s = Arc::new(CarteSeule { paie, notes: carnet.notes(ctx, compagnie)? });
    let gardee = socle::memoire::tenu(&geste.0).entry(cle).or_insert(s).clone();
    Ok(gardee)
}

/// LES AFFICHES DE `data`, REFAITES CELLES QUI NE DISENT PLUS VRAI : une marche (un geste qui ecrit). Chaque carte en
/// saisie qui se juge (`se_juge`) et dont l'affiche ne dit plus vrai se calcule seule (`la_carte_seule`), sous une porte
/// qui note ce qu'elle lit, et son fichier se refait ; `relues` : au rang de chaque carte validee, sa paie ecrite relue.
/// Une carte qui refuse, ou dont une lecture ne se repose pas, n'a pas d'affiche. `ecrite` : la seule carte que le geste
/// a ecrite, dont seul le fichier se refait ; `None` : le dossier du mois ne garde ensuite que les affiches de sa
/// saisie (`ranger`).
#[cfg(feature = "saisie")]
pub fn refaire(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, commun: &Commun, data: &VueDuMois, ecrite: Option<usize>, relues: &[Option<Paie>]) -> R<()> {
    let cartes = empreintes_des_cartes(ctx)?;
    let mut gardees = Vec::new();
    for (i, carte) in data.engagements.iter().enumerate() {
        if carte.est_validee() || !se_juge(ecrite, i) {
            continue;
        }
        let p = chemin(&ctx.racine, data.mois, &cartes, carte);
        let saisie = saisie_lue(data, i, &cartes);
        if lue(&ctx.racine, data.mois, &cartes, carte).is_some_and(|f| f.affiche.etiquette.dit_vrai(ctx, compagnie, commun, &saisie, carte)) {
            gardees.push(p);
            continue;
        }
        // Une carte qui ne se calcule pas seule n'a pas d'affiche : la lecture la calcule et dit son refus, sur elle seule ;
        // les autres cartes se refont.
        let s = match la_carte_seule(ctx, compagnie, data, i, relues) {
            Ok(s) => s,
            Err(e) if e.vient_du_disque() => return Err(e),
            Err(_) => {
                disque::fichiers::effacer(&p)?;
                continue;
            }
        };
        // Ce que la carte n'a pas su noter de ses questions, ou un refus qui ne s'ecrit pas (le disque, une forme a part
        // inconnue de `RefusDuChapitre`) : pas d'affiche, la lecture recalcule la carte et dit ce refus.
        let Some(notes) = s.notes.clone() else {
            disque::fichiers::effacer(&p)?;
            continue;
        };
        let rendu = match &s.paie {
            Ok(paie) => {
                let marques = paie.engagement.lignes.iter().enumerate().filter_map(|(ligne, l)| l.marques().filter(|m| **m != crate::ligne::Marques::default()).map(|m| MarquesDUneLigne { ligne, marques: m.clone() })).collect();
                RenduDeLAffiche::Paie(PaieAffichee { paie: crate::relire::ecrire(paie)?, pas: paie.pas.clone(), marques })
            }
            Err(m) if m.vient_du_disque() => {
                disque::fichiers::effacer(&p)?;
                continue;
            }
            Err(m) => match crate::paies::RefusDuChapitre::de(m.clone(), ctx.aujourdhui) {
                Ok(r) => RenduDeLAffiche::Refus(r),
                Err(_) => {
                    disque::fichiers::effacer(&p)?;
                    continue;
                }
            },
        };
        let etiquette = Etiquette { notes, ..etiquette_sans_notes(ctx, commun, &saisie, carte) };
        let affiche = Affiche { carte: sans_place(carte), etiquette, rendu };
        disque::ecriture::ecrire_forme(&p, Arc::new(FichierDAffiche { format: FORMAT, affiche }), 2)?;
        gardees.push(p);
    }
    if ecrite.is_none() {
        ranger(&ctx.racine, data.mois, &gardees)?;
    }
    Ok(())
}

/// LE DOSSIER DES AFFICHES DE `mois` NE GARDE QUE `gardees`, celles de sa saisie : les autres sont celles de cartes qui ne
/// sont plus (une frappe change le nom du fichier de sa carte, `chemin`), ou d'une autre forme (`affiches/AAAA-MM.json`,
/// le fichier d'un mois entier).
#[cfg(feature = "saisie")]
fn ranger(racine: &Path, mois: Mois, gardees: &[PathBuf]) -> R<()> {
    disque::fichiers::effacer(&racine.join(DOSSIER).join(format!("{}.json", mois)))?;
    let d = dossier(racine, mois);
    if gardees.is_empty() {
        return disque::fichiers::effacer(&d);
    }
    // Un dossier qui n'est pas la n'a rien a effacer.
    let Some(entrees) = disque::fichiers::entrees(&d)? else {
        return Ok(());
    };
    for p in entrees {
        if !gardees.contains(&p) {
            disque::fichiers::effacer(&p)?;
        }
    }
    Ok(())
}
