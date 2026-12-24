//! Configuration › Métiers : les metiers que la compagnie coche, ceux de sa convention et ceux qu'elle prend aux autres.

use droit::fiche::Lue as _;
use droit::fiche::Idcc;
use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::catalogue::{Acte, Affiche, Ecran, Fiche, Place, FORME, MANQUE, OPERATION};
use crate::ecran::{ApresLeGeste, EcranRendu, EnregistrerLEcran, RangDeLEcran};
use crate::fiches::CaseDeLaFiche;
use crate::Encart;
use crate::catalogue::Route;
use crate::declaration::{charge, cle, dit, Legende};
use crate::enveloppe::{en_json, Charge, Dite, Phrase, Porte, Rendu};
use crate::fiches::{creer_dossier, ecrire, refus};
use crate::imprevus::GesteDeRoute;
use compagnie::avant::sauver_avant;
use droit::contexte::{Contexte, LuDeLaCompagnie};
use droit::emplois::{self, FamilleDeMetier, MetierDuDeroulant};
use socle::echec::R;

/// Ce que rendent les deux routes de l'ecran des metiers.
const ECRAN_REND: &str = "phrase (d'un geste : ce qu'il vient de faire), apres (poser_l_ecran), l'écran des métiers : encarts, gestes (créer un métier : le métier à copier se choisit dans une liste longue, route liste ; la coche des autres conventions, cochée quand l’écran les montre), rangs (les métiers créés, chacun le geste qui le modifie), cases (une coche par métier, sous son code, rangée sous sa famille : ceux de la convention et ceux qui sont cochés, ou tout le catalogue avec autres_conventions), disposition blocs_replies (le mot de la case qui les filtre), enregistrer (metiers-retenus)";

/// Les routes de ce module, et leurs fiches.
pub const ROUTES: &[Fiche] = &[
    Fiche {
        route: Route::MetiersCatalogue,
        geste: "Dire les métiers de la compagnie, ou tout le catalogue.",
        charge: &MetiersDemandes::CHARGE,
        exemple: r#"{}"#,
        rend: ECRAN_REND,
        refus: &[OPERATION, FORME],
        acte: Acte::Lit,
        phrase: 0,
        // L'écran que la route rend, sous « Avancé » de la barre.
        ecran: Ecran::RenduAvance(Place::Configuration(droit::page::PageDeLaConfiguration::Metiers)),
    },
    Fiche {
        route: Route::MetiersRetenus,
        geste: "Proposer des métiers du catalogue dans les listes, ou ne plus les proposer.",
        charge: &MetiersARetenir::CHARGE,
        exemple: r#"{"retenus":{"CHE350":true},"autres_conventions":false}"#,
        rend: ECRAN_REND,
        refus: &[OPERATION, MANQUE, FORME],
        acte: Acte::Ecrit,
        phrase: 0,
        ecran: Ecran::Geste(Place::Configuration(droit::page::PageDeLaConfiguration::Metiers)),
    },
    Fiche {
        route: Route::MetierCree,
        geste: "Créer un métier en copiant un métier : son nom, cadre ou non, sa catégorie.",
        charge: &MetierACreer::CHARGE,
        exemple: r#"{"copie_de":"MAR010","libelle":"Marionnettiste cadre","cadre":"cadre"}"#,
        rend: "code (celui du métier créé), phrase",
        refus: &[OPERATION, MANQUE, FORME],
        acte: Acte::Ecrit,
        phrase: 0,
        ecran: Ecran::Geste(Place::Configuration(droit::page::PageDeLaConfiguration::Metiers)),
    },
    Fiche {
        route: Route::MetierModifie,
        geste: "Modifier un métier créé ; une case absente ne change pas.",
        charge: &MetierAModifier::CHARGE,
        exemple: r#"{"code":"CIE-1","feminin":"Marionnettiste principale"}"#,
        rend: "phrase",
        refus: &[OPERATION, MANQUE, FORME],
        acte: Acte::Ecrit,
        phrase: 0,
        ecran: Ecran::Geste(Place::Configuration(droit::page::PageDeLaConfiguration::Metiers)),
    },
];

/// Le nom d'un metier cree.
const LIBELLE: Legende = dit("Nom", "son nom, tel que la liste et le contrat le disent");

/// LES CLASSEMENTS QU'UN METIER CREE OFFRE (S21.G00.40.002) : ceux d'un metier non cadre, les seuls que la DSN lit d'un
/// metier (`StatutConventionnel::NON_CADRES`, `emplois::Metier::statut_non_cadre` ; un metier cadre se declare 04),
/// chacun sous le libelle que la fiche du salarie lui donne (`champs-base.json`, `statut_conventionnel`).
fn classements_offerts() -> R<Vec<crate::ouverture::Choix>> {
    let cle: droit::fiche::CaseDeFiche = droit::fiche::CaseSalarie::StatutConventionnel.into();
    let description = droit::cases_des_fiches::description(droit::fiche::NomDeFiche::Salarie)?;
    let libelles = description.iter().find(|c| c.cle == cle).and_then(|c| c.libelles);
    droit::fiche::StatutConventionnel::NON_CADRES
        .iter()
        .map(|s| {
            let libelle = libelles.and_then(|l| l.de(s.as_str())).ok_or_else(|| socle::echec::livree(&droit::cases_des_fiches::BASE, &format!("statut_conventionnel.libelles.{}", s)))?;
            Ok(crate::ouverture::Choix::de(s, libelle))
        })
        .collect()
}

/// Une route de ce module, branchee sur l'enveloppe.
pub fn route(porte: &Porte, charge: &Charge) -> R<Rendu> {
    match porte.route {
        Route::MetiersCatalogue => en_json(metiers_catalogue(porte.ctx, charge.lire()?)?),
        Route::MetiersRetenus => en_json(metiers_retenus(porte.ctx, charge.lire()?)?),
        Route::MetierCree => en_json(metier_cree(porte.ctx, charge.lire()?)?),
        Route::MetierModifie => en_json(metier_modifie(porte.ctx, charge.lire()?)?),
        autre => Err(super::enveloppe::route_inconnue(autre.nom())),
    }
}

impl Dite for MetierCreeRendu {
    fn phrase(&self) -> Option<&Phrase> {
        Some(&self.phrase)
    }
}

impl Dite for MetiersDuCatalogue {
    fn phrase(&self) -> Option<&Phrase> {
        self.phrase.as_ref()
    }
}

impl Dite for MetiersEcrits {
    fn phrase(&self) -> Option<&Phrase> {
        Some(&self.phrase)
    }
}

/// `config/metiers-ajoutes.json` : les metiers que la compagnie a coches ou décochés dans Configuration > Metiers.
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct MetiersAjoutes {
    quoi: String,
    /// Pris a une autre convention collective.
    pub(crate) codes: Vec<emplois::CodeEmploi>,
    /// Decoches dans la sienne.
    pub(crate) retires: Vec<emplois::CodeEmploi>,
}

const QUOI_METIERS: &str = "Les métiers que cette compagnie a cochés ou décochés dans Configuration > Métiers : `codes`, pris à une autre convention collective ; `retires`, décochés dans la sienne. Préférence d'affichage : aucun calcul ne change. Le catalogue est livré avec le logiciel (donnees/emplois-base.json).";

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
        disque::forme::lire_fichier(&p, concat!("Les métiers retenus par la compagnie ne se lisent pas : effacez leur fichier, puis cochez-les de nouveau dans ", droit::page!(Metiers), "."))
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

/// Les conventions d'un metier en mots : « Spectacle vivant privé ».
/// Une convention que le catalogue cite sans la nommer est un defaut de la donnee livree.
fn conventions_dites(m: &MetierDuDeroulant, noms: &BTreeMap<Idcc, String>) -> R<String> {
    let dites = m
        .conventions
        .iter()
        .map(|c| match noms.get(c) {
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

/// CE QUE LA COMPAGNIE A DIT DE SES METIERS, lu pour une lecture : ceux qu'elle a coches ou décochés (`MetiersAjoutes`)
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

/// UN GESTE DE L'ECRAN DES METIERS (`imprevus::GesteDeRoute`) : creer un metier, en modifier un cree, montrer ou non les
/// autres conventions.
type GesteDuMetier = GesteDeRoute<ChargeDesMetiers, ValeursDuMetier, ChoixDuMetier>;

/// L'ECRAN DES METIERS (`ecran::EcranRendu`) : une coche par metier, sous le code du metier.
type EcranDesMetiers = EcranRendu<ChargeDesMetiers, emplois::CodeEmploi, ValeursDuMetier, ChoixDuMetier>;

/// LA CHARGE QUE L'ECRAN DES METIERS DONNE A SES ROUTES : le metier cree qu'un rang modifie (`code`), et s'il montre les
/// autres conventions (`autres_conventions` : la lecture qui rend l'ecran, et l'enregistrement de ses coches, qui le
/// rend de meme) ; rien pour creer un metier.
#[derive(Debug, Clone, Default, Serialize)]
struct ChargeDesMetiers {
    #[serde(skip_serializing_if = "Option::is_none")]
    code: Option<emplois::CodeEmploi>,
    #[serde(skip_serializing_if = "Option::is_none")]
    autres_conventions: Option<bool>,
}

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

/// Ce qu'offrent les cases d'un geste qui se choisissent dans les donnees : le metier a copier, une liste longue
/// (`liste::ListeLongue::MetiersACopier`, ses choix sous leur famille, `metiers_a_copier`) ; cadre
/// ou non ; le classement d'un metier cree (`classements_offerts`). A la creation, la categorie (`statut_conventionnel`)
/// ne s'ouvre que pour la copie non cadre d'un metier que la convention range cadre : le metier copie l'ouvre, et « Non
/// cadre » l'ouvre (`Choix::ouvrant`, une case ouverte par les choix de deux cases l'est quand chacune a choisi l'un des
/// siens).
#[derive(Debug, Clone, Default, Serialize)]
struct ChoixDuMetier {
    #[serde(skip_serializing_if = "Option::is_none")]
    copie_de: Option<crate::liste::CaseALaListe>,
    #[serde(skip_serializing_if = "Option::is_none")]
    cadre: Option<Vec<crate::ouverture::Choix>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    statut_conventionnel: Option<Vec<crate::ouverture::Choix>>,
}

/// Ce que le metier copie dit de lui, quand sa copie non cadre demande sa categorie (`MetierCree::copie_non_cadre_a_classer`).
const CATEGORIE_A_CHOISIR: &str = "La convention range ce métier cadre : sa copie non cadre demande sa catégorie, que la DSN déclare.";

/// LE GESTE QUI CREE UN METIER : le metier a copier, dans sa liste longue (`metiers_a_copier`), son nom, cadre ou non,
/// et sa categorie parmi `classements` (`classements_offerts`), ouverte pour la seule copie non cadre d'un metier que la
/// convention range cadre (`ChoixDuMetier`).
fn geste_qui_cree(classements: &[crate::ouverture::Choix]) -> R<GesteDuMetier> {
    use socle::liste::ListeFermee as _;
    let categorie = || vec![cle!(MetierACreer, statut_conventionnel)];
    let copie_de = crate::liste::CaseALaListe { liste: crate::liste::ListeLongue::MetiersACopier, choisi: None };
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
    Ok(GesteDeRoute::avec_cases(Route::MetierCree, ChargeDesMetiers::default(), CREER, MetierACreer::CHARGE.champs.iter().map(|c| c.champ.nom).collect(), ValeursDuMetier::default(), choix).secondaire())
}

const CREER: Affiche = Affiche::new("Créer un métier");
const MODIFIER: Affiche = Affiche::new("Modifier");
const AUTRES: Affiche = Affiche::new("Autres conventions");
const ENREGISTRER: Affiche = Affiche::new("Enregistrer");

/// Le champ de la charge de `metiers-retenus` ou vont les coches de l'ecran, une par metier, sous son code.
const COCHES: &str = "retenus";

/// Le bloc des metiers que la compagnie a crees, chacun avec le geste qui le modifie.
const CREES: &str = "Métiers créés par la compagnie";

/// Ce que l'ecran dit en tete.
const CE_QUI_SE_PROPOSE: &str = "Les métiers cochés se proposent dans la fiche d'un salarié et dans un engagement ; ceux de votre convention et ceux que vous créez le sont d'office. Un métier qui manque se crée en en copiant un.";

/// Ce que rendent `metiers-catalogue` et `metiers-retenus` : la phrase, et l'ecran des metiers, qui se pose a la place
/// de celui ou le geste s'est fait (`apres`).
#[derive(Debug, Serialize)]
struct MetiersDuCatalogue {
    /// Ce qu'un geste vient de faire ; l'ecran qu'on lit n'en a pas.
    #[serde(skip_serializing_if = "Option::is_none")]
    phrase: Option<Phrase>,
    apres: ApresLeGeste,
    #[serde(flatten)]
    ecran: EcranDesMetiers,
}

charge! {
    /// La charge de `metiers-catalogue` : montrer aussi les metiers des autres conventions.
    #[derive(Debug)]
    struct MetiersDemandes {
        autres_conventions: Option<bool> = dit("Autres conventions aussi", "vrai : tout le catalogue ; faux, absent ou null : les métiers de la convention et ceux qui sont cochés"),
    }
}

fn metiers_catalogue(ctx: &Contexte, c: MetiersDemandes) -> R<MetiersDuCatalogue> {
    // L'ecran s'ouvre sans rien dire : la case « autres conventions » n'est pas cochee.
    ecran_des_metiers(ctx, c.autres_conventions == Some(true), None)
}

/// L'ECRAN DES METIERS : une coche par metier, sous le titre de sa famille (les artistes en tete), ceux de la convention
/// et ceux qui sont coches, ou, quand on le demande (`autres`), tout le catalogue et les metiers crees ; chaque famille
/// se replie, son titre disant combien de ses metiers sont coches. Les metiers crees, chacun son rang et le geste qui le
/// modifie (sous « Avancé ») ; creer un metier demande d'emblee le metier copie, son nom et s'il est cadre, et la
/// categorie de la copie non cadre d'un metier que la convention range cadre (`geste_qui_cree`) (Leandre, 20/11/2026 :
/// « Simple pour les simples, compliqué pour ceux qui veulent »). `fait` : ce qu'un enregistrement vient de faire.
fn ecran_des_metiers(ctx: &Contexte, autres: bool, fait: Option<String>) -> R<MetiersDuCatalogue> {
    use socle::ecran::{EtatDEcran, Pastille};
    let ordre = rang_des_familles(&emplois::familles()?);
    let noms = emplois::noms_des_conventions()?;
    let DitsDeLaCompagnie { retenus, crees, fautes } = DitsDeLaCompagnie::lire(&ctx.lu)?;
    let classements = classements_offerts()?;
    let idcc = ctx.entreprise.idcc.dite();
    let mut catalogue = emplois::catalogue(idcc, &crees)?;
    catalogue.sort_by_cached_key(|m| (ordre.get(&m.famille).copied(), m.libelle.to_lowercase()));
    let tous = catalogue.len();
    let montres: Vec<(MetierDuDeroulant, bool, bool)> = catalogue
        .into_iter()
        .map(|m| {
            let conv = de_la_convention(&m, idcc);
            let retenu = retenus.visible(&m, idcc);
            (m, conv, retenu)
        })
        .filter(|(_, conv, retenu)| autres || *conv || *retenu)
        .collect();
    let mut par_famille: HashMap<FamilleDeMetier, (usize, usize)> = HashMap::new();
    for (m, _, retenu) in &montres {
        let n = par_famille.entry(m.famille).or_default();
        n.0 += usize::from(*retenu);
        n.1 += 1;
    }
    let mut cases = Vec::new();
    let mut rangs = Vec::new();
    for (m, conv, retenu) in montres {
        if let Some(cree) = crees.iter().find(|c| c.code == m.code) {
            let pastille = match retenu {
                true => Pastille::de(EtatDEcran::Fait, "proposé"),
                false => Pastille::de(EtatDEcran::Information, "pas proposé"),
            };
            rangs.push(RangDeLEcran { fait: None, ouvre_le_papier: None, pastille_ouvre: None, papiers: Vec::new(), bloc: Some(CREES.to_string()), titre: m.libelle.clone(), dit: Vec::new(), pastille: Some(pastille), etat: None, montre: None, dossiers: Vec::new(), gestes: vec![geste_qui_modifie(cree, &classements, idcc)], deplie: None, ouvre: None, actions: Vec::new(), coche: None, redire: None, remplir: None });
        }
        // Chaque famille montree a ses comptes : la boucle d'avant les a faits sur ces memes metiers.
        let (coches, dans) = par_famille[&m.famille];
        let bloc = format!("{} · {} / {}", m.famille, coches, dans);
        let case = match conv {
            true => CaseDeLaFiche::coche(m.code.clone(), m.libelle, String::new(), retenu),
            false => { let aide = conventions_dites(&m, &noms)?; CaseDeLaFiche::coche(m.code.clone(), m.libelle, aide, retenu) }.disant(vec!["Autre convention".to_string()]),
        };
        cases.push(case.dans_le_bloc(&bloc));
    }
    let mut encarts = vec![Encart::de(EtatDEcran::Information, "", CE_QUI_SE_PROPOSE)];
    encarts.extend(fautes.into_iter().map(|f| Encart::de(EtatDEcran::Refuse, "", f)));
    let montrer = GesteDeRoute::avec_cases(
        Route::MetiersCatalogue,
        ChargeDesMetiers { code: None, autres_conventions: Some(!autres) },
        AUTRES,
        Vec::new(),
        ValeursDuMetier::default(),
        ChoixDuMetier::default(),
    )
    .en_coche(autres);
    let gestes = vec![geste_qui_cree(&classements)?, montrer];
    let compte = format!("Métiers : {}, dont {} créés par la compagnie.", tous, crees.len());
    let phrase = fait.map(|f| socle::phrase!("{} {}", f, compte));
    let enregistrer = Some(EnregistrerLEcran::de(Route::MetiersRetenus, ChargeDesMetiers { code: None, autres_conventions: Some(autres) }, COCHES, ENREGISTRER));
    let ecran = EcranRendu { encarts, gestes, rangs, cases, disposition: crate::ecran::DispositionDesCases::BlocsReplies { chercher: crate::ecran::CHERCHER }, enregistrer, ..EcranRendu::vide() };
    Ok(MetiersDuCatalogue { phrase, apres: ApresLeGeste::PoserLEcran, ecran })
}
/// LES METIERS QU'ON PEUT COPIER (la liste longue `liste::ListeLongue::MetiersACopier`, lue quand on ouvre la case du
/// geste qui cree un metier) : tout le catalogue et les metiers crees, sous leur famille (les artistes en tete) ; la copie
/// non cadre d'un metier que la convention range cadre demande sa categorie : ce choix le dit, et l'ouvre.
pub(crate) fn metiers_a_copier(ctx: &Contexte) -> R<Vec<crate::ouverture::Choix>> {
    let ordre = rang_des_familles(&emplois::familles()?);
    let crees = ctx.lu.metiers_crees()?;
    let mut tous = emplois::catalogue(ctx.entreprise.idcc.dite(), crees)?;
    tous.sort_by_cached_key(|m| (ordre.get(&m.famille).copied(), m.libelle.to_lowercase()));
    let categorie = || vec![cle!(MetierACreer, statut_conventionnel)];
    tous.iter()
        .map(|m| {
            let de = match crees.iter().find(|c| c.code == m.code) {
                Some(c) => c.metier(),
                None => m.code.metier(&ctx.lu)?,
            };
            let choix = crate::ouverture::Choix::de(&m.code, &m.libelle).sous(Some(m.famille.to_string()));
            Ok(match emplois::MetierCree::copie_non_cadre_a_classer(&de)? {
                true => choix.disant(Some(CATEGORIE_A_CHOISIR.into())).ouvrant(categorie()),
                false => choix,
            })
        })
        .collect()
}

/// Le geste qui modifie le metier cree `m`, ses cases montrant ce qu'il dit, son classement parmi `classements`
/// (`classements_offerts`) : celui que la DSN declare dans la convention `idcc` de la compagnie
/// (`emplois::FicheDuCatalogue::classement_dans`).
fn geste_qui_modifie(m: &emplois::MetierCree, classements: &[crate::ouverture::Choix], idcc: Option<&droit::fiche::Idcc>) -> GesteDuMetier {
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
    GesteDeRoute::avec_cases(Route::MetierModifie, ChargeDesMetiers { code: Some(m.code.clone()), autres_conventions: None }, MODIFIER, cases, valeurs, choix)
}

// ---------------------------------------------------------------- les metiers

/// Ce que chaque coche de l'ecran des metiers dit, sous le code de son metier : propose ou non.
impl crate::declaration::ValeurDeLaCharge<crate::declaration::ParSaForme> for BTreeMap<emplois::CodeEmploi, bool> {
    const FORME: crate::catalogue::Forme = crate::catalogue::Forme::Objet;
}

charge! {
    /// La charge de `metiers-retenus` : les coches de l'ecran, et s'il montrait les autres conventions (l'ecran rendu le
    /// fait de meme).
    #[derive(Debug)]
    struct MetiersARetenir {
        retenus: BTreeMap<emplois::CodeEmploi, bool> = dit("Métiers", "{code du métier: vrai pour le proposer, faux pour ne plus le proposer} ; un métier absent ne change pas"),
        autres_conventions: bool = dit("Autres conventions aussi", "vrai : l'écran rendu montre tout le catalogue"),
    }
}

/// Ce que rend `metier-modifie` : ce qui est fait ; l'ecran se relit lui-meme.
#[derive(Debug, Serialize)]
struct MetiersEcrits {
    phrase: Phrase,
}

/// PROPOSER OU NE PLUS PROPOSER DES METIERS : chaque coche ecrite ; un metier de la convention decoche se retire, un
/// autre coche s'ajoute. Rien de change n'ecrit rien (« on peut appuyer sur enregistrer comme on veut »).
fn metiers_retenus(ctx: &Contexte, c: MetiersARetenir) -> R<MetiersDuCatalogue> {
    if c.retenus.is_empty() {
        return ecran_des_metiers(ctx, c.autres_conventions, Some("Rien n'a changé.".to_string()));
    }
    let idcc = ctx.entreprise.idcc.dite();
    let catalogue = emplois::catalogue(idcc, ctx.lu.metiers_crees()?)?;
    let mut ecrits = MetiersAjoutes::lire(&ctx.racine)?;
    let mut changes = 0;
    for (code, retenu) in &c.retenus {
        let Some(m) = catalogue.iter().find(|m| m.code == *code) else {
            return Err(refus(format!("Métier hors catalogue : {}.", code)));
        };
        let conv = de_la_convention(m, idcc);
        // Une coche qui dit ce qui est deja ecrit ne change rien : enregistrer sans rien changer n'ecrit rien.
        let deja = !ecrits.retires.contains(code) && (conv || ecrits.codes.contains(code));
        if deja == *retenu {
            continue;
        }
        changes += 1;
        ecrits.codes.retain(|x| x != code);
        ecrits.retires.retain(|x| x != code);
        if *retenu && !conv {
            ecrits.codes.push(code.clone());
        }
        if !*retenu && conv {
            ecrits.retires.push(code.clone());
        }
    }
    if changes == 0 {
        return ecran_des_metiers(ctx, c.autres_conventions, Some("Rien n'a changé.".to_string()));
    }
    ecrits.ecrire(ctx)?;
    let dits = DitsDeLaCompagnie::lire(&ctx.lu)?;
    let fait = format!("Métiers proposés : {}.", deroulant(ctx, &dits)?.len());
    ecran_des_metiers(ctx, c.autres_conventions, Some(fait))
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

/// Ce que rend `metier-cree` : le code du metier cree, et ce qui est fait.
#[derive(Debug, Serialize)]
struct MetierCreeRendu {
    code: emplois::CodeEmploi,
    phrase: Phrase,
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
    ecrire_les_crees(ctx, crees)?;
    let phrase = socle::phrase!(
        "Métier créé : {} ({}), copie de {}, {}. Il se propose dans les cartes ; le reste se modifie sous « Avancé ».",
        c.libelle,
        code,
        de.libelle(),
        if cadre { "cadre" } else { "non cadre" }
    );
    Ok(MetierCreeRendu { code, phrase })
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
        feminin: Option<socle::forme::TexteDit> = dit("Au féminin", "son nom au féminin"),
        emploi: Option<socle::forme::TexteDit> = dit("Emploi déclaré", "le libellé de l'emploi que la DSN déclare (S21.G00.40.006)"),
        pcs_ese: Option<droit::fiche::CodePcsEse> = dit("PCS-ESE", "le code PCS-ESE, quatre caractères (S21.G00.40.004)"),
        code_declare: Option<emplois::CodeEmploi> = dit("Code France Travail", "le code de la nomenclature des emplois du spectacle qu'il déclare (S21.G00.40.005) ; l'annexe et le statut le suivent"),
        statut_conventionnel: Option<droit::fiche::StatutConventionnel> = dit("Classement conventionnel", "le classement que la DSN déclare quand il n'est pas cadre (S21.G00.40.002) : 05, 06 ou 07"),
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
fn metier_modifie(ctx: &Contexte, c: MetierAModifier) -> R<MetiersEcrits> {
    let mut crees = ctx.lu.metiers_crees()?.to_vec();
    if let Some(v) = &c.libelle {
        nom_libre(ctx, &crees, Some(&c.code), v)?;
    }
    let Some(m) = crees.iter_mut().find(|m| m.code == c.code) else {
        return Err(refus(match c.code.numero_cree() {
            Some(_) => format!(concat!("Le métier {} n'est pas dans les métiers de la compagnie : créez-le d'abord dans ", droit::page!(Metiers), "."), c.code),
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
    ecrire_les_crees(ctx, crees)?;
    Ok(MetiersEcrits { phrase })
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
