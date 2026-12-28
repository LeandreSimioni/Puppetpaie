//! LES MODELES DE CONTRAT DE LA COMPAGNIE : ce que Configuration › Modeles de contrat montre et fait, et le modele que
//! chaque contrat suit.
//!
//! Chaque nature de contrat a son MODELE DE BASE, livre (`contrat_ecrit` de `contrats-base.json`, dans
//! `donnees/modeles/`) : un contrat et son avenant, qui suivent les mises a jour du logiciel et ne se modifient pas. La
//! compagnie en copie des MODELES SPECIAUX : chacun un nom, son contrat et son avenant, et pour chacun le texte de la
//! base dont il part (le logiciel dit ce qui a change dans la base depuis) ; ils sont ranges avec elle
//! (`gabarits/contrats/modeles.json`, la forme `ModelesDeContrat`). Elle choisit le modele par defaut de chaque nature
//! (la base sinon) ; un engagement en choisit un sous « Avance » (sa case `modele_contrat`, le defaut sinon).
//!
//! UN SPECIAL EST UNE FICHE, comme un salarie ou un spectacle : elle s'ouvre (`modele-contrat`), se remplit (son nom, par
//! defaut ou non, les paragraphes de son contrat et de son avenant) et s'enregistre d'un geste (`ecrire-modele-contrat`),
//! s'archive et se desarchive (`archiver-modele-contrat`), se supprime. Le texte enregistre se verifie
//! (`documents::contrat_ecrit::manques`, `manques_de_l_avenant`) : s'il laissait le modele faux, il est refuse, rien n'est
//! ecrit, et la phrase dit quelle donnee manque. La base se lit de meme, sans se modifier.
//!
//! LE CONTRAT PARTI GARDE SON TEXTE, et celui de son avenant : au depart, les deux se figent sous une empreinte
//! (`gabarits/contrats/partis/<empreinte>.modele` et `.avenant.modele`, `figer`), que la ligne du journal note
//! (`ContratParti::modele`) ; refaire ce contrat, ou lui faire un avenant, relit ces textes-la (`du_contrat_parti`).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::catalogue::Route;
use crate::catalogue::{Acte, Affiche, Ecran, Fiche, Forme, Place};
use crate::fiches::{CaseDeLaFiche, PartieDeLaFiche};
use crate::ouverture::liste_des_fiches::{a_plat, ListeDemandee, RECHERCHER};
use crate::ouverture::Choix;
use droit::fiche::ValeurDeCase;
use crate::declaration::{case, charge, cle, dit, ChargeDuType, Legende, ParSaForme, ValeurDeLaCharge};
use crate::enveloppe::{en_json, Charge, Dite, Phrase, Porte, Rendu};
use crate::ecran::{AInserer, ApresLeGeste, Archives, Bouton, CeQueLeRangOuvre, EcranRendu, EnregistrerLEcran, RangDeLEcran, RangDuGeste};
use crate::imprevus::{GesteDeRoute, IconeDuGeste};
use crate::Encart;
use documents::contrat_ecrit::{champs_des_modeles, ChampDeModele, ModeleDuContrat};
use documents::marqueurs::ModeleLu;
use droit::contexte::{Contexte, IdSalarie};
use droit::natures::{Nature, NatureDeContrat};
use engagement::calcul::Paie;
use engagement::carte::IdDeModele;
use socle::date::Jour;
use socle::echec::{erreur, Classe, Echec, R};
use socle::ecran::{EtatDEcran, Pastille};
use socle::fichiers::{Empreinte, EmpreinteCourte};
use socle::mois::Mois;

const NATURE: Legende = dit("Nature du contrat", "la nature du contrat : cddu_spectacle, cdd, cdi…");
const ID: Legende = dit("Modèle", "l'id d'un modèle spécial (celui que son rang de modeles-contrat ouvre)");
const ID_OU_BASE: Legende = dit("Modèle", "l'id d'un modèle spécial ; absent ou null : le modèle de base de la nature");
const PARTIE: Legende = dit("Partie", "le contrat du modèle, ou son avenant");
const NOM: Legende = dit("Nom", "le nom du modèle");
const PARAGRAPHES: &str = "tous ses paragraphes, tels que modele-contrat les rend : [{titre, texte}, …] ; une ligne est un alinéa, \
    {{son.champ}} une donnée qui se remplit, « [si son.champ] » en tête de ligne sa condition (parmi a_inserer) ; \
    absent : inchangé";

/// Ce que la ligne d'un modele special dit quand une base dont il est copie a change depuis (une mise a jour).
const BASE_CHANGEE: &str = "Le modèle de base a changé depuis la copie.";

/// Ou se voit la liste des modeles : la lecture qui rend l'ecran de sa place, sous « Avance ».
const RENDU: Ecran = Ecran::RenduAvance(Place::Configuration(droit::page::PageDeLaConfiguration::ModelesContrat));
/// Ou se voit la fiche d'un modele : une lecture qui nourrit l'ecran de sa place (son rang de la liste l'ouvre) ; la place est
/// deja sous « Avance », ses gestes se voient sur elle.
const PIECE: Ecran = Ecran::Piece(Place::Configuration(droit::page::PageDeLaConfiguration::ModelesContrat));
/// Ou se voient ses gestes : les deux lectures les rendent.
const GESTE: Ecran = Ecran::Geste(Place::Configuration(droit::page::PageDeLaConfiguration::ModelesContrat));

/// Une fiche de ce module.
const fn fiche(route: Route, geste: &'static str, charge: &'static ChargeDuType, exemple: &'static str, rend: &'static str, acte: Acte, ecran: Ecran) -> Fiche {
    Fiche { route, geste, charge, exemple, rend, acte, phrase: 0, ecran }
}

/// Ce que rend un geste qui ecrit les modeles.
const REND_FAIT: &str = "phrase, page_ensuite (relire : la liste des modèles, modeles-contrat), modele (celui qui vient de s'écrire : ce qui rouvre sa fiche ; supprimé, aucun)";

/// Les routes de ce module, et leurs fiches, dans l'ordre ou leurs exemples se jouent : `ecrire-modele-contrat` fait
/// `m1`, que les suivants lisent, archivent, et que le dernier supprime.
pub const ROUTES: &[Fiche] = &[
    fiche(
        Route::ModelesContrat,
        "Lister les modèles de contrat, la base et les spéciaux, ou ceux qu'on cherche.",
        &ListeDemandee::CHARGE,
        r#"{"chercher":null,"archives":true}"#,
        "un écran : un rang par modèle (nature, par défaut ou incomplet, l'ouvrir, l'archiver), en créer un, \
            chercher, archives",
        Acte::Lit,
        RENDU,
    ),
    fiche(
        Route::EcrireModeleContrat,
        "Écrire un modèle spécial, ou en faire un neuf de la base : nom, défaut, texte.",
        &ChargeEcrire::CHARGE,
        r#"{"nature":"cddu_spectacle","id":null,"nom":"Tournée","defaut":true,"contrat":null,"avenant":null}"#,
        "phrase, page_ensuite (relire : la liste des modèles, modeles-contrat), modele (la charge qui l'ouvre, route modele-contrat : sa nature et son id)",
        Acte::Ecrit,
        GESTE,
    ),
    fiche(
        Route::ModeleContrat,
        "Lire un modèle, son contrat et son avenant ; un spécial s'y remplit.",
        &ChargeLire::CHARGE,
        r#"{"nature":"cddu_spectacle","id":"m1","neuf":null}"#,
        "un écran : l'aperçu PDF, ce qui manque, ce qui a changé dans la base ; un modèle de la compagnie : cases \
            (nom, par défaut, contrat et avenant en paragraphes, a_inserer : ce qui s'y insère) et enregistrer ; \
            celui de base se lit seulement",
        Acte::Lit,
        PIECE,
    ),
    fiche(
        Route::ApercuModeleContrat,
        "Faire le PDF d'un modèle de contrat ou d'avenant, rempli ou à trous.",
        &ChargeApercu::CHARGE,
        r#"{"nature":"cddu_spectacle","id":"m1","partie":"avenant","engagement":null}"#,
        "phrase, page_ensuite (garder : l'écran reste), a_regarder (le PDF de l'aperçu, son chemin relatif à la compagnie, qui s'ouvre)",
        Acte::Lit,
        GESTE,
    ),
    fiche(Route::ArchiverModeleContrat, "Archiver un modèle spécial, ou le désarchiver.", &ChargeArchiver::CHARGE, r#"{"id":"m1","archive":true}"#, REND_FAIT, Acte::Ecrit, GESTE),
    fiche(
        Route::SupprimerModeleContrat,
        "Supprimer un modèle spécial ; ses engagements suivent le défaut.",
        &ChargeId::CHARGE,
        r#"{"id":"m1"}"#,
        "phrase (elle nomme les engagements qui l'avaient choisi), page_ensuite (relire : la liste des modèles, modeles-contrat)",
        Acte::Ecrit,
        GESTE,
    ),
];

/// Une route de ce module, branchee sur l'enveloppe.
pub fn route(porte: &Porte, charge: &Charge) -> R<Rendu> {
    let ctx = porte.ctx;
    match porte.route {
        Route::ModelesContrat => en_json(modeles(ctx, charge.lire()?)?),
        Route::EcrireModeleContrat => en_json(ecrire_modele(ctx, charge.lire()?)?),
        Route::ModeleContrat => en_json(lire(ctx, charge.lire()?)?),
        Route::ApercuModeleContrat => en_json(apercu(ctx, charge.lire()?)?),
        Route::ArchiverModeleContrat => en_json(archiver(ctx, charge.lire()?)?),
        Route::SupprimerModeleContrat => en_json(supprimer(ctx, charge.lire()?)?),
        autre => Err(super::enveloppe::route_inconnue(autre.nom())),
    }
}

// ------------------------------------------------------------------ la forme

/// LES MODELES DE CONTRAT DE LA COMPAGNIE (`gabarits/contrats/modeles.json`) : ses modeles speciaux, dans l'ordre ou
/// elle les a faits ; le modele par defaut de chaque nature qui n'est pas sa base (nature -> id d'un special) ; les ids
/// des speciaux qu'elle a supprimes : un id ne sert qu'une fois, et l'engagement qui en nomme un suit le defaut de sa
/// nature (`du_contrat`) ; et ceux qu'elle a archives : ils ne s'offrent plus, et l'engagement qui en nomme un le garde.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ModelesDeContrat {
    speciaux: Vec<Special>,
    defauts: BTreeMap<NatureDeContrat, IdDeModele>,
    supprimes: Vec<IdDeModele>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    archives: Vec<IdDeModele>,
}

/// UN MODELE SPECIAL : son id (celui que l'engagement et le defaut nomment), son nom, sa nature, son contrat et son
/// avenant.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Special {
    id: IdDeModele,
    nom: String,
    nature: NatureDeContrat,
    contrat: Texte,
    avenant: Texte,
}

/// Le texte d'une partie d'un special, et celui de la base dont elle a ete copiee (ce qui a change dans la base depuis
/// se dit en le comparant a celle du jour).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Texte {
    base: String,
    texte: String,
}

/// Une partie d'un modele : le contrat, ou son avenant.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Partie {
    Contrat,
    Avenant,
}

impl socle::liste::ListeFermee for Partie {
    const TOUTES: &'static [Partie] = &[Partie::Contrat, Partie::Avenant];

    fn code(&self) -> R<String> {
        socle::liste::code_ecrit(self)
    }

    fn libelle(&self) -> R<&'static str> {
        Ok(self.bouton().texte())
    }
}

impl Partie {
    /// Le nom de la partie (une constante : un texte fautif ne compile pas).
    const fn bouton(self) -> Affiche {
        match self {
            Partie::Contrat => const { Affiche::new("Contrat") },
            Partie::Avenant => const { Affiche::new("Avenant") },
        }
    }

    /// La case de `ecrire-modele-contrat` ou s'ecrivent ses paragraphes.
    const fn case(self) -> &'static str {
        match self {
            Partie::Contrat => cle!(ChargeEcrire, contrat),
            Partie::Avenant => cle!(ChargeEcrire, avenant),
        }
    }
}

impl Special {
    fn partie(&self, p: Partie) -> &Texte {
        match p {
            Partie::Contrat => &self.contrat,
            Partie::Avenant => &self.avenant,
        }
    }

    fn partie_mut(&mut self, p: Partie) -> &mut Texte {
        match p {
            Partie::Contrat => &mut self.contrat,
            Partie::Avenant => &mut self.avenant,
        }
    }

    fn nom_dit(&self) -> String {
        format!("Le modèle « {} »", self.nom)
    }
}

fn dossier(ctx: &Contexte) -> PathBuf {
    ctx.gabarits().join("contrats")
}

fn disque(chemin: &Path, e: std::io::Error) -> Echec {
    socle::echec::du_disque(&chemin, &e).reclasser(Classe::Disque)
}

fn lire_texte(chemin: &Path) -> R<String> {
    disque::fichiers::texte(chemin).map_err(|e| disque(chemin, e))
}

/// Les modeles de la compagnie ; aucun fichier : elle n'en a fait aucun.
fn lus(ctx: &Contexte) -> R<ModelesDeContrat> {
    let chemin = dossier(ctx).join("modeles.json");
    if !chemin.is_file() {
        return Ok(ModelesDeContrat::default());
    }
    disque::forme::lire_fichier(&chemin, "les modèles de contrat de la compagnie").map_err(|m| m.reclasser(Classe::Illisible))
}

fn ecrire(ctx: &Contexte, m: &ModelesDeContrat) -> R<()> {
    let d = dossier(ctx);
    std::fs::create_dir_all(&d).map_err(|e| disque(&d, e))?;
    let (chemin, tmp) = (d.join("modeles.json"), d.join("modeles.json.tmp"));
    std::fs::write(&tmp, socle::ecriture::json_indente(m, 1)).map_err(|e| disque(&tmp, e))?;
    std::fs::rename(&tmp, &chemin).map_err(|e| disque(&chemin, e))
}

fn refus(m: impl Into<String>) -> Echec {
    erreur(Classe::Refuse, m)
}

/// Le texte livre d'une partie du modele de base de cette nature.
fn texte_de_base(nat: &Nature, partie: Partie) -> R<String> {
    let nom = match partie {
        Partie::Contrat => nat.modele_contrat(),
        Partie::Avenant => nat.modele_avenant(),
    };
    let nom = nom.ok_or_else(|| refus(socle::mots!("La nature {} n'a pas de contrat écrit.", nat.libelle)))?;
    lire_texte(&disque::fichiers::dossier_du_code().join("modeles").join(nom))
}

fn nom_de_base(nat: &Nature) -> String {
    format!("Le modèle de base du {}", nat.nom_du_contrat())
}

/// Ce qui manque a une partie d'un modele de cette nature (le verificateur de sa partie).
fn manques(nat: &Nature, partie: Partie, texte: &str) -> R<Vec<String>> {
    match partie {
        Partie::Contrat => documents::contrat_ecrit::manques(nat, texte, None).map_err(|m| m.reclasser(Classe::Illisible)),
        Partie::Avenant => Ok(documents::contrat_ecrit::manques_de_l_avenant(texte)),
    }
}

/// Un modele lu pour un contrat, et son avenant ; un texte qui ne se lit pas est un refus.
fn modele_lu(nom: String, base: bool, contrat: &str, avenant: &str) -> R<ModeleDuContrat> {
    let lire = |t: &str| ModeleLu::lire(t, &nom).map_err(|m| m.reclasser(Classe::ModeleIncomplet));
    Ok(ModeleDuContrat { lu: lire(contrat)?, avenant: lire(avenant)?, nom, base })
}

fn aucun(id: &IdDeModele) -> Echec {
    IdDeModele::aucun(id)
}

/// Le special que nomme `id` (l'id d'une charge, ou celui d'un defaut).
fn special<'a>(m: &'a ModelesDeContrat, id: &IdDeModele) -> R<&'a Special> {
    m.speciaux.iter().find(|s| s.id == *id).ok_or_else(|| aucun(id))
}

/// Le modele que nomme `{nature, id}` : son nom, et le special (aucun : la base).
fn designe<'a>(m: &'a ModelesDeContrat, nat: &Nature, id: Option<&IdDeModele>) -> R<(String, Option<&'a Special>)> {
    match id {
        Some(id) => {
            let s = special(m, id)?;
            if s.nature != nat.cle {
                return Err(refus(socle::mots!("{} n'est pas un modèle de {}. Rien n'est écrit.", s.nom_dit(), nat.nom_du_contrat())));
            }
            Ok((s.nom_dit(), Some(s)))
        }
        None => Ok((nom_de_base(nat), None)),
    }
}

/// Le texte d'une partie du modele que `designe` rend.
fn texte_de(nat: &Nature, s: Option<&Special>, partie: Partie) -> R<String> {
    match s {
        Some(s) => Ok(s.partie(partie).texte.clone()),
        None => texte_de_base(nat, partie),
    }
}

// ------------------------------------------------------------------ le modele d'un contrat

/// LE MODELE QUE SUIT CE CONTRAT, avant son depart, et son avenant : celui que son engagement choisit
/// (`modele_contrat`), sinon le defaut que la compagnie a choisi pour sa nature, sinon la base de sa nature. Un choix qui
/// nomme un special supprime (`supprimes`) revient au defaut : c'est ce que la suppression dit.
pub(crate) fn du_contrat(ctx: &Contexte, p: &Paie) -> R<ModeleDuContrat> {
    let nat = p.engagement.nat()?;
    let m = lus(ctx)?;
    let choix = p.engagement.ecrit.modele_contrat.as_ref().filter(|id| !m.supprimes.contains(id));
    let choisi = match choix {
        Some(id) => Some(m.speciaux.iter().find(|s| s.id == *id).ok_or_else(|| {
            refus(socle::mots!("Le contrat de {} suit le modèle {}, que la compagnie n'a pas : en choisir un autre dans son engagement (Avancé › Modèle de contrat). Rien n'est écrit.", p.salarie.id, id))
        })?),
        None => m.defauts.get(&nat.cle).map(|id| special(&m, id)).transpose()?,
    };
    match choisi {
        Some(s) if s.nature != nat.cle => Err(refus(socle::mots!("{} est un modèle de {}, pas de {} : en choisir un autre. Rien n'est écrit.", s.nom_dit(), s.nature.proprietes()?.nom_du_contrat(), nat.nom_du_contrat()))),
        Some(s) => modele_lu(s.nom_dit(), false, &s.contrat.texte, &s.avenant.texte),
        None => modele_lu(nom_de_base(&nat), true, &texte_de_base(&nat, Partie::Contrat)?, &texte_de_base(&nat, Partie::Avenant)?),
    }
}

/// Les fichiers ou un contrat parti garde son texte et celui de son avenant.
fn figes(ctx: &Contexte, empreinte: &EmpreinteCourte) -> (PathBuf, PathBuf) {
    let d = dossier(ctx).join("partis");
    (d.join(format!("{}.modele", empreinte)), d.join(format!("{}.avenant.modele", empreinte)))
}

/// FIGE LE TEXTE DE CE MODELE ET CELUI DE SON AVENANT, au depart d'un contrat qui le suit (s'ils ne le sont pas deja) ;
/// rend leur empreinte, que la ligne du journal note.
pub(crate) fn figer(ctx: &Contexte, m: &ModeleDuContrat) -> R<EmpreinteCourte> {
    let e = Empreinte::des_octets(format!("{}\u{0}{}", m.lu.texte, m.avenant.texte).as_bytes()).courte();
    let (contrat, avenant) = figes(ctx, &e);
    for (chemin, texte) in [(contrat, &m.lu.texte), (avenant, &m.avenant.texte)] {
        if !chemin.is_file() {
            let d = dossier(ctx).join("partis");
            std::fs::create_dir_all(&d).map_err(|x| disque(&d, x))?;
            std::fs::write(&chemin, texte).map_err(|x| disque(&chemin, x))?;
        }
    }
    Ok(e)
}

/// LE MODELE AVEC LEQUEL CE CONTRAT EST PARTI, et son avenant : les textes figes sous l'empreinte que sa ligne du journal
/// note. Une ligne qui n'en note pas est celle d'un contrat parti avant que le journal note son modele : il se refait
/// avec le modele qu'il suit aujourd'hui (`du_contrat`).
pub(crate) fn du_contrat_parti(ctx: &Contexte, empreinte: Option<&EmpreinteCourte>, p: &Paie) -> R<ModeleDuContrat> {
    let Some(e) = empreinte else { return du_contrat(ctx, p) };
    let (contrat, avenant) = figes(ctx, e);
    modele_lu("Le modèle avec lequel ce contrat est parti".to_string(), false, &lire_texte(&contrat)?, &lire_texte(&avenant)?)
}

// ------------------------------------------------------------------ les paragraphes d'un special

/// UN MODELE DECOUPE EN PARAGRAPHES, ligne a ligne et sans rien perdre : ce qui precede le premier `ARTICLE:` (l'en-tete,
/// le preambule, le bloc de modification d'un avenant, les notes), chaque paragraphe (sa ligne `ARTICLE:` et les
/// siennes), ce qui suit le dernier (les signatures). Recolle, il redonne le texte.
struct Decoupe {
    tete: Vec<String>,
    articles: Vec<Paragraphe>,
    queue: Vec<String>,
}

/// Un paragraphe de la decoupe : son titre (ce que dit sa ligne `ARTICLE:`), lu une fois quand il se decoupe ou
/// s'ecrit, et ses lignes, la ligne `ARTICLE:` en tete.
struct Paragraphe {
    titre: String,
    lignes: Vec<String>,
}

impl Decoupe {
    fn de(texte: &str) -> R<Decoupe> {
        let mut d = Decoupe { tete: Vec::new(), articles: Vec::new(), queue: Vec::new() };
        for l in texte.split('\n') {
            let cle = fabrique_pdf::modele::CLES.iter().find(|k| l.starts_with(**k)).copied();
            match cle {
                Some(k @ "ARTICLE:") if d.queue.is_empty() => d.articles.push(Paragraphe { titre: l[k.len()..].trim().to_string(), lignes: vec![l.to_string()] }),
                Some("ARTICLE:") => return Err(refus(socle::mots!("Ce modèle a un paragraphe après ses signatures : il ne se découpe pas en paragraphes. Rien n'est écrit."))),
                _ if d.articles.is_empty() => d.tete.push(l.to_string()),
                Some(_) => d.queue.push(l.to_string()),
                None if d.queue.is_empty() => d.articles.last_mut().into_iter().for_each(|a| a.lignes.push(l.to_string())),
                None => d.queue.push(l.to_string()),
            }
        }
        Ok(d)
    }

    fn texte(&self) -> String {
        self.tete.iter().chain(self.articles.iter().flat_map(|p| p.lignes.iter())).chain(self.queue.iter()).cloned().collect::<Vec<_>>().join("\n")
    }
}

/// UN PARAGRAPHE DIT, tel que la fiche d'un modele le rend et que `ecrire-modele-contrat` le prend : son titre, et son
/// texte, une ligne par alinea, chacune telle que le modele l'ecrit (`{{contrat.lieu}}`, `[si contrat.lieu]` devant).
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ParagrapheDit {
    titre: Option<String>,
    texte: Option<String>,
}

/// Les parties d'un paragraphe : son titre, son texte.
const PARTIES_D_UN_PARAGRAPHE: &[crate::catalogue::Partie] = &[
    crate::catalogue::Partie { cle: "titre", libelle: Affiche::new("Titre"), forme: Forme::Texte, toujours: true },
    crate::catalogue::Partie { cle: "texte", libelle: Affiche::new("Texte"), forme: Forme::TexteLong, toujours: true },
];

/// Dans une charge, un paragraphe est une valeur faite de parties : ceux d'un contrat, des rangees.
impl ValeurDeLaCharge<ParSaForme> for ParagrapheDit {
    const FORME: Forme = Forme::Parties(PARTIES_D_UN_PARAGRAPHE);
}

/// Un texte sur une ligne : un paragraphe du modele ne garde que ses mots.
fn une_ligne(t: &str) -> String {
    t.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// LES ALINEAS D'UN TEXTE DIT : une ligne chacun, sans les lignes vides.
fn alineas(texte: Option<&str>) -> Vec<String> {
    texte.into_iter().flat_map(str::lines).map(une_ligne).filter(|l| !l.is_empty()).collect()
}

/// LE PARAGRAPHE `n` (a partir de 0) QU'UN TEXTE DIT ECRIT dans la partie `partie` : `ARTICLE: titre`, puis chaque alinea,
/// une ligne vide apres chacun. Aucun : il ne dit rien. Un alinea que la grammaire du modele lirait autrement (une note,
/// une cle, un crochet qui n'est pas une condition) se refuse, comme une condition sans texte et un texte sans titre.
fn paragraphe(partie: Partie, n: usize, dit: &ParagrapheDit) -> R<Option<Paragraphe>> {
    let refuse = |classe, sous: &str, m: String| Err(socle::forme::refus_a_la_case(classe, partie.case(), format!("{}[{}].{}", partie.case(), n, sous), m));
    let titre = dit.titre.as_deref().map(une_ligne).filter(|t| !t.is_empty());
    let alineas = alineas(dit.texte.as_deref());
    let Some(titre) = titre else {
        return match alineas.is_empty() {
            true => Ok(None),
            false => refuse(Classe::Manque, "titre", format!("le paragraphe {} n'a pas de titre : l'écrire, ou retirer ce paragraphe. Rien n'est écrit.", n + 1)),
        };
    };
    let mut lignes = vec![format!("ARTICLE: {}", titre), String::new()];
    for a in alineas {
        let texte = match fabrique_pdf::modele::condition(&a) {
            Some((_, t)) if t.is_empty() => return refuse(Classe::Manque, "texte", format!("dans « {} », une ligne a une condition et pas de texte : l'écrire, ou retirer la ligne. Rien n'est écrit.", titre)),
            Some((_, t)) => t,
            None => a.as_str(),
        };
        if texte.starts_with(['#', '[']) || fabrique_pdf::modele::CLES.iter().any(|k| texte.starts_with(k)) {
            return refuse(Classe::Refuse, "texte", format!("dans « {} », une ligne commence par un signe que le modèle lit autrement (#, [ ou un mot comme ARTICLE:) : la reformuler. Rien n'est écrit.", titre));
        }
        lignes.push(a);
        lignes.push(String::new());
    }
    Ok(Some(Paragraphe { titre, lignes }))
}

/// Ce qu'un paragraphe du modele dit : son titre et ses alineas, ses notes et ses blancs laisses.
fn dit_par(p: &Paragraphe) -> R<Option<(String, Vec<String>)>> {
    let lu = fabrique_pdf::modele::lire_modele(&p.lignes.join("\n"), &p.titre).map_err(documents::fabrique::echec)?;
    Ok(lu.articles.into_iter().next().map(|(t, a)| (t, a.iter().map(|x| une_ligne(x)).collect())))
}

/// LE TEXTE `avant` D'UNE PARTIE, SES PARAGRAPHES REMPLACES PAR `dits` ; un paragraphe qui dit ce qu'il disait garde ses
/// lignes telles qu'elles sont (ses notes comprises).
fn recrire(partie: Partie, avant: &str, dits: &[ParagrapheDit]) -> R<String> {
    let mut d = Decoupe::de(avant)?;
    let mut anciens = std::mem::take(&mut d.articles).into_iter().map(|p| Ok((dit_par(&p)?, p))).collect::<R<Vec<_>>>()?;
    for (n, dit) in dits.iter().enumerate() {
        let Some(neuf) = paragraphe(partie, n, dit)? else { continue };
        let ce_qu_il_dit = dit_par(&neuf)?;
        d.articles.push(match anciens.iter().position(|(x, _)| *x == ce_qu_il_dit) {
            Some(i) => anciens.remove(i).1,
            None => neuf,
        });
    }
    Ok(d.texte())
}

/// UN PARAGRAPHE QUI N'EST PAS DANS `Decoupe` : ce que le texte d'une partie dit, paragraphe par paragraphe.
fn paragraphes_dits(texte: &str, nom: &str) -> R<Vec<ParagrapheDit>> {
    // Un texte sans paragraphe ne se lit pas : aucun geste n'en laisse (chacun verifie le modele), il ne vient que d'un
    // fichier ecrit a la main, et se refuse.
    let lu = fabrique_pdf::modele::lire_modele(texte, nom).map_err(|r| documents::fabrique::echec(r).reformuler(|p| format!("{} : supprimer ce modèle, et en refaire un de la base.", p)))?;
    Ok(lu.articles.into_iter().map(|(titre, alineas)| ParagrapheDit { titre: Some(titre), texte: Some(alineas.join("\n")) }).collect())
}

// ------------------------------------------------------------------ les charges et les reponses

charge! {
    #[derive(Debug)]
    struct ChargeLire {
        nature: NatureDeContrat = NATURE,
        #[serde(default, deserialize_with = "engagement::carte::id_de_la_charge::option::deserialize")]
        id: Option<IdDeModele> = ID_OU_BASE,
        neuf: Option<bool> = dit("Neuf", "vrai, sans id : un modèle neuf, le texte de la base à adapter, que rien n'enregistre encore ; faux, absent ou null : le modèle tel qu'il est"),
    }
}

charge! {
    #[derive(Debug)]
    struct ChargeEcrire {
        nature: NatureDeContrat = NATURE,
        #[serde(default, deserialize_with = "engagement::carte::id_de_la_charge::option::deserialize")]
        id: Option<IdDeModele> = dit("Modèle", "l'id du modèle spécial qu'on écrit ; absent ou null : un modèle neuf, copié de la base"),
        nom: socle::forme::TexteDit = NOM,
        defaut: Option<bool> = dit("Par défaut", "vrai : les contrats de sa nature le suivent, sauf ceux dont l'engagement en choisit un autre ; faux : il ne l'est plus, et la base le redevient ; absent ou null : inchangé"),
        contrat: Option<Vec<ParagrapheDit>> = dit("Contrat", PARAGRAPHES),
        avenant: Option<Vec<ParagrapheDit>> = dit("Avenant", PARAGRAPHES),
    }
}

charge! {
    #[derive(Debug)]
    struct ChargeArchiver {
        #[serde(deserialize_with = "engagement::carte::id_de_la_charge::deserialize")]
        id: IdDeModele = ID,
        archive: bool = dit("Archivé", "vrai : il s'archive ; faux : il se désarchive"),
    }
}

charge! {
    #[derive(Debug)]
    struct ChargeId {
        #[serde(deserialize_with = "engagement::carte::id_de_la_charge::deserialize")]
        id: IdDeModele = ID,
    }
}

/// L'ENGAGEMENT D'UN APERCU : son debut, le mois de sa carte, la cle de son salarie. Il s'ecrit d'un mot,
/// `AAAA-MM-JJ AAAA-MM cle` (la cle, qui peut porter des blancs, en dernier) : un choix de sa liste.
#[derive(Debug, Clone)]
struct EngagementVise {
    debut: Jour,
    mois: Mois,
    salarie: IdSalarie,
}

impl EngagementVise {
    /// Le mot qui le dit, le code de son choix.
    fn code(&self) -> String {
        format!("{} {} {}", self.debut.iso(), self.mois, self.salarie.as_str())
    }
}

impl<'de> Deserialize<'de> for EngagementVise {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<EngagementVise, D::Error> {
        let t = String::deserialize(d)?;
        let mut mots = t.splitn(3, ' ');
        let (Some(debut), Some(mois), Some(salarie)) = (mots.next(), mots.next(), mots.next()) else {
            return Err(serde::de::Error::custom(format!("{} n'est pas un engagement de la liste de l'aperçu", socle::date::repr_texte(&t))));
        };
        // Chacun se lit comme il se lit seul.
        use serde::de::IntoDeserializer as _;
        Ok(EngagementVise {
            debut: Jour::deserialize(debut.into_deserializer())?,
            mois: Mois::deserialize(mois.into_deserializer())?,
            salarie: IdSalarie::lire(salarie).map_err(serde::de::Error::custom)?,
        })
    }
}

/// Dans une charge, l'engagement d'un apercu se choisit dans la liste que le geste rend.
impl ValeurDeLaCharge<ParSaForme> for EngagementVise {
    const FORME: Forme = Forme::ChoixRendu;
}

charge! {
    #[derive(Debug)]
    struct ChargeApercu {
        nature: NatureDeContrat = NATURE,
        #[serde(default, deserialize_with = "engagement::carte::id_de_la_charge::option::deserialize")]
        id: Option<IdDeModele> = ID_OU_BASE,
        partie: Partie = PARTIE,
        engagement: Option<EngagementVise> = dit("Engagement", "un des choix de la case engagement du geste Aperçu PDF de modele-contrat ; absent ou null : le plus récent"),
    }
}

/// L'ECRAN DES MODELES DE CONTRAT, la liste comme la fiche d'un modele (`ecran::EcranRendu`) : ses cases, sous leur cle.
type EcranDesModeles = EcranRendu<SurLeModele, &'static str>;

/// LA CHARGE QUE LES DEUX ECRANS DONNENT A LEURS ROUTES : la liste (ce qu'on cherche, les archives ouvertes ou non), un
/// modele (aucun id : la base) ou un neuf, l'archiver ou le desarchiver, un special par son id.
#[derive(Debug, Clone, Serialize)]
#[serde(untagged)]
enum SurLeModele {
    Liste {
        #[serde(skip_serializing_if = "Option::is_none")]
        chercher: Option<String>,
        archives: bool,
    },
    Modele {
        nature: NatureDeContrat,
        #[serde(skip_serializing_if = "Option::is_none")]
        id: Option<IdDeModele>,
        #[serde(skip_serializing_if = "std::ops::Not::not")]
        neuf: bool,
    },
    Archiver { id: IdDeModele, archive: bool },
    Id { id: IdDeModele },
    /// Le nombre de pages des contrats : la case de la fiche Employeur porte sa charge.
    Pages,
}

// Les mots de l'ecran, en constantes : un texte fautif ne compile pas (`Affiche::new`).
const PAR_DEFAUT: Affiche = Affiche::new("Par défaut");
const SUPPRIMER: Affiche = Affiche::new("Supprimer ce modèle");
const APERCU: Affiche = Affiche::new("Aperçu PDF…");
const NOMBRE_DE_PAGES: Affiche = Affiche::new("Nombre de pages");
const UN_PARAGRAPHE: Affiche = Affiche::new("+ un paragraphe");
const UNE_DONNEE: Affiche = Affiche::new("+ une donnée");
const UNE_CONDITION: Affiche = Affiche::new("+ une condition");

/// LES CONDITIONS D'UN ALINEA d'un modele de cette nature, de son contrat ou de son avenant (`avenant`) : chacune le texte
/// qu'elle insere en tete de la ligne (`[si son.champ] `), sous le nom de la donnee qui doit etre remplie.
pub(crate) fn conditions(nature: NatureDeContrat, avenant: bool) -> R<Vec<Choix>> {
    au_choix_par_groupe(nature, avenant, |ch| format!("[si {}] ", ch.condition))
}

/// LES DONNEES QU'UN ALINEA d'un modele de cette nature INSERE, de son contrat ou de son avenant (`avenant`) : chacune le
/// texte qu'elle insere (`{{son.marqueur}}`), sous son nom.
pub(crate) fn donnees(nature: NatureDeContrat, avenant: bool) -> R<Vec<Choix>> {
    au_choix_par_groupe(nature, avenant, |ch| ch.marqueur.clone())
}

/// Les champs d'une partie d'un modele, au choix : le texte que chacun insere (`insere`), son nom, ce qu'il imprime en
/// toutes lettres, sous le groupe de ce dont il parle.
fn au_choix_par_groupe(nature: NatureDeContrat, avenant: bool, insere: impl Fn(&ChampDeModele) -> String) -> R<Vec<Choix>> {
    Ok(champs_des_modeles(&*nature.proprietes()?, avenant).iter().map(|ch| Choix::de(insere(ch), ch.nom).disant(Some(ch.quoi.to_string())).sous(Some(ch.groupe.to_string()))).collect())
}

/// Ce que rend `modeles-contrat` : la liste, a poser.
#[derive(Debug, Serialize)]
struct Modeles {
    page_ensuite: ApresLeGeste,
    #[serde(flatten)]
    ecran: EcranDesModeles,
}

/// Ce que rend `modele-contrat` : la fiche d'un modele, son titre et ce qui le suit.
#[derive(Debug, Serialize)]
struct FicheDuModele {
    titre: String,
    sous_titre: String,
    #[serde(flatten)]
    ecran: EcranDesModeles,
}

/// Ce que rend un geste qui ecrit les modeles : ce qu'il a fait, le modele ecrit (la charge qui l'ouvre ; aucun : il est
/// supprime), et la liste a relire.
#[derive(Debug, Serialize)]
struct Fait {
    phrase: Phrase,
    page_ensuite: ApresLeGeste,
    #[serde(skip_serializing_if = "Option::is_none")]
    modele: Option<SurLeModele>,
}

/// Ce que rend `apercu-modele-contrat` : sa phrase, et le PDF a regarder (`a_regarder` : la page l'ouvre aussitot) ; l'ecran reste.
#[derive(Debug, Serialize)]
struct Apercu {
    phrase: Phrase,
    page_ensuite: ApresLeGeste,
    a_regarder: socle::fichiers::CheminRelatif,
}

impl Dite for Modeles {}

impl Dite for FicheDuModele {}

impl Dite for Fait {
    fn phrase(&self) -> Option<&Phrase> {
        Some(&self.phrase)
    }
}

impl Dite for Apercu {
    fn phrase(&self) -> Option<&Phrase> {
        Some(&self.phrase)
    }
}

// ------------------------------------------------------------------ les gestes

/// Les natures dont la compagnie fait les contrats au jour de l'ecran : le contrat d'usage toujours ; celles d'un
/// permanent quand elle en propose ce jour-la, ou qu'un permanent de cette nature est du (son avenant :
/// `engagement::permanents::Permanents::natures`).
fn natures_de(ctx: &Contexte) -> R<Vec<std::sync::Arc<Nature>>> {
    let jour = ctx.aujourdhui;
    let p = engagement::permanents::Permanents::de(ctx, &socle::date::Periode::du_jour(jour))?;
    Ok(p.natures()?.into_iter().filter(|n| n.modele_contrat().is_some()).collect())
}

/// Ce qui manque au contrat et a l'avenant d'un modele, l'avenant nomme.
fn manques_des_deux(nat: &Nature, s: Option<&Special>) -> R<Vec<String>> {
    let mut v = manques(nat, Partie::Contrat, &texte_de(nat, s, Partie::Contrat)?)?;
    v.extend(manques(nat, Partie::Avenant, &texte_de(nat, s, Partie::Avenant)?)?.into_iter().map(|x| format!("Avenant : {}", x)));
    Ok(v)
}

/// La nature d'un modele, en mots : « Contrat d'engagement (CDDU) ».
fn nature_dite(nat: &Nature) -> String {
    format!("{} ({})", crate::redire::capitale(&nat.nom_du_contrat()), nat.libelle)
}

/// LA LISTE DES MODELES, faite comme celle des salaries (`ouverture::liste_des_fiches`) : pour chaque nature sa base, puis
/// ses speciaux, un rang chacun, qui ouvre sa fiche ; en pastille, le defaut de sa nature et ce qui n'est pas complet ; le
/// geste qui l'archive. Les archives dans leur case, et « + un modèle », un par nature que la compagnie emploie. La
/// recherche fouille le nom, la nature et le texte de chacun, archives compris.
fn modeles(ctx: &Contexte, c: ListeDemandee) -> R<Modeles> {
    let m = lus(ctx)?;
    let ouvertes = c.archives == Some(true);
    let mots: Vec<String> = c.chercher.iter().flat_map(|x| a_plat(x).split_whitespace().map(str::to_string).collect::<Vec<_>>()).collect();
    let natures = natures_de(ctx)?;
    let (mut rangs, mut rangees, mut archives) = (Vec::new(), Vec::new(), 0);
    let mut ouvrir = Vec::new();
    for nat in &natures {
        let rang = |s: Option<&Special>, archive: bool| -> R<Option<RangDeLEcran<SurLeModele>>> {
            let id = s.map(|s| s.id.clone());
            let nom = match s {
                Some(s) => s.nom.clone(),
                None => "Le modèle de base".to_string(),
            };
            let nature = nature_dite(nat);
            if !mots.is_empty() {
                let fouille = a_plat(&format!("{} {} {} {}", nom, nature, texte_de(nat, s, Partie::Contrat)?, texte_de(nat, s, Partie::Avenant)?));
                if !mots.iter().all(|x| fouille.contains(x.as_str())) {
                    return Ok(None);
                }
            }
            let est_defaut = m.defauts.get(&nat.cle) == id.as_ref();
            let pastille = match (manques_des_deux(nat, s)?.is_empty(), est_defaut) {
                (true, true) => Some(Pastille::de(EtatDEcran::Information, "par défaut")),
                (true, false) => None,
                (false, true) => Some(Pastille::de(EtatDEcran::Refuse, "par défaut, incomplet")),
                (false, false) => Some(Pastille::de(EtatDEcran::Refuse, "incomplet")),
            };
            let change = match s {
                Some(s) => s.contrat.base != texte_de_base(nat, Partie::Contrat)? || s.avenant.base != texte_de_base(nat, Partie::Avenant)?,
                None => false,
            };
            let (libelle, icone) = if archive { (crate::ouverture::DESARCHIVER, IconeDuGeste::Desarchiver) } else { (crate::ouverture::ARCHIVER, IconeDuGeste::Archiver) };
            let gestes = id.iter().map(|id| GesteDeRoute::de(Route::ArchiverModeleContrat, SurLeModele::Archiver { id: id.clone(), archive: !archive }, libelle).en_icone(icone)).collect();
            Ok(Some(RangDeLEcran {
                ouvre: Some(CeQueLeRangOuvre::Ouvre { fiche: Bouton::de("Ouvrir la fiche", Route::ModeleContrat, SurLeModele::Modele { nature: nat.cle, id, neuf: false }), aussi: None }),
                pastille,
                gestes,
                ..RangDeLEcran::dit(nom, std::iter::once(nature).chain(change.then(|| BASE_CHANGEE.to_string())).collect())
            }))
        };
        rangs.extend(rang(None, false)?);
        for s in m.speciaux.iter().filter(|s| s.nature == nat.cle) {
            if m.archives.contains(&s.id) {
                archives += 1;
                if ouvertes || !mots.is_empty() {
                    rangees.extend(rang(Some(s), true)?);
                }
            } else {
                rangs.extend(rang(Some(s), false)?);
            }
        }
        // Une compagnie qui n'emploie qu'en une nature n'a pas a la lire.
        let libelle = if natures.len() == 1 { "+ un modèle".to_string() } else { format!("+ un modèle de {}", nat.libelle) };
        ouvrir.push(Bouton::de(libelle, Route::ModeleContrat, SurLeModele::Modele { nature: nat.cle, id: None, neuf: true }).au_rang(RangDuGeste::Secondaire));
    }
    let charge = |chercher: Option<String>, archives: bool| SurLeModele::Liste { chercher, archives };
    let chercher = GesteDeRoute::de(Route::ModelesContrat, charge(None, ouvertes), RECHERCHER).en_recherche(case!(ListeDemandee, chercher).valant(&c.chercher));
    let des_archives = match (mots.is_empty(), m.speciaux.is_empty()) {
        (true, false) => Some(Archives::de(archives, (archives > 0).then(|| (Route::ModelesContrat, charge(None, !ouvertes))), rangees)),
        (false, _) if !rangees.is_empty() => Some(Archives::de(rangees.len(), None, rangees)),
        _ => None,
    };
    let encarts = if rangs.is_empty() && des_archives.is_none() { vec![Encart::de(EtatDEcran::Information, "", "Aucun modèle trouvé.")] } else { Vec::new() };
    let ecran = EcranRendu {
        encarts,
        gestes: std::iter::once(chercher).chain(nombre_de_pages(ctx)?).collect(),
        rangs,
        archives: des_archives,
        ouvrir,
        i: Some(crate::explication::LeI::de_la_page(droit::page::PageDeLaConfiguration::ModelesContrat)),
        ..EcranRendu::vide()
    };
    Ok(Modeles { page_ensuite: ApresLeGeste::PoserLEcran, ecran })
}

/// LE NOMBRE DE PAGES DES CONTRATS, qui se choisit d'ici : la case `pages_du_contrat` de la fiche Employeur, dans sa boite.
fn nombre_de_pages(ctx: &Contexte) -> R<Option<GesteDeRoute<SurLeModele>>> {
    use droit::cases_des_fiches::{CheminDeFiche, FicheAJuger};
    use droit::fiche::{CaseDeFiche, CaseEntreprise, FicheNommee};
    let (e, champ) = (&ctx.entreprise, CaseDeFiche::from(CaseEntreprise::PagesDuContrat));
    let chemin = CheminDeFiche::de(champ);
    let case = crate::fiches::case_a_remplir(ctx, &std::cell::OnceCell::new(), FicheAJuger::Entreprise(e), &chemin, e.valeur_ecrite(champ), &|k, ch| e.ecrite_au_chemin(k, ch))?;
    Ok(case.map(|c| {
        let cases = vec![crate::redire::CaseDUneFiche::de(&FicheNommee::Entreprise, c)];
        GesteDeRoute::corrigeant(NOMBRE_DE_PAGES, cases).parmi(|_| SurLeModele::Pages).secondaire()
    }))
}

/// CE QUI A CHANGE DANS LA BASE depuis la copie d'une partie d'un special (`avant` : la base copiee, `maintenant` :
/// celle du jour), paragraphe par paragraphe (par leur titre), sans rien fusionner : la compagnie reprend ce qu'elle veut.
fn ce_qui_a_change(avant: &str, maintenant: &str) -> Vec<String> {
    if avant == maintenant {
        return Vec::new();
    }
    let (Ok(a), Ok(b)) = (fabrique_pdf::modele::lire_modele(avant, "la base copiée"), fabrique_pdf::modele::lire_modele(maintenant, "la base")) else {
        return vec![BASE_CHANGEE.to_string()];
    };
    let mut dits = Vec::new();
    if (&a.titre, &a.soustitre, &a.preambule, &a.modification) != (&b.titre, &b.soustitre, &b.preambule, &b.modification) {
        dits.push("Dans la base, l'en-tête (titre, préambule, bloc de modification) a changé.".to_string());
    }
    for (titre, alineas) in &b.articles {
        match a.articles.iter().find(|(t, _)| t == titre) {
            None => dits.push(format!("Dans la base, le paragraphe « {} » est nouveau.", titre)),
            Some((_, avant)) if avant != alineas => dits.push(format!("Dans la base, le paragraphe « {} » a changé.", titre)),
            Some(_) => {}
        }
    }
    for (titre, _) in a.articles.iter().filter(|(t, _)| !b.articles.iter().any(|(x, _)| x == t)) {
        dits.push(format!("La base n'a plus le paragraphe « {} ».", titre));
    }
    if (&a.signatures, &a.annule) != (&b.signatures, &b.annule) {
        dits.push("Dans la base, les signatures ou la phrase d'annulation ont changé.".to_string());
    }
    if dits.is_empty() {
        dits.push("Dans la base, seules les notes ont changé.".to_string());
    }
    dits
}

/// LES ENGAGEMENTS QUE L'APERCU D'UN MODELE DE CETTE NATURE PEUT REMPLIR : ceux de la compagnie, valides, actifs, saisis
/// dans le logiciel, de cette nature, le plus recent d'abord, chacun avec son nom.
fn engagements_de(ctx: &Contexte, nature: NatureDeContrat) -> R<Vec<(EngagementVise, String)>> {
    let mut v = Vec::new();
    for o in engagement::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.objets()? {
        if !o.est_valide() || o.est_importe() || o.est_non_actif() || o.carte().nature != Some(nature) {
            continue;
        }
        let (Some(salarie), Some(debut)) = (o.carte().salarie.as_ref(), engagement::debut_brut(&o.brut)) else { continue };
        v.push((EngagementVise { debut, mois: o.premier_mois(), salarie: salarie.clone() }, engagement::etats::qui_de(ctx, &o)));
    }
    v.sort_by(|a, b| b.0.debut.cmp(&a.0.debut));
    Ok(v)
}

/// UN ALINEA DE LA BASE, tel qu'il se lit : chaque donnee par son nom entre crochets, « Si … : » devant une condition.
fn alinea_a_lire(champs: &[ChampDeModele], alinea: &str) -> String {
    let nomme = |t: &str| champs.iter().fold(t.replace("**", ""), |t, ch| t.replace(&ch.marqueur, &format!("[{}]", ch.nom)));
    match fabrique_pdf::modele::condition(alinea) {
        Some((si, t)) => match champs.iter().find(|ch| ch.condition == si) {
            Some(ch) => format!("Si {} : {}", ch.nom, nomme(t)),
            // Une donnee que la nature n'a pas, telle que le modele l'ecrit.
            None => format!("Si {} : {}", si, nomme(t)),
        },
        None => nomme(alinea),
    }
}

/// LA FICHE D'UN MODELE : `{nature, id, neuf}`. En tete, ce qui lui manque et ce qui a change dans sa base ; ses gestes
/// (l'apercu, le supprimer). Un special, ou un neuf (le texte de la base, sans nom) : ses cases, et le geste qui les
/// enregistre. La base, qui ne se modifie pas : ses paragraphes, a lire.
fn lire(ctx: &Contexte, c: ChargeLire) -> R<FicheDuModele> {
    let nat = c.nature.proprietes()?;
    let m = lus(ctx)?;
    let (nom, s) = designe(&m, &nat, c.id.as_ref())?;
    let neuf = c.neuf == Some(true) && s.is_none();
    let parties = <Partie as socle::liste::ListeFermee>::TOUTES;
    let mut encarts: Vec<Encart> = manques_des_deux(&nat, s)?.into_iter().map(|x| Encart::de(EtatDEcran::Refuse, "", x)).collect();
    // La base n'est copiee de rien : rien ne se compare.
    if let Some(s) = s {
        let mut change = Vec::new();
        for p in parties {
            change.extend(ce_qui_a_change(&s.partie(*p).base, &texte_de_base(&nat, *p)?));
        }
        if !change.is_empty() {
            encarts.push(Encart::de(EtatDEcran::Information, BASE_CHANGEE, change.join(" ")));
        }
    }
    let mut gestes = Vec::new();
    if !neuf {
        let choix = engagements_de(ctx, nat.cle)?.into_iter().map(|(e, nom)| Choix::de(e.code(), nom)).collect();
        let modele = SurLeModele::Modele { nature: nat.cle, id: c.id.clone(), neuf: false };
        gestes.push(GesteDeRoute::de(Route::ApercuModeleContrat, modele, APERCU).saisissant(vec![case!(ChargeApercu, partie).valant(&Partie::Contrat), case!(ChargeApercu, engagement).offrant(choix)]).secondaire());
    }
    let est_defaut = s.is_some_and(|s| m.defauts.get(&nat.cle) == Some(&s.id));
    if let Some(s) = s {
        let disparait = ce_que_supprimer_dit(ctx, &s.nom, &s.id, est_defaut)?;
        gestes.push(GesteDeRoute::de(Route::SupprimerModeleContrat, SurLeModele::Id { id: s.id.clone() }, SUPPRIMER).disant(disparait).secondaire());
    }
    let titre = match s {
        Some(s) => s.nom.clone(),
        None if neuf => "Nouveau modèle".to_string(),
        None => "Le modèle de base".to_string(),
    };
    let mut ecran = EcranRendu { encarts, gestes, ..EcranRendu::vide() };
    for p in parties {
        // Un texte qui ne se lit pas ne ferme pas la fiche : elle le dit, et garde le geste qui supprime ce modele.
        let paragraphes = match paragraphes_dits(&texte_de(&nat, s, *p)?, &nom) {
            Ok(paragraphes) => paragraphes,
            Err(illisible) => {
                ecran.encarts.push(Encart::de(EtatDEcran::Refuse, p.bouton().texte(), illisible.phrase));
                continue;
            }
        };
        let avenant = *p == Partie::Avenant;
        if s.is_none() && !neuf {
            let champs = champs_des_modeles(&nat, avenant);
            ecran.rangs.extend(paragraphes.iter().enumerate().map(|(i, x)| {
                let titre = std::iter::once(format!("{}.", i + 1)).chain(x.titre.clone()).collect::<Vec<_>>().join(" ");
                RangDeLEcran::dit(titre, alineas(x.texte.as_deref()).iter().map(|a| alinea_a_lire(&champs, a)).collect()).dans(p.bouton().texte())
            }));
            continue;
        }
        let inserer = vec![
            AInserer { libelle: UNE_DONNEE.texte(), liste: crate::liste::ListeLongue::DonneesDUnModele { nature: nat.cle, avenant } },
            AInserer { libelle: UNE_CONDITION.texte(), liste: crate::liste::ListeLongue::ConditionsDUnModele { nature: nat.cle, avenant } },
        ];
        let rangees = PARTIES_D_UN_PARAGRAPHE.iter().map(|x| PartieDeLaFiche::de(x, None)).collect();
        ecran.cases.push(CaseDeLaFiche::de_rangees(p.case(), p.bouton(), ValeurDeCase::de(&paragraphes), rangees).ajoutant(UN_PARAGRAPHE).inserant(inserer));
    }
    if (s.is_some() || neuf) && ecran.cases.len() < parties.len() {
        ecran.cases.clear();
    }
    if !ecran.cases.is_empty() {
        let nom = case!(ChargeEcrire, nom);
        let nom = match s {
            Some(s) => nom.valant(&s.nom),
            None => nom,
        };
        let defaut = CaseDeLaFiche::coche(cle!(ChargeEcrire, defaut), PAR_DEFAUT.texte().to_string(), est_defaut);
        ecran.cases.splice(0..0, [nom, defaut]);
        ecran.enregistrer = Some(EnregistrerLEcran::a_plat(Route::EcrireModeleContrat, SurLeModele::Modele { nature: nat.cle, id: c.id, neuf: false }, crate::ENREGISTRER));
    }
    Ok(FicheDuModele { titre, sous_titre: nature_dite(&nat), ecran })
}

/// L'APERCU D'UN MODELE : `{nature, id, partie, engagement}`, le PDF du contrat de cet engagement (le plus recent sans
/// lui) fait avec ce modele, ou d'un avenant n° 1 a ce contrat, date du jour, qui cite son premier article sans le
/// changer ; dans `sorties/apercus/`, rien d'autre ne s'ecrit, rien ne part. Un modele qui ne fait pas ce contrat se
/// refuse comme au depart, et dit pourquoi. Sans engagement valide de la nature, le modele a trous (`apercu_a_trous`).
fn apercu(ctx: &Contexte, c: ChargeApercu) -> R<Apercu> {
    let nat = c.nature.proprietes()?;
    let m = lus(ctx)?;
    let (nom, s) = designe(&m, &nat, c.id.as_ref())?;
    let vise = match c.engagement {
        Some(v) => v,
        None => match engagements_de(ctx, nat.cle)?.into_iter().next() {
            Some((e, _)) => e,
            // Aucun engagement valide de cette nature (Léandre, 20/12/2026 : « le modèle avec ses trous visibles ») : le
            // modele se montre, chaque donnee a la place de ce qu'elle imprime.
            None => return apercu_a_trous(ctx, &nat, &nom, s, c.partie, c.id.as_ref()),
        },
    };
    let compagnie = &engagement::variables::variables_de_la_compagnie(&ctx.lu);
    let departs = envois::journal::lu(&ctx.racine).map(|j| j.departs)?;
    let (_, paies) = documents::ecrire_documents::paies_aux_numeros_declares(ctx, compagnie, vise.mois, engagement::etats::DeQui::DeCeuxCi(&|s| *s == vise.salarie), &departs)?;
    let p = paies
        .into_iter()
        .find(|p| p.salarie.id == vise.salarie && p.engagement.contrat().debut() == vise.debut)
        .ok_or_else(|| refus(socle::mots!("Aucun engagement validé de {} du {} en {} : en choisir un de la liste.", vise.salarie, vise.debut.jj_mm_aaaa(), vise.mois.etiquette())))?;
    let modele = modele_lu(nom.clone(), s.is_none(), &texte_de(&nat, s, Partie::Contrat)?, &texte_de(&nat, s, Partie::Avenant)?)?;
    let ent = documents::avenant::ent_du_mois(ctx, vise.mois);
    let d = documents::DossierDeTravail::Apercus.sous(&ctx.racine);
    std::fs::create_dir_all(&d).map_err(|e| disque(&d, e))?;
    let (sorte, quoi) = match c.partie {
        Partie::Contrat => ("contrat", "le contrat"),
        Partie::Avenant => ("avenant", "un avenant au contrat"),
    };
    // Le fichier porte l'id du special, ou dit la base.
    let modele_du_fichier = match &c.id {
        Some(id) => id.texte(),
        None => "base",
    };
    let chemin = d.join(format!("modele-{}-{}-{}.pdf", nat.cle, modele_du_fichier, sorte));
    match c.partie {
        Partie::Contrat => documents::fabrique::ecrire_pdf(&documents::contrat::description(ctx, std::slice::from_ref(&p), &[modele], &ent, &[], &[], documents::contrat::Pages::du_jour(&ent))?, &chemin)?,
        Partie::Avenant => {
            // Rien ne change : l'apercu cite le premier article du contrat tel qu'il est (`modification_d_apercu`).
            let v = documents::contrat::valeurs_de_paie(ctx, &ent, &p)?;
            let contrat = modele.lu.decoupe(&nom).map_err(|m| m.reclasser(Classe::Illisible))?;
            let x = documents::avenant::modification_d_apercu(&contrat, &v).map_err(|m| m.reclasser(Classe::Refuse))?;
            let modifs = [fabrique_pdf::forme::Modification { numero: Some(x.numero), article: x.article, avant: x.avant, apres: x.apres, phrase: None }];
            documents::contrat::ecrire_avenant(ctx, &p, &ent, &chemin, &modifs, engagement::numeros::NumeroDAvenant::premier(), p.engagement.contrat().debut(), ctx.aujourdhui, ctx.aujourdhui, &modele, false, None, documents::contrat::Pages::du_jour(&ent))?
        }
    }
    let dit = format!("{}, {} de {} du {} : l'aperçu est fait, rien n'est parti.", nom, quoi, p.engagement.nom, p.engagement.contrat().debut().jj_mm_aaaa());
    let a_regarder = documents::sorties_du_mois::SortiesDuMois::rendu(&ctx.racine, &chemin)?;
    Ok(Apercu { phrase: socle::phrase!("{}", dit), page_ensuite: ApresLeGeste::Garder, a_regarder })
}

/// L'APERCU D'UN MODELE SANS ENGAGEMENT A Y METTRE : le PDF de la partie `partie` du modele, chaque donnee qu'elle cite
/// ecrite « [ce qu'elle imprime] » (`contrat_ecrit::champs_des_modeles`), dans `sorties/apercus/` ; rien d'autre ne
/// s'ecrit, rien ne part. Toutes les donnees sont dites : chaque alinea a condition se montre.
fn apercu_a_trous(ctx: &Contexte, nat: &Nature, nom: &str, s: Option<&Special>, partie: Partie, id: Option<&IdDeModele>) -> R<Apercu> {
    let avenant = partie == Partie::Avenant;
    let champs = champs_des_modeles(nat, avenant);
    let trous: documents::marqueurs::Valeurs = champs.iter().filter_map(|ch| droit::marqueurs::Marqueur::lire(ch.condition).map(|m| (m, format!("[{}]", ch.quoi)))).collect();
    let lu = ModeleLu::lire(&texte_de(nat, s, partie)?, nom).map_err(|m| m.reclasser(Classe::ModeleIncomplet))?;
    let ent = documents::avenant::ent_du_mois(ctx, ctx.aujourdhui.mois_civil());
    let (style, un) = match partie {
        Partie::Contrat => (fabrique_pdf::forme::Style::Contrat, documents::contrat::document_modele(&lu, &trous)),
        // L'avenant montre son article modifie, a trous lui aussi : le bloc MODIFICATION: ne se pose qu'avec une
        // modification (`fabrique_pdf::style_contrat`).
        Partie::Avenant => {
            let mut trous = trous;
            trous.insert(droit::marqueurs::Marqueur::ModificationNumero, "[le numéro de l'article modifié]".to_string());
            let mut un = documents::contrat::document_modele(&lu, &trous);
            un.modifications = Some(vec![fabrique_pdf::forme::Modification {
                numero: None,
                article: "[l'intitulé de l'article modifié]".to_string(),
                avant: vec!["[son texte d'avant]".to_string()],
                apres: vec!["[son texte d'après]".to_string()],
                phrase: None,
            }]);
            (fabrique_pdf::forme::Style::Avenant, un)
        }
    };
    let description = documents::contrat::enveloppe(style, &ent, documents::contrat::Pages::du_jour(&ent), vec![fabrique_pdf::forme::Document::Modele(un)])?;
    let d = documents::DossierDeTravail::Apercus.sous(&ctx.racine);
    std::fs::create_dir_all(&d).map_err(|e| disque(&d, e))?;
    let (sorte, quoi) = match partie {
        Partie::Contrat => ("contrat", "le contrat"),
        Partie::Avenant => ("avenant", "un avenant"),
    };
    // Le fichier porte l'id du special, ou dit la base.
    let modele_du_fichier = match id {
        Some(i) => i.texte(),
        None => "base",
    };
    let chemin = d.join(format!("modele-{}-{}-{}.pdf", nat.cle, modele_du_fichier, sorte));
    documents::fabrique::ecrire_pdf(&description, &chemin)?;
    let dit = format!("{}, {} : l'aperçu est fait, chaque donnée entre crochets ; rien n'est parti.", nom, quoi);
    let a_regarder = documents::sorties_du_mois::SortiesDuMois::rendu(&ctx.racine, &chemin)?;
    Ok(Apercu { phrase: socle::phrase!("{}", dit), page_ensuite: ApresLeGeste::Garder, a_regarder })
}

/// Le nom d'un special : dit, et qu'aucun autre special (que `sauf`) ne porte, archive ou non.
fn nom_libre(m: &ModelesDeContrat, sauf: Option<&IdDeModele>, nom: &socle::forme::TexteDit) -> R<String> {
    // Un nom dit n'est jamais blanc (`TexteDit`) : sur une ligne, il garde au moins un mot.
    let nom = une_ligne(nom);
    if m.speciaux.iter().any(|s| s.nom == nom && Some(&s.id) != sauf) {
        return Err(refus(socle::mots!("La compagnie a déjà un modèle « {} » : lui donner un autre nom. Rien n'est écrit.", nom)));
    }
    Ok(nom)
}

/// ECRIRE UN MODELE SPECIAL : `{nature, id, nom, defaut, contrat, avenant}` ; sans id, un neuf, copie de la base (chaque
/// partie garde le texte de la base dont elle part). Le texte qui en sort se verifie : s'il lui manque quelque chose que le
/// texte d'avant avait, rien n'est ecrit, et le refus dit quoi ; un manque deja la (la base a change) ne bloque pas.
fn ecrire_modele(ctx: &Contexte, c: ChargeEcrire) -> R<Fait> {
    let nat = c.nature.proprietes()?;
    let mut m = lus(ctx)?;
    let nom = nom_libre(&m, c.id.as_ref(), &c.nom)?;
    let mut s = match &c.id {
        Some(id) => {
            designe(&m, &nat, Some(id))?;
            special(&m, id)?.clone()
        }
        None => {
            let partie = |p| texte_de_base(&nat, p).map(|t| Texte { base: t.clone(), texte: t });
            // Un id ne sert qu'une fois : ni un special present, ni un supprime.
            let n = m.speciaux.iter().map(|s| &s.id).chain(m.supprimes.iter()).fold(0, |n, id| n.max(id.numero())) + 1;
            Special { id: IdDeModele::de(n), nom: nom.clone(), nature: nat.cle, contrat: partie(Partie::Contrat)?, avenant: partie(Partie::Avenant)? }
        }
    };
    s.nom = nom;
    for (partie, dits) in [(Partie::Contrat, &c.contrat), (Partie::Avenant, &c.avenant)] {
        let Some(dits) = dits else { continue };
        let avant = s.partie(partie).texte.clone();
        let texte = recrire(partie, &avant, dits)?;
        let deja = manques(&nat, partie, &avant)?;
        let neufs: Vec<String> = manques(&nat, partie, &texte)?.into_iter().filter(|x| !deja.contains(x)).collect();
        if !neufs.is_empty() {
            return Err(refus(socle::mots!("{}{} serait faux ainsi. {} Rien n'est écrit.", s.nom_dit(), if partie == Partie::Avenant { ", son avenant," } else { "" }, neufs.join(" "))));
        }
        s.partie_mut(partie).texte = texte;
    }
    let mut dit = format!("{} est enregistré", s.nom_dit());
    match c.defaut {
        Some(true) => {
            m.defauts.insert(nat.cle, s.id.clone());
            // Le modele que les contrats suivent n'est pas une archive.
            m.archives.retain(|x| *x != s.id);
            dit.push_str(&format!(", par défaut du {}", nat.nom_du_contrat()));
        }
        Some(false) => m.defauts.retain(|_, x| *x != s.id),
        None => {}
    }
    let modele = SurLeModele::Modele { nature: nat.cle, id: Some(s.id.clone()), neuf: false };
    match m.speciaux.iter_mut().find(|x| x.id == s.id) {
        Some(x) => *x = s,
        None => m.speciaux.push(s),
    }
    ecrire(ctx, &m)?;
    Ok(Fait { phrase: socle::phrase!("{}.", dit), page_ensuite: ApresLeGeste::Relire, modele: Some(modele) })
}

/// ARCHIVER UN MODELE SPECIAL, OU LE DESARCHIVER : `{id, archive}`. Archive, il ne s'offre plus aux engagements ; ceux qui
/// l'ont choisi le gardent. S'il etait le defaut de sa nature, la base le redevient, et la phrase le dit.
fn archiver(ctx: &Contexte, c: ChargeArchiver) -> R<Fait> {
    let mut m = lus(ctx)?;
    let s = special(&m, &c.id)?;
    let (nom, nature) = (s.nom_dit(), s.nature);
    let etait_defaut = m.defauts.get(&nature) == Some(&c.id);
    m.archives.retain(|x| *x != c.id);
    let phrase = if c.archive {
        m.defauts.retain(|_, x| *x != c.id);
        m.archives.push(c.id.clone());
        let suite = if etait_defaut { " Le modèle de base redevient celui par défaut." } else { "" };
        socle::phrase!("{} est archivé.{}", nom, suite)
    } else {
        socle::phrase!("{} est désarchivé.", nom)
    };
    ecrire(ctx, &m)?;
    Ok(Fait { phrase, page_ensuite: ApresLeGeste::Relire, modele: Some(SurLeModele::Modele { nature, id: Some(c.id), neuf: false }) })
}

/// Les engagements dont une carte choisit le special `id` (sa case `modele_contrat`, au premier mois ou a un avenant).
fn choisi_par(ctx: &Contexte, id: &IdDeModele) -> R<Vec<String>> {
    Ok(engagement::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.objets()?
        .iter()
        .filter(|o| o.carte().modele_contrat.as_ref() == Some(id) || o.avenants().iter().any(|a| a.termes.modele_contrat.as_ref() == Some(id)))
        .map(|o| engagement::etats::qui_de(ctx, o))
        .collect())
}

/// CE QUE LA BOITE DE `supprimer-modele-contrat` DIT avant qu'on supprime le special `id` (`nom`) : ce qui disparait, ce
/// que devient le defaut de sa nature s'il l'est (`est_defaut`), et les engagements qui l'ont choisi (`choisi_par`).
fn ce_que_supprimer_dit(ctx: &Contexte, nom: &str, id: &IdDeModele, est_defaut: bool) -> R<Vec<String>> {
    let mut dit = vec![format!("Le modèle « {} » disparaît, son contrat et son avenant.", nom)];
    if est_defaut {
        dit.push("C'est le modèle par défaut de sa nature : le modèle du logiciel le redevient.".to_string());
    }
    let qui = choisi_par(ctx, id)?;
    if !qui.is_empty() {
        dit.push(format!("{} engagement(s) l'ont choisi ({}) : leur contrat suit alors le modèle par défaut de sa nature ; un contrat déjà parti garde son texte.", qui.len(), qui.join(", ")));
    }
    Ok(dit)
}

/// SUPPRIMER UN MODELE SPECIAL : `{id}` ; s'il etait le defaut de sa nature, la base le redevient ; les engagements qui
/// l'avaient choisi suivent le defaut de leur nature (`supprimes`, `du_contrat`), et la phrase les nomme. Un contrat
/// deja parti garde son texte (`figer`).
fn supprimer(ctx: &Contexte, c: ChargeId) -> R<Fait> {
    let mut m = lus(ctx)?;
    let s = special(&m, &c.id)?;
    let (nom, id) = (s.nom.clone(), s.id.clone());
    let qui = choisi_par(ctx, &id)?;
    m.speciaux.retain(|s| s.id != id);
    m.defauts.retain(|_, d| *d != id);
    m.archives.retain(|x| *x != id);
    m.supprimes.push(id);
    ecrire(ctx, &m)?;
    let suite = match qui.len() {
        0 => String::new(),
        n => format!(" {} engagement(s) l'avaient choisi ({}) : leur contrat suit désormais le modèle par défaut de sa nature ; un contrat déjà parti garde son texte.", n, qui.join(", ")),
    };
    Ok(Fait { phrase: socle::phrase!("Modèle « {} » supprimé.{}", nom, suite), page_ensuite: ApresLeGeste::Relire, modele: None })
}

/// LES MODELES QU'UN ENGAGEMENT DE CETTE NATURE PEUT CHOISIR (sa case `modele_contrat`) : le defaut d'abord (sans id),
/// puis chaque special, sauf un archive que l'engagement n'a pas choisi (`choisi`) ; vide quand aucun ne s'offre.
pub(crate) fn au_choix(ctx: &Contexte, nature: NatureDeContrat, choisi: Option<&IdDeModele>) -> R<Vec<ModeleAuChoix>> {
    let m = lus(ctx)?;
    let siens: Vec<&Special> = m.speciaux.iter().filter(|s| s.nature == nature && (choisi == Some(&s.id) || !m.archives.contains(&s.id))).collect();
    if siens.is_empty() {
        return Ok(Vec::new());
    }
    let defaut = match m.defauts.get(&nature).map(|id| special(&m, id)).transpose()? {
        Some(s) => format!("Le modèle par défaut (« {} »)", s.nom),
        None => "Le modèle par défaut (la base)".to_string(),
    };
    let mut v = vec![ModeleAuChoix { id: None, nom: defaut }];
    v.extend(siens.into_iter().map(|s| ModeleAuChoix { id: Some(s.id.clone()), nom: s.nom.clone() }));
    Ok(v)
}

/// Un modele au choix d'un engagement : son id (aucun : le defaut de la nature) et son nom.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct ModeleAuChoix {
    id: Option<IdDeModele>,
    nom: String,
}

impl ModeleAuChoix {
    /// Le modele tel que la case `modele_contrat` d'une carte l'offre : son id, le code vide pour le defaut de la nature.
    pub(crate) fn en_choix(&self) -> crate::ouverture::Choix {
        match &self.id {
            Some(id) => crate::ouverture::Choix::de(id.texte(), &self.nom),
            // Le defaut de la nature : le choix vide, qui n'ecrit rien sur la carte.
            None => crate::ouverture::Choix::de("", &self.nom),
        }
    }
}

/// CE QUE LE « i » DE LA PAGE DIT : comment faire le modele de la compagnie ; le francais suit.
pub(crate) const COMMENT_FAIRE: [&str; 4] = [
    "Le modèle de base porte ce que la loi exige et suit les mises à jour. « + un modèle » en ouvre une copie, à votre goût.",
    "Une donnée choisie dans la liste se remplit d'elle-même. Une ligne qui a une condition ne s'écrit que si cette donnée est remplie. **texte** met en gras.",
    "Ce que la loi exige doit rester : le logiciel dit quelle donnée manque. Si la base change avec une mise à jour, votre modèle dit quels paragraphes ont changé.",
    "Un engagement peut prendre un autre modèle que celui par défaut (Avancé). Un contrat parti garde son texte.",
];
