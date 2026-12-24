//! Configuration › Salariés, Configuration › Spectacles : la liste des fiches d'une sorte, telle que la route la rend,
//! ce qu'on y cherche compris ; une fiche s'ouvre a cote, par la route `fiche`.

use droit::cases_des_fiches;
use serde::Serialize;

use super::{attente_de_la_fiche, ligne_de_la_fiche, temps_de, LigneDeLaFiche};
use crate::catalogue::{Acte, Affiche, Ecran, Fiche, Place, Route, FORME, OPERATION};
use crate::declaration::{charge, dit};
use crate::ecran::{AOuvrir, ApresLeGeste, Archives, CeQueLeRangOuvre, EcranRendu, OuvrirAussi, RangDeLEcran};
use crate::enveloppe::{en_json, Charge, Dite, Porte, Rendu};
use crate::fiches::{ChargeActiver, SorteDeFiche};
use crate::imprevus::{GesteDeRoute, IconeDuGeste};
use crate::temps::TempsDeLaCase;
use crate::{Encart, SansCharge};
use declarations::champs;
use droit::cases_des_fiches::Champ;
use droit::contexte::{Contexte, IdSalarie, IdSpectacle};
use droit::fiche::{CaseDeFiche, CaseSalarie, CaseSpectacle, MotEcrit, NomDeFiche, ValeurDeCase};
use socle::echec::R;
use socle::ecran::EtatDEcran;

const RECHERCHER: Affiche = Affiche::new("Rechercher");
const NE_PLUS_ATTENDRE: Affiche = Affiche::new("Ne plus attendre");
const RELEVER: Affiche = Affiche::new("Relever les fiches");
const OUVRIR_LES_ARCHIVES: Affiche = Affiche::new("Voir les archives");
const FERMER_LES_ARCHIVES: Affiche = Affiche::new("Refermer les archives");
/// Ce que dit la case des archives pendant qu'on y glisse une carte.
const LACHER: &str = "Lâchez pour archiver";

/// Ce que rendent les deux listes.
const REND: &str = "apres (poser_l_ecran), l'écran de la liste : encarts (la liste vide, rien de trouvé, les numéros sans titre), gestes (la case où l'on cherche ; pour les salariés, relever les fiches attendues), ouvrir (une fiche neuve, par la route fiche), rangs (une fiche chacun : son nom, ce qui l'identifie et où la recherche l'a trouvée ; sa pastille, qui dit ce que la fiche attend, et à côté (etat) les cases en cause, absentes quand rien ne lui manque ; le geste qui l'archive, ce qu'il ouvre : sa fiche, route fiche, et les anciens numéros d'un spectacle ; les fiches attendues, chacune le geste qui ne l'attend plus), archives (combien, le geste qui les ouvre ou les ferme, et ouvertes leurs rangs, chacun le geste qui le désarchive ; à la recherche, les archivées trouvées)";

/// Les routes de ce module, et leurs fiches.
pub const ROUTES: &[Fiche] = &[
    Fiche {
        route: Route::ListeSalaries,
        geste: "Dire les salariés de la compagnie, ou ceux qu'on cherche.",
        charge: &ListeDemandee::CHARGE,
        exemple: r#"{"chercher":"martin","archives":true}"#,
        rend: REND,
        refus: &[OPERATION, FORME],
        acte: Acte::Lit,
        phrase: 0,
        ecran: Ecran::Rendu(Place::Configuration(droit::page::PageDeLaConfiguration::Salaries)),
    },
    Fiche {
        route: Route::ListeSpectacles,
        geste: "Dire les spectacles de la compagnie, ou ceux qu'on cherche.",
        charge: &ListeDemandee::CHARGE,
        exemple: r#"{"chercher":"grand","archives":true}"#,
        rend: REND,
        refus: &[OPERATION, FORME],
        acte: Acte::Lit,
        phrase: 0,
        ecran: Ecran::Rendu(Place::Configuration(droit::page::PageDeLaConfiguration::Spectacles)),
    },
];

/// Une route de ce module, branchee sur l'enveloppe.
pub fn route(porte: &Porte, charge: &Charge) -> R<Rendu> {
    match porte.route {
        Route::ListeSalaries => en_json(liste::<droit::fiche::FicheSalarieDatee>(porte.ctx, charge.lire()?)?),
        Route::ListeSpectacles => en_json(liste::<droit::fiche::FicheSpectacleDatee>(porte.ctx, charge.lire()?)?),
        autre => Err(crate::enveloppe::route_inconnue(autre.nom())),
    }
}

charge! {
    /// La charge des deux listes : ce qu'on y cherche, et si les archives sont ouvertes.
    #[derive(Debug)]
    pub(crate) struct ListeDemandee {
        chercher: Option<String> = dit("Rechercher", "des mots, cherchés dans toutes les cases de chaque fiche, archivées comprises, et dans leurs valeurs d'une autre date ; chacun doit s'y trouver ; absent : toute la liste"),
        archives: Option<bool> = dit("Archives ouvertes", "vrai : les fiches archivées aussi, dans archives ; faux, absent ou null : les fiches actives seules"),
    }
}

/// LA CHARGE QUE LA LISTE DONNE A SES ROUTES : elle-meme (ce qu'on cherche, les archives ouvertes ou non), archiver ou desarchiver une
/// fiche, ouvrir une fiche (aucune cle : une neuve), ne plus attendre une fiche demandee, relever les fiches.
#[derive(Debug, Clone, Serialize)]
#[serde(untagged)]
enum ChargeDeLaListe<K: Serialize> {
    Liste {
        #[serde(skip_serializing_if = "Option::is_none")]
        chercher: Option<String>,
        archives: bool,
    },
    Activer(ChargeActiver),
    Fiche {
        nom: NomDeFiche,
        #[serde(skip_serializing_if = "Option::is_none")]
        cle: Option<K>,
    },
    Demande {
        adresse: droit::fiche::Courriel,
    },
    Rien(SansCharge),
}

/// Ce que la case ou l'on cherche montre d'abord : ce qu'on y a tape.
#[derive(Debug, Clone, Default, Serialize)]
struct ValeursDeLaListe {
    #[serde(skip_serializing_if = "Option::is_none")]
    chercher: Option<String>,
}

type GesteDeLaListe<K> = GesteDeRoute<ChargeDeLaListe<K>, ValeursDeLaListe, SansCharge>;
type RangDeLaListe<K> = RangDeLEcran<ChargeDeLaListe<K>, ValeursDeLaListe, SansCharge>;

/// La reponse des deux listes.
///
/// La liste des salariés ou des spectacles, telle que sa route la rend : `liste-salaries`, `liste-spectacles`) : ce
/// qu'on y cherche, les archivées, les fiches attendues ; ce qui est propre à chaque sorte ; la charge qu'elle donne à
/// ses gestes ; ce qu'une ligne lit de sa fiche, la même en tête de la fiche ; `SorteListee` ; `ChargeDeLaListe` ;
/// `ListeDemandee` ; `ValeursDeLaListe` ; `LueDansLaListe` ; `LigneDeLaFiche`.
#[derive(Debug, Serialize)]
pub(crate) struct ListeDesFiches<K: Serialize> {
    apres: ApresLeGeste,
    #[serde(flatten)]
    ecran: EcranRendu<ChargeDeLaListe<K>, CaseDeFiche, ValeursDeLaListe, SansCharge>,
}

impl<K: Serialize> Dite for ListeDesFiches<K> {}

/// CE QUI EST PROPRE A LA LISTE D'UNE SORTE DE FICHE : ses mots, ses fiches, ce que sa ligne dit en titre, et la charge
/// qui l'archive ou l'en sort.
trait SorteListee: SorteDeFiche {
    /// « salarié », « spectacle ».
    const UN: &'static str;
    /// La route qui rend sa liste.
    const ROUTE: Route;
    /// Les cases que le titre de la ligne lit deja : y trouver ce qu'on cherche ne se redit pas.
    fn cases_du_titre() -> Vec<CaseDeFiche>;
    /// Ses fiches, dans l'ordre du dossier.
    fn fiches(ctx: &Contexte) -> Vec<(Self::Cle, Self::Plate)>;
    /// Le titre de sa ligne, tel que sa fiche comblee le dit ; aucun : sa cle le dit.
    fn titre(montree: &Self::Plate) -> Option<String>;
    /// La charge qui l'archive (`actif` faux) ou l'en sort.
    fn activer(cle: &Self::Cle, actif: bool) -> ChargeActiver;
}

impl SorteListee for droit::fiche::FicheSalarieDatee {
    const UN: &'static str = "salarié";
    const ROUTE: Route = Route::ListeSalaries;
    fn cases_du_titre() -> Vec<CaseDeFiche> {
        [CaseSalarie::Nom, CaseSalarie::NomAffichage, CaseSalarie::Prenom, CaseSalarie::PrenomAffichage].into_iter().map(Into::into).collect()
    }
    fn fiches(ctx: &Contexte) -> Vec<(IdSalarie, droit::fiche::ChampsSalarie)> {
        ctx.salaries.iter().map(|(k, v)| (k.clone(), v.champs.clone())).collect()
    }
    /// Le nom en capitales, puis le prenom, chacun sous sa forme lisible d'abord.
    fn titre(m: &droit::fiche::ChampsSalarie) -> Option<String> {
        let lu = |a: CaseSalarie, b: CaseSalarie| mot(m, a.into()).or_else(|| mot(m, b.into()));
        let nom = lu(CaseSalarie::NomAffichage, CaseSalarie::Nom).map(|n| n.to_uppercase());
        let dit = [nom, lu(CaseSalarie::PrenomAffichage, CaseSalarie::Prenom)].into_iter().flatten().collect::<Vec<_>>().join(" ");
        (!dit.is_empty()).then_some(dit)
    }
    fn activer(cle: &IdSalarie, actif: bool) -> ChargeActiver {
        ChargeActiver::Salarie { cle: cle.clone(), actif }
    }
}

impl SorteListee for droit::fiche::FicheSpectacleDatee {
    const UN: &'static str = "spectacle";
    const ROUTE: Route = Route::ListeSpectacles;
    fn cases_du_titre() -> Vec<CaseDeFiche> {
        vec![CaseSpectacle::Titre.into()]
    }
    fn fiches(ctx: &Contexte) -> Vec<(IdSpectacle, droit::fiche::ChampsSpectacle)> {
        ctx.spectacles.iter().map(|(k, v)| (k.clone(), v.clone())).collect()
    }
    fn titre(m: &droit::fiche::ChampsSpectacle) -> Option<String> {
        mot(m, CaseSpectacle::Titre.into())
    }
    fn activer(cle: &IdSpectacle, actif: bool) -> ChargeActiver {
        ChargeActiver::Spectacle { cle: cle.clone(), actif }
    }
}

/// Un geste de la liste : sa route, sa charge, son libelle ; sans case.
fn geste<K: Serialize>(route: Route, charge: ChargeDeLaListe<K>, libelle: Affiche) -> GesteDeLaListe<K> {
    GesteDeRoute::avec_cases(route, charge, libelle, Vec::new(), ValeursDeLaListe::default(), SansCharge {})
}

/// Le texte de la case `k`, sans ses blancs autour ; vide, aucun.
fn mot<P: droit::fiche::FicheSaisie>(p: &P, k: CaseDeFiche) -> Option<String> {
    p.ecrite(k).mot().map(|t| t.trim().to_string()).filter(|t| !t.is_empty())
}

/// Ce qu'une ligne de la liste a lu de sa fiche.
struct LueDansLaListe<F: SorteDeFiche> {
    cle: F::Cle,
    ligne: LigneDeLaFiche<F::Plate>,
    titre: Option<String>,
    numero: Option<String>,
}

/// LE MOT SOUS LEQUEL ON COMPARE CE QU'ON CHERCHE : sans accents, en minuscules.
fn a_plat(t: &str) -> String {
    champs::sans_accents(t).to_lowercase()
}

/// UNE VALEUR D'UNE FICHE, telle que la recherche la lit : ou on l'a trouvee (le libelle de sa case ; aucun, rien ne
/// se dit), sa case, ce qu'elle dit, a plat, et si elle est d'une autre date que celle du jour.
#[derive(Clone)]
struct Trouvable {
    ou: Option<String>,
    case: CaseDeFiche,
    dit: String,
    a_plat: String,
    ancienne: bool,
}

/// Une date telle que la fiche l'ecrit (2026-07-23), telle qu'on la tape (23/07/2026) ; une autre valeur, aucune.
fn date_tapee(t: &str) -> Option<String> {
    let b = t.as_bytes();
    let forme = b.len() == 10 && b[4] == b'-' && b[7] == b'-' && b.iter().enumerate().all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit());
    forme.then(|| format!("{}/{}/{}", &t[8..10], &t[5..7], &t[..4]))
}

/// LES VALEURS QU'UNE CASE ECRIT, telles qu'elle les ecrit : la sienne, ou chacune de ses parties et de ses elements, a
/// toute profondeur (le nom d'une partie ne se cherche pas) ; un oui-non ni une partie vide ne se cherchent.
fn feuilles(v: &ValeurDeCase, out: &mut Vec<String>) {
    if let Some(parties) = v.cases() {
        for p in parties.iter().filter_map(|(_, p)| p.as_ref()) {
            feuilles(p, out);
        }
    } else if let Some(elements) = v.elements() {
        for e in &elements {
            feuilles(e, out);
        }
    } else if !matches!(v.ecrite(), MotEcrit::OuiNon(_) | MotEcrit::Vide) {
        out.push(v.en_mots());
    }
}

/// LES VALEURS D'UNE FICHE QUE LA RECHERCHE FOUILLE : chaque case de la fiche comblee `montree` (une case a cocher ne se
/// cherche pas), en mots comme la fiche la montre puis chacune des valeurs qu'elle ecrit (`feuilles`), ses formes lisibles d'abord : c'est la
/// premiere trouvee que la ligne cite ; puis ses valeurs d'une autre date (`historique`).
fn trouvables(table: &[Champ], montree: &impl droit::fiche::FicheSaisie, historique: &[TempsDeLaCase<ValeurDeCase>]) -> R<Vec<Trouvable>> {
    // Une forme declaree se cite sous le libelle de la forme lisible dont elle se deduit.
    let ou = |c: &Champ| -> Option<String> {
        let lisible = match c.derive_de.and_then(|d| table.iter().find(|x| x.cle == d)) {
            Some(l) => l,
            None => c,
        };
        (!lisible.libelle.is_empty()).then(|| lisible.libelle.clone())
    };
    let mut out = Vec::new();
    let mut poser = |c: &Champ, v: &ValeurDeCase, ancienne: bool| -> R<()> {
        if matches!(v.ecrite(), MotEcrit::OuiNon(_)) {
            return Ok(());
        }
        let mut brutes = Vec::new();
        feuilles(v, &mut brutes);
        let tapees: Vec<String> = brutes.iter().filter_map(|b| date_tapee(b)).collect();
        // Une valeur faite de parties (la banque, une adresse) ne se cherche que par ses valeurs : ses mots nomment ses
        // parties (« IBAN : … »).
        let structure = v.cases().is_some() || v.elements().is_some_and(|l| l.iter().any(|e| e.cases().is_some()));
        let en_mots = if structure { Vec::new() } else { crate::fiches::valeur_en_mots(Some(c), Some(v.clone()))?.into_iter().collect() };
        let mots = en_mots.into_iter().chain(brutes).chain(tapees);
        for dit in mots {
            if !out.iter().any(|t: &Trouvable| t.case == c.cle && t.dit == dit) {
                out.push(Trouvable { ou: ou(c), case: c.cle, a_plat: a_plat(&dit), dit, ancienne });
            }
        }
        Ok(())
    };
    let lisibles = table.iter().filter(|c| c.derive_de.is_none());
    for c in lisibles.chain(table.iter().filter(|c| c.derive_de.is_some())) {
        if let Some(v) = montree.valeur_ecrite(c.cle) {
            poser(c, &v, false)?;
        }
    }
    for t in historique {
        let crate::temps::CaseDatee::Case(k) = t.champ else { continue };
        let Some(c) = table.iter().find(|c| c.cle == k) else { continue };
        for v in t.autres_valeurs() {
            poser(c, v, true)?;
        }
    }
    Ok(out)
}

/// CE QUE LA RECHERCHE A TROUVE DANS UNE FICHE : chaque mot cherche `mots` (a plat) doit s'y trouver, tel quel ou sans
/// ses espaces (« 2 93 08 » trouve le NIR) ; aucun : la fiche n'est pas trouvee. La premiere valeur trouvee se cite.
fn trouvee<'a>(vs: &'a [Trouvable], mots: &[String]) -> Option<&'a Trouvable> {
    let mut premiere = None;
    for m in mots {
        let serre: String = m.chars().filter(|c| !c.is_whitespace()).collect();
        let v = vs.iter().find(|x| x.a_plat.contains(m.as_str()) || x.a_plat.chars().filter(|c| !c.is_whitespace()).collect::<String>().contains(&serre))?;
        premiere = premiere.or(Some(v));
    }
    premiere
}

/// L'ordre de deux textes facultatifs : le vide d'abord, puis a plat.
fn ordre(a: &Option<String>) -> (bool, String) {
    match a {
        Some(t) => (true, a_plat(t)),
        None => (false, String::new()),
    }
}

/// LA LISTE DES FICHES DE LA SORTE `F` : les actives (les spectacles par titre), chacune sa ligne et ce qu'elle ouvre ;
/// les archivees, dans la case des archives (`ecran::Archives`), qui ne les montre qu'ouverte (`archives`), un spectacle qui ne se joue plus par
/// titre, puis les numeros d'objet sans titre que l'import a lus, du plus recent au plus ancien ; un numero archive du
/// titre d'un spectacle actif se montre sous lui (« anciens numéros »), pas dans les archives. La recherche (`chercher`)
/// fouille toutes les fiches, archivees comprises. Les fiches de salarie demandees et pas encore revenues, sous les
/// salaries. Chaque ligne ne lit que ce qu'elle montre (`ligne_de_la_fiche`) ; l'historique d'une fiche ne se lit que si
/// l'on cherche.
fn liste<F: SorteListee>(ctx: &Contexte, c: ListeDemandee) -> R<ListeDesFiches<F::Cle>> {
    // Les fiches se montrent a la date du jour.
    let du_jour;
    let ctx = if ctx.lue_au == ctx.aujourdhui {
        ctx
    } else {
        du_jour = ctx.au(&ctx.aujourdhui)?;
        &du_jour
    };
    // La case rend ce qu'on y a tape, tel quel ; la recherche le prend sans ses espaces autour.
    let tapee = c.chercher;
    let chercher = tapee.as_deref().map(str::trim).filter(|t| !t.is_empty()).map(str::to_string);
    let archives = c.archives == Some(true);
    let du_titre = F::cases_du_titre();
    let mut lues: Vec<LueDansLaListe<F>> = Vec::new();
    for (cle, plate) in F::fiches(ctx) {
        let ligne = ligne_de_la_fiche::<F>(plate)?;
        let titre = F::titre(&ligne.montree);
        let numero = if F::NOM == NomDeFiche::Spectacle { mot(&ligne.montree, CaseSpectacle::NumeroObjet.into()) } else { None };
        lues.push(LueDansLaListe { cle, ligne, titre, numero });
    }
    // Les numeros d'objet du plus recent au plus ancien, une fiche sans numero apres.
    let numero_desc = |a: &LueDansLaListe<F>, b: &LueDansLaListe<F>| b.numero.cmp(&a.numero);
    let (mut actives, mut archivees): (Vec<_>, Vec<_>) = lues.into_iter().partition(|l| !l.ligne.archivee);
    if F::NOM == NomDeFiche::Spectacle {
        actives.sort_by_cached_key(|l| ordre(&l.titre));
    }
    archivees.sort_by(numero_desc);
    let charge_liste = |chercher: Option<String>, archives: bool| ChargeDeLaListe::Liste { chercher, archives };
    let ouvrir = |l: &LueDansLaListe<F>, dit: String| AOuvrir { dit, route: Route::Fiche, charge: ChargeDeLaListe::Fiche { nom: F::NOM, cle: Some(l.cle.clone()) } };
    // UNE LIGNE PAR FICHE : son nom, ce qui l'identifie, ou la recherche l'a trouvee, ce qu'elle attend, le geste qui
    // l'archive ou la sort des archives, et ce qu'elle ouvre.
    let rang = |l: &LueDansLaListe<F>, trouve: Option<&Trouvable>, anciens: &[&LueDansLaListe<F>], bloc: Option<&str>| -> R<RangDeLaListe<F::Cle>> {
        let titre = match (&l.titre, l.ligne.sans_titre) {
            (_, true) => "titre à compléter".to_string(),
            (Some(t), false) => t.clone(),
            (None, false) => F::cle_dite(&l.cle),
        };
        let mut dit: Vec<String> = Some(l.ligne.quoi_dit.clone()).filter(|q| !q.is_empty()).into_iter().collect();
        if let Some(t) = trouve.filter(|t| !du_titre.contains(&t.case)) {
            if let Some(ou) = &t.ou {
                dit.push(format!("{} : {}{}", ou, t.dit, if t.ancienne { " (valeur d'une autre date)" } else { "" }));
            }
        }
        let attente = attente_de_la_fiche::<F>(ctx, &l.cle, &l.ligne)?;
        let (libelle, icone) = if l.ligne.archivee { (super::DESARCHIVER, IconeDuGeste::Desarchiver) } else { (super::ARCHIVER, IconeDuGeste::Archiver) };
        let activer = geste(Route::ActiverFiche, ChargeDeLaListe::Activer(F::activer(&l.cle, l.ligne.archivee)), libelle).en_icone(icone);
        let aussi = (!anciens.is_empty()).then(|| OuvrirAussi {
            dit: "anciens numéros",
            liens: anciens
                .iter()
                .map(|a| {
                    // Un ancien numero se dit par son numero d'objet ; sans numero, par sa cle.
                    let dit = match &a.numero {
                        Some(n) => n.clone(),
                        None => F::cle_dite(&a.cle),
                    };
                    ouvrir(a, dit)
                })
                .collect(),
        });
        Ok(RangDeLEcran {
            bloc: bloc.map(str::to_string),
            ouvre: Some(CeQueLeRangOuvre::Ouvre { fiche: ouvrir(l, "Ouvrir la fiche".to_string()), aussi }),
            manque: attente.as_ref().map(super::AttenteDeLaFiche::cases),
            pastille: attente.map(|a| a.pastille()),
            gestes: vec![activer],
            ..RangDeLEcran::dit(titre, dit)
        })
    };
    let mut encarts = Vec::new();
    let mut rangs = Vec::new();
    let mut des_archives = None;
    let dit_des_archives = |n: usize| if n == 0 { "Archivés".to_string() } else { format!("Archivés ({})", n) };
    let mut gestes = vec![GesteDeRoute::avec_cases(
        F::ROUTE,
        charge_liste(None, archives),
        RECHERCHER,
        Vec::new(),
        ValeursDeLaListe { chercher: tapee },
        SansCharge {},
    )
    .en_recherche("chercher")];
    if let Some(q) = &chercher {
        // LA RECHERCHE : toutes les fiches, les actives d'abord ; chaque fiche avec ses valeurs d'une autre date.
        let mots: Vec<String> = a_plat(q).split_whitespace().map(str::to_string).collect();
        let table = cases_des_fiches::fiche(F::NOM)?;
        let jour = ctx.aujourdhui;
        let mut trouvees = Vec::new();
        for l in actives.iter().chain(archivees.iter()) {
            let historique = temps_de(F::brute(ctx, Some(&l.cle)), &jour)?;
            let vs = trouvables(&table, &l.ligne.montree, &historique)?;
            if let Some(t) = trouvee(&vs, &mots) {
                trouvees.push((l, t.clone()));
            }
        }
        // Les archivees trouvees viennent dans leur case, comme dans la liste.
        let mut rangees = Vec::new();
        for (l, t) in &trouvees {
            if l.ligne.archivee { &mut rangees } else { &mut rangs }.push(rang(l, Some(t), &[], None)?);
        }
        if !rangees.is_empty() {
            des_archives = Some(Archives { dit: dit_des_archives(rangees.len()), lacher: LACHER, basculer: None, rangs: rangees });
        }
        if trouvees.is_empty() {
            encarts.push(Encart::de(EtatDEcran::Information, "", "Aucune fiche trouvée."));
        }
    } else {
        // UN SPECTACLE, PAS UNE FICHE PAR NUMERO : un numero archive du titre d'un spectacle actif se montre sous lui.
        let titre_a_plat = |l: &LueDansLaListe<F>| l.titre.as_deref().map(|t| a_plat(t).split_whitespace().collect::<Vec<_>>().join(" "));
        let titres_actifs: Vec<Option<String>> = actives.iter().map(titre_a_plat).collect();
        let sous_un_actif = |l: &LueDansLaListe<F>| F::NOM == NomDeFiche::Spectacle && !l.ligne.sans_titre && l.titre.is_some() && titres_actifs.contains(&titre_a_plat(l));
        for l in &actives {
            let anciens: Vec<&LueDansLaListe<F>> = archivees.iter().filter(|a| sous_un_actif(a) && titre_a_plat(a) == titre_a_plat(l)).collect();
            rangs.push(rang(l, None, &anciens, None)?);
        }
        if actives.is_empty() {
            encarts.push(Encart::de(EtatDEcran::Information, "", format!("Aucun {} actif.", F::UN)));
        }
        let mut seules: Vec<&LueDansLaListe<F>> = archivees.iter().filter(|a| !sous_un_actif(a)).collect();
        seules.sort_by(|a, b| a.ligne.sans_titre.cmp(&b.ligne.sans_titre).then_with(|| ordre(&a.titre).cmp(&ordre(&b.titre))).then_with(|| numero_desc(a, b)));
        let mut rangees = Vec::new();
        if archives {
            for l in seules.iter().filter(|a| !a.ligne.sans_titre) {
                rangees.push(rang(l, None, &[], None)?);
            }
            let anonymes: Vec<&&LueDansLaListe<F>> = seules.iter().filter(|a| a.ligne.sans_titre).collect();
            if !anonymes.is_empty() {
                let bloc = format!("Numéros sans titre ({})", anonymes.len());
                if let Some(p) = super::numeros_sans_titre(ctx) {
                    encarts.push(Encart::de(EtatDEcran::Information, "", p));
                }
                for l in anonymes {
                    rangees.push(rang(l, None, &[], Some(&bloc))?);
                }
            }
        }
        if !actives.is_empty() || !seules.is_empty() {
            let basculer = (!seules.is_empty()).then(|| geste(F::ROUTE, charge_liste(None, !archives), if archives { FERMER_LES_ARCHIVES } else { OUVRIR_LES_ARCHIVES }));
            des_archives = Some(Archives { dit: dit_des_archives(seules.len()), lacher: LACHER, basculer, rangs: rangees });
        }
    }
    // LES FICHES DE SALARIE DEMANDEES ET PAS ENCORE REVENUES, sous les salaries : chacune ne s'attend plus d'un geste, et
    // un geste les releve toutes.
    if F::NOM == NomDeFiche::Salarie {
        let attendues = crate::fiches::fiches_attendues(&ctx.racine)?;
        if !attendues.is_empty() {
            let bloc = format!("{} fiche{} en attente", attendues.len(), if attendues.len() > 1 { "s" } else { "" });
            for a in attendues {
                let titre = match &a.prenom {
                    Some(p) => format!("{} — {}", p, a.adresse),
                    None => a.adresse.to_string(),
                };
                let oublier = geste(Route::FicheOublierDemande, ChargeDeLaListe::Demande { adresse: a.adresse.clone() }, NE_PLUS_ATTENDRE);
                rangs.push(RangDeLEcran { bloc: Some(bloc.clone()), gestes: vec![oublier], ..RangDeLEcran::dit(titre, vec![format!("demandée le {}", a.quand.jour().jj_mm_aaaa())]) });
            }
            gestes.push(geste(Route::FichesRelever, ChargeDeLaListe::Rien(SansCharge {}), RELEVER));
        }
    }
    let nouvelle = AOuvrir { dit: format!("+ un {}", F::UN), route: Route::Fiche, charge: ChargeDeLaListe::Fiche { nom: F::NOM, cle: None } };
    let ecran = EcranRendu { encarts, gestes, rangs, archives: des_archives, ouvrir: vec![nouvelle], ..EcranRendu::vide() };
    Ok(ListeDesFiches { apres: ApresLeGeste::PoserLEcran, ecran })
}
