//! Configuration › Métiers : les metiers que la compagnie coche, ceux de sa convention et ceux qu'elle prend aux autres.

use droit::fiche::Lue as _;
use droit::fiche::Idcc;
use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::catalogue::{Acte, Affiche, Ecran, Fiche, Place, FORME, MANQUE, OPERATION};
use crate::catalogue::Route;
use crate::declaration::{charge, cle, dit, Legende};
use crate::enveloppe::{en_json, Charge, Dite, Phrase, Porte, Rendu};
use crate::fiches::{creer_dossier, ecrire, refus};
use crate::imprevus::GesteDeRoute;
use compagnie::avant::sauver_avant;
use droit::contexte::{Contexte, LuDeLaCompagnie};
use droit::emplois::{self, FamilleDeMetier, MetierDuDeroulant};
use socle::echec::R;

const METIERS_REND: &str = "emplois (les métiers proposés) et emplois_autres (ceux des autres conventions)";

/// Ou ces routes se voient a l'ecran (une place par module).
const ECRAN: Ecran = Ecran::Dessine(Place::Metiers);

/// Les routes de ce module, et leurs fiches.
pub const ROUTES: &[Fiche] = &[
    Fiche {
        route: Route::MetiersCatalogue,
        geste: "Dire les métiers du catalogue, ceux de la convention et les autres.",
        charge: &crate::SansCharge::CHARGE,
        exemple: r#"{}"#,
        rend: "metiers (le catalogue, chacun dit retenu ou non)",
        refus: &[OPERATION, FORME],
        pendant_la_demande: crate::catalogue::PendantLaDemande::Refusee,
        acte: Acte::Lit,
        phrase: 0,
        // La porte de l'écran, sous « Avancé » de la barre.
        ecran: Ecran::DessineAvance(Place::Metiers),
    },
    Fiche {
        route: Route::MetierRetenu,
        geste: "Proposer un métier du catalogue dans les listes, ou ne plus le proposer.",
        charge: &MetierARetenir::CHARGE,
        exemple: r#"{"code":"CHE350","retenu":true}"#,
        rend: METIERS_REND,
        refus: &[OPERATION, MANQUE, FORME],
        pendant_la_demande: crate::catalogue::PendantLaDemande::Refusee,
        acte: Acte::Ecrit,
        phrase: 0,
        ecran: ECRAN,
    },
    Fiche {
        route: Route::MetierCree,
        geste: "Créer un métier en copiant un métier : son nom, cadre ou non, sa catégorie.",
        charge: &MetierACreer::CHARGE,
        exemple: r#"{"copie_de":"MAR010","libelle":"Marionnettiste cadre","cadre":"cadre"}"#,
        rend: "code (celui du métier créé), emplois et emplois_autres",
        refus: &[OPERATION, MANQUE, FORME],
        pendant_la_demande: crate::catalogue::PendantLaDemande::Refusee,
        acte: Acte::Ecrit,
        phrase: 0,
        ecran: Ecran::Geste(Place::Metiers),
    },
    Fiche {
        route: Route::MetierModifie,
        geste: "Modifier un métier créé ; une case absente ne change pas.",
        charge: &MetierAModifier::CHARGE,
        exemple: r#"{"code":"CIE-1","feminin":"Marionnettiste principale"}"#,
        rend: "emplois et emplois_autres",
        refus: &[OPERATION, MANQUE, FORME],
        pendant_la_demande: crate::catalogue::PendantLaDemande::Refusee,
        acte: Acte::Ecrit,
        phrase: 0,
        ecran: Ecran::GesteAvance(Place::Metiers),
    },
];

/// Le nom d'un metier cree.
const LIBELLE: Legende = dit("Nom", "son nom, tel que la liste et le contrat le disent");

/// LES CLASSEMENTS QU'UN METIER CREE OFFRE (S21.G00.40.002) : ceux d'un metier non cadre, les seuls que la DSN lit d'un
/// metier (`StatutConventionnel::NON_CADRES`, `emplois::Metier::statut_non_cadre` ; un metier cadre se declare 04),
/// chacun sous le libelle que la fiche du salarie lui donne (`champs-base.json`, `statut_conventionnel`).
fn classements_offerts() -> R<Vec<crate::ouverture::Choix>> {
    let cle: droit::fiche::CaseDeFiche = droit::fiche::CaseSalarie::StatutConventionnel.into();
    let description = declarations::champs::description(droit::fiche::NomDeFiche::Salarie)?;
    let libelles = description.iter().find(|c| c.cle == cle).and_then(|c| c.libelles);
    droit::fiche::StatutConventionnel::NON_CADRES
        .iter()
        .map(|s| {
            let libelle = libelles.and_then(|l| l.de(s.as_str())).ok_or_else(|| socle::echec::livree(&declarations::champs::BASE, &format!("statut_conventionnel.libelles.{}", s)))?;
            Ok(crate::ouverture::Choix::de(s, libelle))
        })
        .collect()
}

/// Une route de ce module, branchee sur l'enveloppe.
pub fn route(porte: &Porte, charge: &Charge) -> R<Rendu> {
    match porte.route {
        Route::MetiersCatalogue => {
            let super::SansCharge {} = charge.lire()?;
            en_json(metiers_catalogue(porte.ctx)?)
        }
        Route::MetierRetenu => en_json(metier_retenu(porte.ctx, charge.lire()?)?),
        Route::MetierCree => en_json(metier_cree(porte.ctx, charge.lire()?)?),
        Route::MetierModifie => en_json(metier_modifie(porte.ctx, charge.lire()?)?),
        autre => Err(super::enveloppe::route_inconnue(autre.nom())),
    }
}

impl Dite for MetierCreeRendu {
    fn phrase(&self) -> &Phrase {
        &self.emplois.phrase
    }
}

impl Dite for MetiersDuCatalogue {
    fn phrase(&self) -> &Phrase {
        &self.phrase
    }
}

impl Dite for EmploisRendus {
    fn phrase(&self) -> &Phrase {
        &self.phrase
    }
}

/// `config/metiers-ajoutes.json` : les metiers que la compagnie a coches ou decoches dans Configuration > Metiers.
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct MetiersAjoutes {
    quoi: String,
    /// Pris a une autre convention collective.
    pub(crate) codes: Vec<emplois::CodeEmploi>,
    /// Decoches dans la sienne.
    pub(crate) retires: Vec<emplois::CodeEmploi>,
}

const QUOI_METIERS: &str = "Les metiers que cette compagnie a coches ou decoches dans Configuration > Metiers : `codes`, pris a une autre convention collective ; `retires`, decoches dans la sienne. Preference d'affichage : aucun calcul ne change. Le catalogue est livre avec le logiciel (donnees/emplois-base.json).";

/// Les metiers que la compagnie a ajoutes ou retires, sous sa racine.
pub(crate) const METIERS_AJOUTES: socle::fichiers::CheminRelatif = socle::fichiers::CheminRelatif::du_moteur("config/metiers-ajoutes.json");

impl MetiersAjoutes {
    /// Aucun metier coche ni decoche : ceux de la convention, et eux seuls.
    fn aucun() -> MetiersAjoutes {
        MetiersAjoutes { quoi: QUOI_METIERS.into(), codes: Vec::new(), retires: Vec::new() }
    }

    /// LA SEULE LECTURE de `config/metiers-ajoutes.json` ; rien de pose s'il n'existe pas.
    pub(crate) fn lire(racine: &Path) -> R<MetiersAjoutes> {
        let p = METIERS_AJOUTES.dans(racine);
        if !p.exists() {
            return Ok(MetiersAjoutes::aucun());
        }
        socle::forme::lire_fichier(&p, "Les métiers retenus par la compagnie ne se lisent pas : effacez leur fichier, puis cochez-les de nouveau dans Configuration › Métiers.")
            .map_err(|m| m.reclasser(socle::echec::Classe::Illisible))
    }

    fn ecrire(&self, ctx: &Contexte) -> R<()> {
        let p = METIERS_AJOUTES.dans(&ctx.racine);
        if let Some(parent) = p.parent() {
            creer_dossier(parent)?;
        }
        sauver_avant(&p)?;
        ecrire(&p, &MetiersAjoutes { quoi: QUOI_METIERS.into(), codes: self.codes.clone(), retires: self.retires.clone() })
    }

    /// Ce metier est-il dans le deroulant de cette compagnie ? Ceux de sa convention le sont d'office ; elle en ajoute
    /// d'une autre, elle en retire des siens (Configuration > Metiers).
    fn visible(&self, m: &MetierDuDeroulant, idcc: Option<&Idcc>) -> bool {
        !self.retires.contains(&m.code) && (de_la_convention(m, idcc) || self.codes.contains(&m.code))
    }
}

/// Le metier est-il de la convention `idcc` ? Sans IDCC (une compagnie qui s'installe), ou sans convention dite, rien ne
/// se cache.
fn de_la_convention(m: &MetierDuDeroulant, idcc: Option<&Idcc>) -> bool {
    m.conventions.is_empty() || idcc.is_none_or(|i| m.conventions.iter().any(|c| c == i))
}

/// Les conventions d'un metier en mots : « Spectacle vivant privé (3090) » quand `idcc` est dit.
/// Une convention que le catalogue cite sans la nommer est un defaut de la donnee livree.
fn conventions_dites(m: &MetierDuDeroulant, noms: &BTreeMap<Idcc, String>, avec_l_idcc: bool) -> R<String> {
    let dites = m
        .conventions
        .iter()
        .map(|c| match noms.get(c) {
            Some(nom) if avec_l_idcc => Ok(format!("{} ({})", nom, c)),
            Some(nom) => Ok(nom.clone()),
            None => Err(socle::echec::livree(&droit::emplois::BASE, &format!("conventions.{}", c)).reclasser(socle::echec::Classe::Illisible)),
        })
        .collect::<R<Vec<_>>>()?;
    Ok(dites.join(", "))
}

/// Les familles, et l'ordre ou les montrer : les artistes en tete.
fn rang_des_familles(familles: &[FamilleDeMetier]) -> HashMap<FamilleDeMetier, usize> {
    familles.iter().enumerate().map(|(i, f)| (*f, i)).collect()
}

/// CE QUE LA COMPAGNIE A DIT DE SES METIERS, lu pour une lecture : ceux qu'elle a coches ou decoches (`MetiersAjoutes`)
/// et ceux qu'elle a crees (`LuDeLaCompagnie::metiers_crees`). Regarder n'est jamais refuse (« le logiciel est doux ») : un de
/// ces fichiers qui ne se lit pas (`Classe::Illisible`) ne ferme ni la route d'etat, ni la liste des metiers d'une carte ;
/// la lecture se fait sans lui, et sa faute se dit (`fautes`, dans la phrase de l'onglet Metiers). Une carte qui nomme un
/// metier cree garde sa faute sur elle (`CodeEmploi::metier`), et une ecriture de ces fichiers les lit en strict, et
/// refuse : rien ne s'ecrit par-dessus un fichier qu'on n'a pas lu.
struct DitsDeLaCompagnie {
    retenus: MetiersAjoutes,
    crees: Vec<emplois::MetierCree>,
    fautes: Vec<String>,
}

impl DitsDeLaCompagnie {
    /// Ce que le geste a lu : les metiers crees du mur (`LuDeLaCompagnie::metiers_crees`).
    fn lire(lu: &LuDeLaCompagnie) -> R<DitsDeLaCompagnie> {
        DitsDeLaCompagnie::avec(lu, lu.metiers_crees().map(<[_]>::to_vec))
    }

    /// `crees` : ceux que le geste a lus, ou ceux qu'il vient d'ecrire (`ecrire_les_crees`).
    fn avec(lu: &LuDeLaCompagnie, crees: R<Vec<emplois::MetierCree>>) -> R<DitsDeLaCompagnie> {
        let mut fautes = Vec::new();
        let retenus = match lu_ou_dit(MetiersAjoutes::lire(&lu.racine), &mut fautes)? {
            Some(r) => r,
            None => MetiersAjoutes::aucun(),
        };
        let crees = match lu_ou_dit(crees, &mut fautes)? {
            Some(c) => c,
            None => Vec::new(),
        };
        Ok(DitsDeLaCompagnie { retenus, crees, fautes })
    }
}

/// Le fichier lu, ou, s'il ne se lit pas, rien et sa faute notee ; une autre panne remonte.
fn lu_ou_dit<T>(lu: R<T>, fautes: &mut Vec<String>) -> R<Option<T>> {
    match lu {
        Ok(t) => Ok(Some(t)),
        Err(e) if e.classe == Some(socle::echec::Classe::Illisible) => {
            fautes.push(e.phrase);
            Ok(None)
        }
        Err(e) => Err(e),
    }
}

/// `metiers` : le catalogue des metiers que le deroulant de cette compagnie montre, groupe par famille (les artistes en
/// tete), chaque convention voyant ses metiers et seulement eux.
pub(crate) fn metiers(ctx: &Contexte) -> R<Vec<MetierDuDeroulant>> {
    deroulant(ctx, &DitsDeLaCompagnie::lire(&ctx.lu)?)
}

/// Les codes des metiers du deroulant (`metiers`), sans leur ordre : ce qu'une carte verifie du metier qu'elle choisit.
pub(crate) fn codes(ctx: &Contexte) -> R<Vec<emplois::CodeEmploi>> {
    let DitsDeLaCompagnie { retenus, crees, .. } = DitsDeLaCompagnie::lire(&ctx.lu)?;
    let idcc = ctx.entreprise.idcc.dite();
    Ok(emplois::catalogue(idcc, &crees)?.into_iter().filter(|m| retenus.visible(m, idcc)).map(|m| m.code).collect())
}

/// Le deroulant de ce que la compagnie a dit de ses metiers, `dits`.
fn deroulant(ctx: &Contexte, dits: &DitsDeLaCompagnie) -> R<Vec<MetierDuDeroulant>> {
    let ordre = rang_des_familles(&emplois::familles()?);
    let DitsDeLaCompagnie { retenus, crees, .. } = dits;
    let idcc = ctx.entreprise.idcc.dite();
    let mut liste: Vec<MetierDuDeroulant> = emplois::catalogue(idcc, crees)?.into_iter().filter(|m| retenus.visible(m, idcc)).collect();
    // Chaque famille du catalogue a son rang (`emplois::familles`).
    liste.sort_by_cached_key(|m| (ordre.get(&m.famille).copied(), m.libelle.to_lowercase()));
    Ok(liste)
}

/// LES METIERS QUE LA FICHE D'UN SALARIE CHOISIT : ceux du deroulant `emplois`, sans ceux qui ont un code propre, hors
/// de la nomenclature (`CodeEmploi::hors_de_la_nomenclature` : un metier que la compagnie a cree, un code propre au
/// catalogue) : la fiche ecrit un code de la nomenclature (`CodeEmploiFt`) ; ils se choisissent sur la carte d'un
/// engagement.
pub(crate) fn metiers_d_une_fiche(emplois: &[MetierDuDeroulant]) -> Vec<MetierDuDeroulant> {
    emplois.iter().filter(|m| !m.code.hors_de_la_nomenclature()).cloned().collect()
}

/// Un metier d'une autre convention, que la compagnie peut ajouter a son deroulant : `de` dit lesquelles.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct MetierAutre {
    #[serde(flatten)]
    metier: MetierDuDeroulant,
    de: String,
}

/// `metiers_autres_conventions` : les metiers des AUTRES conventions, ceux que la compagnie peut ajouter a son deroulant.
fn metiers_autres_conventions(ctx: &Contexte, dits: &DitsDeLaCompagnie) -> R<Vec<MetierAutre>> {
    let noms = emplois::noms_des_conventions()?;
    let DitsDeLaCompagnie { retenus, crees, .. } = dits;
    let idcc = ctx.entreprise.idcc.dite();
    let mut out: Vec<MetierAutre> =
        emplois::catalogue(idcc, crees)?.into_iter().filter(|m| m.copie_de.is_none() && !retenus.visible(m, idcc)).map(|m| Ok(MetierAutre { de: conventions_dites(&m, &noms, true)?, metier: m })).collect::<R<_>>()?;
    out.sort_by(|a, b| (&a.de, a.metier.libelle.to_lowercase()).cmp(&(&b.de, b.metier.libelle.to_lowercase())));
    Ok(out)
}

/// Un metier de l'onglet Metiers, tel que l'onglet le montre : son code, son libelle et sa famille ; s'il est retenu,
/// s'il est de la convention de la compagnie, et sinon de laquelle ; un metier que la compagnie a cree porte le geste qui
/// le modifie (`metier-modifie`), ses cases montrant ce qu'il dit.
#[derive(Debug, Serialize)]
struct MetierDeLOnglet {
    code: emplois::CodeEmploi,
    libelle: String,
    famille: FamilleDeMetier,
    retenu: bool,
    de_la_convention: bool,
    /// Les conventions d'un metier qui n'est pas de celle de la compagnie.
    de: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    modifier: Option<GesteDuMetier<MetierDesigne>>,
}

/// UN GESTE DE L'ONGLET METIERS (`imprevus::GesteDeRoute`) : creer un metier, en modifier un cree.
type GesteDuMetier<C> = GesteDeRoute<C, ValeursDuMetier, ChoixDuMetier>;

/// Ce qui designe un metier cree a `metier-modifie` : son code.
#[derive(Debug, Clone, Serialize)]
struct MetierDesigne {
    code: emplois::CodeEmploi,
}

/// La charge du geste qui cree un metier : rien ne le designe, ses cases disent tout.
#[derive(Debug, Clone, Serialize)]
struct AucunMetier {}

/// Ce que les cases du geste qui modifie un metier cree montrent d'abord : ce qu'il dit.
#[derive(Debug, Clone, Default, Serialize)]
struct ValeursDuMetier {
    #[serde(skip_serializing_if = "Option::is_none")]
    libelle: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    cadre: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    feminin: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    emploi: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pcs_ese: Option<droit::fiche::CodePcsEse>,
    #[serde(skip_serializing_if = "Option::is_none")]
    code_declare: Option<emplois::CodeEmploi>,
    #[serde(skip_serializing_if = "Option::is_none")]
    statut_conventionnel: Option<droit::fiche::StatutConventionnel>,
}

/// Ce qu'offrent les cases d'un geste qui se choisissent dans les donnees : le metier a copier, sous sa famille ; cadre
/// ou non ; le classement d'un metier cree (`classements_offerts`). A la creation, la categorie (`statut_conventionnel`)
/// ne s'ouvre que pour la copie non cadre d'un metier que la convention range cadre : le metier copie l'ouvre, et « Non
/// cadre » l'ouvre (`Choix::ouvrant`, une case ouverte par les choix de deux cases l'est quand chacune a choisi l'un des
/// siens).
#[derive(Debug, Clone, Default, Serialize)]
struct ChoixDuMetier {
    #[serde(skip_serializing_if = "Option::is_none")]
    copie_de: Option<Vec<crate::ouverture::Choix>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    cadre: Option<Vec<crate::ouverture::Choix>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    statut_conventionnel: Option<Vec<crate::ouverture::Choix>>,
}

/// Ce que le metier copie dit de lui, quand sa copie non cadre demande sa categorie (`MetierCree::copie_non_cadre_a_classer`).
const CATEGORIE_A_CHOISIR: &str = "La convention range ce métier cadre : sa copie non cadre demande sa catégorie, que la DSN déclare.";

/// LE GESTE QUI CREE UN METIER : le metier a copier parmi `copiables` (code, libelle, famille, et si sa copie non cadre
/// demande sa categorie), son nom, cadre ou non, et sa categorie parmi `classements` (`classements_offerts`), ouverte
/// pour la seule copie non cadre d'un metier que la convention range cadre (`ChoixDuMetier`).
fn geste_qui_cree(copiables: Vec<(crate::ouverture::Choix, bool)>, classements: &[crate::ouverture::Choix]) -> R<GesteDuMetier<AucunMetier>> {
    use socle::liste::ListeFermee as _;
    let categorie = || vec![cle!(MetierACreer, statut_conventionnel)];
    let copie_de = copiables.into_iter().map(|(c, a_classer)| if a_classer { c.disant(Some(CATEGORIE_A_CHOISIR.into())).ouvrant(categorie()) } else { c }).collect();
    let cadre = emplois::Encadrement::TOUTES
        .iter()
        .map(|e| {
            let c = crate::ouverture::Choix::de(e.nom(), e.libelle()?);
            Ok(match e {
                emplois::Encadrement::Cadre => c,
                emplois::Encadrement::NonCadre => c.ouvrant(categorie()),
            })
        })
        .collect::<R<Vec<_>>>()?;
    let choix = ChoixDuMetier { copie_de: Some(copie_de), cadre: Some(cadre), statut_conventionnel: Some(classements.to_vec()) };
    Ok(GesteDeRoute::avec_cases(Route::MetierCree, AucunMetier {}, CREER, MetierACreer::CHARGE.champs.iter().map(|c| c.champ.nom).collect(), ValeursDuMetier::default(), choix))
}

const CREER: Affiche = Affiche::new("Créer un métier");
const MODIFIER: Affiche = Affiche::new("Modifier");

/// Ce que rend `metiers-catalogue` : le catalogue et les metiers crees, et le geste qui en cree un.
#[derive(Debug, Serialize)]
struct MetiersDuCatalogue {
    phrase: Phrase,
    metiers: Vec<MetierDeLOnglet>,
    gestes: Vec<GesteDuMetier<AucunMetier>>,
}

/// L'onglet Metiers : tout le catalogue et les metiers crees, chaque metier coche ou non. Creer un metier demande d'emblee
/// le metier copie, son nom et s'il est cadre, et la categorie de la copie non cadre d'un metier que la convention range
/// cadre (`geste_qui_cree`) ; le reste se modifie ensuite, sous « Avancé » (Leandre, 20/11/2026 :
/// « Simple pour les simples, compliqué pour ceux qui veulent »).
fn metiers_catalogue(ctx: &Contexte) -> R<MetiersDuCatalogue> {
    let ordre = rang_des_familles(&emplois::familles()?);
    let noms = emplois::noms_des_conventions()?;
    let DitsDeLaCompagnie { retenus, crees, fautes } = DitsDeLaCompagnie::lire(&ctx.lu)?;
    let classements = classements_offerts()?;
    let idcc = ctx.entreprise.idcc.dite();
    let mut metiers: Vec<MetierDeLOnglet> = emplois::catalogue(idcc, &crees)?
        .into_iter()
        .map(|m| {
            let conv = de_la_convention(&m, idcc);
            let de = if conv { None } else { Some(conventions_dites(&m, &noms, false)?) };
            let modifier = crees.iter().find(|c| c.code == m.code).map(|c| geste_qui_modifie(c, &classements, idcc));
            Ok(MetierDeLOnglet { retenu: retenus.visible(&m, idcc), de_la_convention: conv, de, modifier, code: m.code, libelle: m.libelle, famille: m.famille })
        })
        .collect::<R<_>>()?;
    metiers.sort_by_cached_key(|m| (ordre.get(&m.famille).copied(), m.libelle.to_lowercase()));
    let copiables = metiers
        .iter()
        .map(|m| {
            let code = &m.code;
            let de = match crees.iter().find(|c| c.code == *code) {
                Some(c) => c.metier(),
                None => code.metier(&ctx.lu)?,
            };
            let choix = crate::ouverture::Choix::de(code, &m.libelle).sous(Some(m.famille.to_string()));
            Ok((choix, emplois::MetierCree::copie_non_cadre_a_classer(&de)?))
        })
        .collect::<R<_>>()?;
    let creer = geste_qui_cree(copiables, &classements)?;
    let fautes: String = fautes.iter().map(|f| format!(" {}", f)).collect();
    let phrase = socle::phrase!(
        "Métiers : {}, dont {} créés par la compagnie. Ceux qui sont cochés se proposent dans la fiche d'un salarié et dans un engagement ; ceux de votre convention et ceux que vous créez le sont d'office. Un métier qui manque se crée en en copiant un.{}",
        metiers.len(),
        crees.len(),
        fautes
    );
    Ok(MetiersDuCatalogue { phrase, metiers, gestes: vec![creer] })
}

/// Le geste qui modifie le metier cree `m`, ses cases montrant ce qu'il dit, son classement parmi `classements`
/// (`classements_offerts`) : celui que la DSN declare dans la convention `idcc` de la compagnie
/// (`emplois::FicheDuCatalogue::classement_dans`).
fn geste_qui_modifie(m: &emplois::MetierCree, classements: &[crate::ouverture::Choix], idcc: Option<&droit::fiche::Idcc>) -> GesteDuMetier<MetierDesigne> {
    let f = &m.fiche;
    let valeurs = ValeursDuMetier {
        libelle: Some(f.libelle.clone()),
        cadre: Some(f.cadre_par_defaut),
        feminin: Some(f.feminin.clone()),
        emploi: Some(f.emploi.clone()),
        pcs_ese: Some(f.pcs_ese.clone()),
        code_declare: m.code_declare.clone(),
        // Un classement de cadre (la copie d'un metier cadre) n'est pas de ceux qui s'offrent : la case se montre vide.
        statut_conventionnel: Some(f.classement_dans(idcc)).filter(|s| !s.cadre()),
    };
    // Ses cases : tous les champs de sa charge, sauf le metier qu'elle designe.
    let cases = MetierAModifier::CHARGE.champs.iter().map(|c| c.champ.nom).filter(|n| *n != cle!(MetierAModifier, code)).collect();
    let choix = ChoixDuMetier { copie_de: None, cadre: None, statut_conventionnel: Some(classements.to_vec()) };
    GesteDeRoute::avec_cases(Route::MetierModifie, MetierDesigne { code: m.code.clone() }, MODIFIER, cases, valeurs, choix)
}

// ---------------------------------------------------------------- les metiers

charge! {
    /// La charge de `metier-retenu`.
    #[derive(Debug)]
    struct MetierARetenir {
        code: emplois::CodeEmploi = dit("Métier", "le code du métier au catalogue"),
        retenu: bool = dit("Le proposer", "vrai : le proposer"),
    }
}

/// Ce que rend `metier-retenu` : les metiers proposes et ceux des autres conventions.
#[derive(Debug, Serialize)]
struct EmploisRendus {
    phrase: Phrase,
    emplois: Vec<MetierDuDeroulant>,
    emplois_autres: Vec<MetierAutre>,
}

impl EmploisRendus {
    /// La phrase, et les metiers proposes tels qu'ils sont maintenant, `dits` apres le geste.
    fn de(ctx: &Contexte, phrase: Phrase, emplois: Vec<MetierDuDeroulant>, dits: &DitsDeLaCompagnie) -> R<EmploisRendus> {
        Ok(EmploisRendus { phrase, emplois, emplois_autres: metiers_autres_conventions(ctx, dits)? })
    }
}

fn metier_retenu(ctx: &Contexte, c: MetierARetenir) -> R<EmploisRendus> {
    let idcc = ctx.entreprise.idcc.dite();
    let catalogue = emplois::catalogue(idcc, ctx.lu.metiers_crees()?)?;
    let Some(m) = catalogue.iter().find(|m| m.code == c.code) else {
        return Err(refus(format!("Metier hors catalogue : {}.", c.code)));
    };
    let conv = de_la_convention(m, idcc);
    let mut retenus = MetiersAjoutes::lire(&ctx.racine)?;
    retenus.codes.retain(|x| *x != c.code);
    retenus.retires.retain(|x| *x != c.code);
    if c.retenu && !conv {
        retenus.codes.push(c.code.clone());
    }
    if !c.retenu && conv {
        retenus.retires.push(c.code.clone());
    }
    retenus.ecrire(ctx)?;
    let dits = DitsDeLaCompagnie::lire(&ctx.lu)?;
    let emplois = deroulant(ctx, &dits)?;
    EmploisRendus::de(ctx, socle::phrase!("Métiers retenus par la compagnie : {}.", emplois.len()), emplois, &dits)
}

// ---------------------------------------------------------------- les metiers crees

charge! {
    /// La charge de `metier-cree` : le metier copie, le nom de la copie, et s'il est cadre (la charge le dit : rien ne se
    /// suppose) ; la categorie d'une copie non cadre, que la DSN declare (S21.G00.40.002).
    #[derive(Debug)]
    struct MetierACreer {
        copie_de: emplois::CodeEmploi = dit("Copie de", "le code du métier copié, du catalogue ou déjà créé (MAR010)").rendue(),
        libelle: socle::forme::TexteDit = LIBELLE,
        cadre: emplois::Encadrement = dit("Cadre", "le métier créé est-il un métier de cadre"),
        statut_conventionnel: Option<droit::fiche::StatutConventionnel> = dit("Catégorie", "la catégorie d'un salarié non cadre, que la DSN déclare (S21.G00.40.002) ; elle se demande pour la copie non cadre d'un métier que la convention range cadre, que le logiciel ne devine pas ; absente : celle du métier copié"),
    }
}

/// Ce que rend `metier-cree` : le code du metier cree, et les metiers proposes.
#[derive(Debug, Serialize)]
struct MetierCreeRendu {
    code: emplois::CodeEmploi,
    #[serde(flatten)]
    emplois: EmploisRendus,
}

/// UN METIER SE CREE EN COPIANT UN METIER (Leandre, 20/11/2026 : « On copie et on modifie ») : celui du catalogue, ou un
/// que la compagnie a deja cree ; il prend le numero qui suit le plus haut des metiers crees (`CodeEmploi::cree`), et se
/// propose aussitot dans les cartes. Le metier copie se lit par le seul chemin des metiers (`CodeEmploi::metier`).
fn metier_cree(ctx: &Contexte, c: MetierACreer) -> R<MetierCreeRendu> {
    let de = c.copie_de.metier(&ctx.lu)?;
    let mut crees = ctx.lu.metiers_crees()?.to_vec();
    nom_libre(ctx, &crees, None, &c.libelle)?;
    let numero = match crees.iter().filter_map(|m| m.code.numero_cree()).max() {
        Some(n) => n + 1,
        None => 1,
    };
    let cadre = c.cadre == emplois::Encadrement::Cadre;
    let mut neuf = emplois::MetierCree::copie(emplois::CodeEmploi::cree(numero), &de, c.libelle.to_string(), cadre)?;
    match c.statut_conventionnel {
        // Un metier cadre se declare cadre (04) : une categorie ne se dit que d'un metier non cadre.
        Some(_) if cadre => return Err(refus(format!("La catégorie ne se dit que d'un métier non cadre : retirez-la, ou choisissez « {} ». Rien n'est écrit.", socle::liste::ListeFermee::libelle(&emplois::Encadrement::NonCadre)?))),
        Some(v) => neuf.classer(v),
        None => {}
    }
    neuf.classement_qui_se_declare()?;
    let code = neuf.code.clone();
    crees.push(neuf);
    let dits = ecrire_les_crees(ctx, crees)?;
    let phrase = socle::phrase!(
        "Métier créé : {} ({}), copie de {}, {}. Il se propose dans les cartes ; le reste se modifie sous « Avancé ».",
        c.libelle,
        code,
        de.libelle(),
        if cadre { "cadre" } else { "non cadre" }
    );
    let emplois = deroulant(ctx, &dits)?;
    Ok(MetierCreeRendu { code, emplois: EmploisRendus::de(ctx, phrase, emplois, &dits)? })
}

charge! {
    /// La charge de `metier-modifie` : le metier cree, et ce qui change ; une case absente ne change pas. Chaque valeur se
    /// lit dans sa forme, comme celle du catalogue : la PCS-ESE (`CodePcsEse`), le code de la nomenclature (`CodeEmploi`,
    /// `MetierCree::declarer`), le classement (`StatutConventionnel`).
    #[derive(Debug)]
    struct MetierAModifier {
        code: emplois::CodeEmploi = dit("Métier", "le code du métier créé (CIE-1…)"),
        libelle: Option<socle::forme::TexteDit> = LIBELLE,
        cadre: Option<bool> = dit("Cadre", "vrai : cadre ; faux : non cadre ; absent : inchangé"),
        feminin: Option<socle::forme::TexteDit> = dit("Au féminin", "son nom au féminin").avancee(),
        emploi: Option<socle::forme::TexteDit> = dit("Emploi déclaré", "le libellé de l'emploi que la DSN déclare (S21.G00.40.006)").avancee(),
        pcs_ese: Option<droit::fiche::CodePcsEse> = dit("PCS-ESE", "le code PCS-ESE, quatre caractères (S21.G00.40.004)").avancee(),
        code_declare: Option<emplois::CodeEmploi> = dit("Code France Travail", "le code de la nomenclature des emplois du spectacle qu'il déclare (S21.G00.40.005) ; l'annexe et le statut le suivent").avancee(),
        statut_conventionnel: Option<droit::fiche::StatutConventionnel> = dit("Classement conventionnel", "le classement que la DSN déclare quand il n'est pas cadre (S21.G00.40.002) : 05, 06 ou 07").avancee(),
    }
}

/// UN NOM QUE LA LISTE D'UNE CARTE NE MONTRE QU'UNE FOIS : le nom `libelle` d'un metier cree (`sauf` : celui qu'on
/// renomme) n'est ni celui d'un metier du catalogue, ni celui d'un autre metier cree, sans egard a la casse ; sinon la
/// liste des metiers montrerait deux fois le meme, et le refus dit le nom deja pris.
fn nom_libre(ctx: &Contexte, crees: &[emplois::MetierCree], sauf: Option<&emplois::CodeEmploi>, libelle: &socle::forme::TexteDit) -> R<()> {
    let cherche = libelle.to_string().trim().to_lowercase();
    let idcc = ctx.entreprise.idcc.dite();
    match emplois::catalogue(idcc, crees)?.into_iter().find(|m| Some(&m.code) != sauf && m.libelle.trim().to_lowercase() == cherche) {
        Some(pris) => Err(refus(format!("Le nom « {} » est déjà celui du métier {} ({}) : choisissez-en un autre. Rien n'est écrit.", libelle, pris.libelle, pris.code))),
        None => Ok(()),
    }
}

/// UN METIER CREE SE MODIFIE, case par case ; un metier du catalogue ne se modifie pas : il se copie.
fn metier_modifie(ctx: &Contexte, c: MetierAModifier) -> R<EmploisRendus> {
    let mut crees = ctx.lu.metiers_crees()?.to_vec();
    if let Some(v) = &c.libelle {
        nom_libre(ctx, &crees, Some(&c.code), v)?;
    }
    let Some(m) = crees.iter_mut().find(|m| m.code == c.code) else {
        return Err(refus(match c.code.numero_cree() {
            Some(_) => format!("Le métier {} n'est pas dans les métiers de la compagnie : créez-le d'abord dans Configuration › Métiers.", c.code),
            None => format!("Le métier {} est celui du catalogue : il ne se modifie pas ; créez-en une copie (« {} »), puis modifiez-la.", c.code, CREER.texte()),
        }));
    };
    if let Some(v) = c.libelle {
        m.fiche.libelle = v.to_string();
    }
    if let Some(v) = c.feminin {
        m.fiche.feminin = v.to_string();
    }
    if let Some(v) = c.emploi {
        m.fiche.emploi = v.to_string();
    }
    if let Some(v) = c.pcs_ese {
        m.fiche.pcs_ese = v;
    }
    // Le classement que la case montre (celui de la convention de la compagnie), renvoye tel quel, ne change rien.
    let montre = m.fiche.classement_dans(ctx.entreprise.idcc.dite());
    if let Some(v) = c.statut_conventionnel.filter(|v| *v != montre) {
        m.classer(v);
    }
    if let Some(v) = c.cadre {
        m.tenir_pour_cadre(v);
    }
    if let Some(v) = c.code_declare {
        m.declarer(v)?;
    }
    m.classement_qui_se_declare()?;
    let phrase =socle::phrase!("Métier modifié : {} ({}), {}.", m.fiche.libelle, m.code, if m.fiche.cadre_par_defaut { "cadre" } else { "non cadre" });
    let dits = ecrire_les_crees(ctx, crees)?;
    let emplois = deroulant(ctx, &dits)?;
    EmploisRendus::de(ctx, phrase, emplois, &dits)
}

/// LA SEULE ECRITURE de `config/metiers-crees.json` (`emplois::METIERS_CREES`), la version d'avant gardee. Elle rend ce
/// que la compagnie dit de ses metiers apres elle : ceux qu'elle vient d'ecrire.
fn ecrire_les_crees(ctx: &Contexte, metiers: Vec<emplois::MetierCree>) -> R<DitsDeLaCompagnie> {
    let p = emplois::METIERS_CREES.dans(&ctx.racine);
    if let Some(parent) = p.parent() {
        creer_dossier(parent)?;
    }
    sauver_avant(&p)?;
    ecrire(&p, &emplois::MetiersCrees { quoi: emplois::QUOI_METIERS_CREES.into(), metiers: metiers.clone() })?;
    DitsDeLaCompagnie::avec(&ctx.lu, Ok(metiers))
}
