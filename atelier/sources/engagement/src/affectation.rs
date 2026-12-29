//! L'AFFECTATION SUR UN MEME LIEU DE TRAVAIL (arrete du 4 septembre 2025, art. 5, II,
//! `atelier/reference/sources/dfs/arrete-2025-frais-professionnels/legifrance-arrete-frais-professionnels-20250904-20261130.txt`
//! l. 163-177) : au-dela de trois mois « sur un même lieu de travail de façon continue ou discontinue », la limite d'une
//! indemnite de grand deplacement baisse (`ligne::PalierDAffectation`). Le moteur compte les mois depuis le lieu que la
//! compagnie ecrit au contrat (Leandre, 30/11/2026 : « on va partir du fait que les gens, ils écrivent le lieu ») ; le
//! choix d'une ligne l'emporte (`ligne::Frais::affectation`). Le palier se compte a l'ecriture de la carte et
//! s'ecrit sur chaque jour qu'il touche (`ligne::JourDeLigne::affectation`), seulement quand il baisse la limite.
//!
//! LES JOURS QUI COMPTENT. Le BOSS, Frais professionnels, § 1300 (`atelier/reference/sources/boss/boss-frais-professionnels-20261013.txt`
//! l. 1551-1552) : « La durée de déplacement sur un même chantier ou site s'entend de la durée d'affectation. Cette durée
//! d'affectation prend en compte le cas échéant les périodes de suspension du contrat de travail avec ou sans versement
//! de la rémunération. » Les jours d'un engagement sur un lieu sont donc tous ceux de la periode de son contrat
//! (`Carte::contrat`), suspensions comprises, sur le lieu ecrit au contrat ; un jour qui a son propre lieu de ligne va a
//! ce lieu-la (`lieu_ecrit`, la regle de `Engagement::lieu_de`) ; s'y ajoutent les jours de ses lignes hors de cette
//! periode (un repas ou une nuitee la veille). Ce sont ceux de tous ses engagements valides jusqu'au mois de la paie
//! (`Stock::mois_valides`), et ceux de la carte qui se calcule ; un jour compte une fois par lieu. Un contrat paye au
//! mois ne compte que les jours ou ses lignes de travail ecrivent un lieu : le lieu de son contrat est celui ou il
//! travaille d'habitude (`jours_de_la_carte`).
//!
//! UNE AFFECTATION, ET QUAND LE COMPTE REPART. Le BOSS, § 1300 (l. 1548-1549) : « dont la durée, continue ou discontinue
//! dans un même lieu, n'est pas supérieure à trois mois de date à date » ; il ne dit pas quand des passages discontinus
//! cessent d'etre une meme affectation. DECISION DE L'EDITEUR (D86, sa raison dite a la personne :
//! `quand_le_compte_repart`) : les jours sur un
//! meme lieu forment une affectation tant que deux passages n'y sont pas separes de plus de trois mois de date a date
//! sans y etre ; au-dela, le compte repart a zero (`debut_de_l_affectation`). Aucun texte ne fixe ce seuil.
//!
//! COMMENT LE MOIS SE COMPTE. L'abattement vaut « à compter du 1er jour du quatrième mois », puis « du 1er jour du 25ème
//! mois » (l. 1556, 1559). En attente de validation (`droit::en_attente::DureeSurUnLieu`) : la duree
//! d'une affectation est le temps passe sur le lieu, la somme de ses jours (ceux des contrats, suspensions comprises),
//! mesuree « de date à date » (l. 1549) comme s'ils se suivaient. Le n-ieme jour d'une affectation, compte depuis son
//! premier, tombe au k-ieme mois de date a date : le jour qui est n - 1 jours apres le premier est dans le k-ieme mois
//! revolu (`socle::date::Anciennete::revolue`). Une semaine sur deux pendant six mois fait environ trois mois.
//!
//! UN DEPLACEMENT, PAS LE LIEU HABITUEL. L'affectation est celle d'un deplacement (art. 5, I : « en déplacement
//! professionnel ») : seuls comptent les engagements qui portent un frais de deplacement (`crate::est_un_deplacement` :
//! repas, nuitee, double residence, journee a l'etranger) ; le lieu ou un permanent travaille d'habitude n'en est pas un.

use std::collections::{BTreeMap, BTreeSet};

use droit::contexte::IdSalarie;
use socle::date::{Anciennete, Duree, Jour};
use socle::echec::{refus, R};
use socle::grandeurs::{MontantUnitaire, Taux};
use socle::mois::Mois;
use socle::valeur_de_texte::Rang;

use crate::ligne::{DateDeLigne, PalierDAffectation};
use crate::saisie::Carte;

/// LA CLE D'UN LIEU ECRIT : deux lieux sont le meme quand elle est la meme. C'est la cle de recherche du logiciel
/// (`socle::texte::cle_recherche`) : en minuscules, sans accent, sans ponctuation, les espaces en trop retires (« Théâtre
/// des Feuillants, Dijon » et « theatre des  feuillants dijon » sont un lieu ; « Th. des Feuillants » en est un autre).
/// `None` : un lieu qui n'a ni lettre ni chiffre n'en est pas un.
fn cle_du_lieu(ecrit: &str) -> Option<String> {
    let c = socle::texte::cle_recherche(ecrit);
    (!c.is_empty()).then_some(c)
}

/// LES LIEUX QUE LA COMPAGNIE A DEJA ECRITS, une fois chacun (une cle du lieu, une ecriture) : ceux de toutes ses cartes
/// (`stock::Stock::objets` : la carte de leur premier mois, les faits de leurs mois d'apres, leurs avenants), le lieu de la
/// carte, celui de chaque ligne, celui de chaque jour. Proposer les lieux deja ecrits pendant qu'on en tape un evite
/// d'ecrire le meme lieu de deux facons, qui feraient deux lieux et deux comptes d'affectation (Leandre, 30/11/2026 :
/// « si le lieu qu'on est en train d'écrire il ressemble à un autre, on nous le propose »). DE DEUX ECRITURES D'UN MEME
/// LIEU, LA PLUS FREQUENTE, a egalite la derniere lue : celle que la compagnie ecrit d'habitude, donc celle qui garde ses
/// comptes ensemble ; une ecriture neuve ne la remplace qu'en devenant la plus frequente. Dans l'ordre de leur cle.
fn lieux_ecrits(stock: &crate::stock::Stock) -> R<Vec<String>> {
    // Sous la cle de chaque lieu, chaque ecriture : combien de fois, et la derniere fois lue (son rang de lecture).
    let mut par_cle: BTreeMap<String, BTreeMap<String, (usize, usize)>> = BTreeMap::new();
    let mut rang = 0;
    let mut noter = |ecrit: &str| {
        let ecrit = ecrit.trim();
        if let Some(k) = cle_du_lieu(ecrit) {
            rang += 1;
            let vu = par_cle.entry(k).or_default().entry(ecrit.to_string()).or_insert((0, 0));
            *vu = (vu.0 + 1, rang);
        }
    };
    for o in stock.objets()?.iter() {
        let s = &o.brut.saisie;
        let cartes = std::iter::once(&s.carte).chain(s.faits.values()).chain(s.avenants.iter().map(|a| &a.termes));
        for carte in cartes {
            if let Some(l) = &carte.lieu {
                noter(l);
            }
            for l in carte.lignes() {
                if let Some(x) = l.lieu() {
                    noter(x);
                }
                for d in l.dates().iter().chain(l.planning()) {
                    if let Some(x) = d.lieu() {
                        noter(&x);
                    }
                }
            }
        }
    }
    // Chaque cle a au moins une ecriture : celle qui l'a creee.
    par_cle
        .into_values()
        .map(|ecritures| ecritures.into_iter().max_by_key(|(_, vu)| *vu).map(|(e, _)| e).ok_or_else(|| refus(socle::du_logiciel!("Un lieu sans écriture."))))
        .collect()
}

/// UN LIEU DEJA ECRIT QUI RESSEMBLE A CE QU'ON TAPE (`lieux_qui_ressemblent`) : le lieu tel que la compagnie l'a ecrit
/// (`ecrit`), qu'un clic ecrit tel quel, coupe autour de la partie qui ressemble a ce qu'on tape (`avant`, `tape`,
/// `apres`, qui le refont bout a bout : la liste met `tape` en gras).
///
/// Lieu déjà écrit qui ressemble à ce qu'on tape : le lieu tel que la compagnie l'a écrit, une fois par clé du lieu, la
/// plus fréquente de ses écritures ; coupé autour de la partie qui ressemble, que la liste met en gras ; la
/// ressemblance se juge par la clé du lieu de l'affectation, `engagement::affectation`, la seule.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct LieuQuiRessemble {
    pub ecrit: String,
    pub avant: String,
    pub tape: String,
    pub apres: String,
}

/// LES LIEUX DEJA ECRITS QUI RESSEMBLENT A `tape` (`lieux_ecrits`) : ceux dont la cle du lieu contient la cle de ce qu'on
/// tape (`cle_du_lieu` : sans majuscules, accents ni ponctuation ; « théâtre des f » trouve « Théâtre des Feuillants,
/// 21000 Dijon »). Ce qu'on tape sans lettre ni chiffre ne ressemble a rien : aucun.
pub fn lieux_qui_ressemblent(stock: &crate::stock::Stock, tape: &str) -> R<Vec<LieuQuiRessemble>> {
    let Some(cherche) = cle_du_lieu(tape) else { return Ok(Vec::new()) };
    let mut ressemblent = Vec::new();
    for lieu in lieux_ecrits(stock)? {
        if let Some(l) = coupe_autour(&lieu, &cherche)? {
            ressemblent.push(l);
        }
    }
    Ok(ressemblent)
}

/// LE LIEU `lieu` COUPE AUTOUR DE LA PREMIERE PARTIE DONT LA CLE EST `cherche` ; `None` : sa cle ne la contient pas. La
/// partie se retrouve dans le lieu ecrit par la cle de ses debuts (`cle_du_lieu` de chaque debut du lieu, la meme regle,
/// sans la recopier) : elle commence au caractere qui fait passer la cle au-dela du debut de `cherche` dans la cle du
/// lieu, et finit a celui qui l'atteint, accents qui le suivent compris.
fn coupe_autour(lieu: &str, cherche: &str) -> R<Option<LieuQuiRessemble>> {
    let Some(debut) = cle_du_lieu(lieu).and_then(|cle| cle.find(cherche)) else { return Ok(None) };
    let fin = debut + cherche.len();
    let longueur = |jusqu_a: usize| cle_du_lieu(&lieu[..jusqu_a]).map(|c| c.len());
    let bornes: Vec<usize> = lieu.char_indices().map(|(i, c)| i + c.len_utf8()).collect();
    // La cle d'un debut du lieu est un debut de sa cle : la partie s'y retrouve toujours.
    let introuvable = || refus(socle::du_logiciel!("La partie d'un lieu qui ressemble à ce qui est tapé ne se retrouve pas."));
    let premier = bornes.iter().position(|b| longueur(*b).is_some_and(|n| n > debut)).ok_or_else(introuvable)?;
    let de = if premier == 0 { 0 } else { bornes[premier - 1] };
    let dernier = bornes.iter().position(|b| longueur(*b).is_some_and(|n| n >= fin)).ok_or_else(introuvable)?;
    let mut a = bornes[dernier];
    for c in lieu[a..].chars() {
        if !('\u{300}'..='\u{36f}').contains(&c) {
            break;
        }
        a += c.len_utf8();
    }
    Ok(Some(LieuQuiRessemble { ecrit: lieu.to_string(), avant: lieu[..de].to_string(), tape: lieu[de..a].to_string(), apres: lieu[a..].to_string() }))
}

/// Les lieux que les lignes de travail d'une carte ecrivent, jour par jour (le lieu du jour, sinon celui de sa ligne :
/// `crate::jours_des_lignes`).
fn lieux_du_travail(carte: &Carte) -> BTreeMap<Jour, String> {
    carte.dates().into_iter().filter_map(|d| d.lieu().map(|l| (d.jour(), l.trim().to_string()))).filter(|(_, l)| cle_du_lieu(l).is_some()).collect()
}

/// LE LIEU DU CONTRAT D'UNE CARTE QUI VAUT POUR UN DEPLACEMENT : celui de la carte, sauf pour un contrat paye au mois
/// (`Carte::mensuelle`), dont le lieu est celui ou il travaille d'habitude et pas celui d'un deplacement
/// (`jours_de_la_carte`) ; `None` : aucun n'est ecrit.
fn lieu_du_contrat(carte: &Carte) -> R<Option<String>> {
    Ok(match carte.mensuelle()? {
        true => droit::regles::regles()?.en_attente.lieu_d_un_permanent.lieu.fait(|c| match c {
            droit::en_attente::LieuDuContratAuMois::HabituelDeTravail => None,
        }),
        false => carte.lieu.as_ref().map(|l| l.trim().to_string()).filter(|l| cle_du_lieu(l).is_some()),
    })
}

/// LE LIEU ECRIT AU CONTRAT POUR `jour`, comme `Engagement::lieu_de` le lit : celui des lignes de travail ce jour-la
/// (`travail`), sinon celui du contrat (`lieu_du_contrat`) ; `None` : aucun n'est ecrit.
fn lieu_ecrit(contrat: Option<&str>, travail: &BTreeMap<Jour, String>, jour: &Jour) -> Option<String> {
    match travail.get(jour) {
        Some(l) => Some(l.clone()),
        None => contrat.map(str::to_string),
    }
}

/// LES JOURS D'UNE CARTE JUSQU'AU `jusqu_au`, et leur lieu ecrit : ceux de la periode de son contrat, suspensions
/// comprises (BOSS § 1300, l. 1551-1552), et ceux de ses lignes de travail et de frais de deplacement.
fn jours_de_la_carte(carte: &Carte, regles: &droit::catalogue::Regles, des: Option<Jour>, jusqu_au: Jour) -> R<Vec<(Jour, String)>> {
    let deplacement = |l: &crate::LignePaie| l.frais().is_some_and(|f| crate::est_un_deplacement(&regles.de(&f.rubrique)));
    if !carte.lignes().iter().any(deplacement) {
        return Ok(Vec::new());
    }
    // UN CONTRAT PAYE AU MOIS ne compte que les jours ou une ligne de travail ecrit un lieu (`lieu_ecrit`). Le grand
    // deplacement est celui du salarie « empêché de regagner chaque jour sa résidence habituelle » (arrete du 4 septembre
    // 2025, art. 5, I, 1°, l. 127-130 du texte cite en tete), et les repas se jugent au regard de son « lieu habituel de
    // travail » (art. 3, l. 90 et 103)
    // (`droit::en_attente::LieuDUnPermanent`). Un jour sans lieu de travail ecrit ne compte
    // pas : la limite du I reste la sienne, sauf choix de la ligne (« Durée sur ce lieu », `ligne::Frais::affectation`).
    let travail = lieux_du_travail(carte);
    let mut jours: BTreeSet<Jour> = carte.dates().iter().map(DateDeLigne::jour).collect();
    for l in carte.lignes() {
        if deplacement(l) {
            jours.extend(l.dates().iter().map(DateDeLigne::jour));
        }
    }
    if let Some(contrat) = carte.contrat()? {
        let fin = match contrat.fin() {
            Some(f) if f < jusqu_au => f,
            _ => jusqu_au,
        };
        // Un mois valide ne deroule que ses jours, pas la periode depuis l'embauche.
        let debut = match des {
            Some(d) if d > contrat.debut() => d,
            _ => contrat.debut(),
        };
        if debut <= fin {
            jours.extend(socle::date::Periode::du_au(debut, fin)?.jours());
        }
    }
    lieux_aux_jours(carte, &travail, jours.into_iter().filter(|j| *j <= jusqu_au))
}

/// LES JOURS `jours` DE LA CARTE `carte` QUI ONT UN LIEU ECRIT (`lieu_ecrit`), et ce lieu ; `travail` : les lieux de ses
/// lignes de travail (`lieux_du_travail`). Le lieu du contrat ne se lit que pour un jour qui n'en a pas d'autre.
fn lieux_aux_jours(carte: &Carte, travail: &BTreeMap<Jour, String>, jours: impl IntoIterator<Item = Jour>) -> R<Vec<(Jour, String)>> {
    let mut contrat: Option<Option<String>> = None;
    let mut out = Vec::new();
    for j in jours {
        let du_contrat = match (&contrat, travail.contains_key(&j)) {
            (_, true) => None,
            (Some(c), false) => c.clone(),
            (None, false) => {
                let c = lieu_du_contrat(carte)?;
                contrat = Some(c.clone());
                c
            }
        };
        if let Some(l) = lieu_ecrit(du_contrat.as_deref(), travail, &j) {
            out.push((j, l));
        }
    }
    Ok(out)
}

/// Ajoute des jours, chacun sous la cle de son lieu, ceux des seuls lieux `cles`.
fn poser(par_lieu: &mut BTreeMap<String, BTreeSet<Jour>>, cles: &BTreeSet<String>, jours: impl IntoIterator<Item = (Jour, String)>) {
    for (j, l) in jours {
        if let Some(k) = cle_du_lieu(&l).filter(|k| cles.contains(k)) {
            par_lieu.entry(k).or_default().insert(j);
        }
    }
}

/// LES JOURS DE CHAQUE MOIS VALIDE de l'historique, chacun dans son mois (la vue d'un mois porte le contrat entier).
fn jours_du_mois_valide(v: &crate::stock::MoisValide, regles: &droit::catalogue::Regles) -> R<Vec<(Jour, String)>> {
    Ok(jours_de_la_carte(&v.carte, regles, Some(v.mois.premier_jour()), v.mois.dernier_jour())?.into_iter().filter(|(j, _)| v.mois.contient(j)).collect())
}

/// LES PALIERS QUI BAISSENT LA LIMITE, AUX JOURS `jours` DE LA CARTE `carte` du salarie `salarie`, jusqu'au mois
/// `mois` : le lieu ecrit au contrat chacun de ces jours (`lieux_aux_jours`), et, sur ces seuls lieux, les jours de ses
/// engagements valides (`Stock::mois_valides`, du `stock` que l'ecriture de la carte a lu) et ceux de la carte. LA CARTE
/// NE COMPTE PAS DEUX FOIS : quand l'engagement valide de meme numero de contrat est dans l'historique (sa version
/// ecrite), la carte remplace son mois `mois`, et ses autres mois restent ceux de l'historique ; sinon elle compte tous
/// ses jours jusqu'a la fin du mois. Seul un jour a partir du 4e mois sur son lieu a un palier ; un jour sans lieu ecrit,
/// ou dans les trois premiers mois, n'en a pas : la limite du I est la sienne. `regles` : celles des rubriques.
pub(crate) fn paliers_des_jours(
    stock: &crate::stock::Stock,
    regles: &droit::catalogue::Regles,
    salarie: &IdSalarie,
    carte: &Carte,
    mois: Mois,
    jours: &BTreeSet<Jour>,
) -> R<BTreeMap<Jour, PalierDAffectation>> {
    let travail = lieux_du_travail(carte);
    let lieux: BTreeMap<Jour, String> = lieux_aux_jours(carte, &travail, jours.iter().copied())?.into_iter().collect();
    let cles: BTreeSet<String> = lieux.values().filter_map(|l| cle_du_lieu(l)).collect();
    if cles.is_empty() {
        return Ok(BTreeMap::new());
    }
    let mut par_lieu: BTreeMap<String, BTreeSet<Jour>> = BTreeMap::new();
    let valides = stock.mois_valides(salarie, mois)?;
    let sa_version_ecrite = carte.numero.as_ref().filter(|n| valides.iter().any(|v| v.numero.as_ref() == Some(*n)));
    for v in valides.iter() {
        if sa_version_ecrite.is_some() && v.numero.as_ref() == sa_version_ecrite && v.mois == mois {
            continue;
        }
        poser(&mut par_lieu, &cles, jours_du_mois_valide(v, regles)?);
    }
    let siens = jours_de_la_carte(carte, regles, None, mois.dernier_jour())?;
    match sa_version_ecrite {
        Some(_) => poser(&mut par_lieu, &cles, siens.into_iter().filter(|(j, _)| mois.contient(j))),
        None => poser(&mut par_lieu, &cles, siens),
    }
    let mut out = BTreeMap::new();
    for (j, lieu) in &lieux {
        if let Some(p) = palier_du_jour(&par_lieu, lieu, j)? {
            out.insert(*j, p);
        }
    }
    Ok(out)
}

/// La limite a un palier, telle que l'aide la dit, chiffree sur la limite du I `base` quand la ligne en a une.
fn limite_dite(palier: PalierDAffectation, base: Option<MontantUnitaire>) -> R<String> {
    let montant = match base {
        Some(b) => format!(", {}", socle::texte::euros(palier.limite(b)?)),
        None => String::new(),
    };
    Ok(match palier.part()? {
        None => format!("limite entière{}", montant),
        Some(p) if p == Taux::ZERO => "plus aucun forfait n'est exonéré, seuls les frais réels justifiés le sont".to_string(),
        Some(p) => format!("limite à {} %{}", socle::texte::virgule(p), montant),
    })
}

/// L'AIDE D'UNE LIGNE DE GRAND DEPLACEMENT DONT LE PALIER BAISSE LA LIMITE : la regle (art. 5, II ; au-dela du 60e mois,
/// l. 176-177 : « L'employeur ne peut bénéficier de la déduction pour les périodes d'affectation au-delà du soixantième
/// mois », seuls les frais reels justifies, BOSS, Frais professionnels, § 120), chiffree sur la limite du I `base` quand
/// la ligne en a une, puis le palier de ses jours : celui que la ligne choisit (`choisi`), sinon chaque palier
/// (`paliers`) depuis son premier jour (`None` : la ligne ne dit pas ses jours).
pub(crate) fn aide(paliers: &[(Option<Jour>, PalierDAffectation)], choisi: bool, base: Option<MontantUnitaire>) -> R<String> {
    let regle = &droit::regles::regles()?.affectation_sur_un_lieu;
    let (a, b, c) = (regle.premiere_baisse.depuis.nombre(), regle.seconde_baisse.depuis.nombre(), regle.seconde_baisse.jusqu_au);
    // Une baisse commence au mois qui suit.
    let (premiere, deuxieme) = (Rang::apres(a), Rang::apres(b));
    let dites = match base {
        Some(l) => format!(
            "{} jusqu'au {} mois, {} du {} au {}, {} du {} au {}",
            socle::texte::euros(l),
            Rang::dernier_de(a),
            socle::texte::euros(PalierDAffectation::JusquAuVingtQuatriemeMois.limite(l)?),
            premiere,
            Rang::dernier_de(b),
            socle::texte::euros(PalierDAffectation::JusquAuSoixantiemeMois.limite(l)?),
            deuxieme,
            c
        ),
        None => format!(
            "{} % du {} au {} mois, {} % du {} au {}",
            socle::texte::virgule(regle.premiere_baisse.part),
            premiere,
            Rang::dernier_de(b),
            socle::texte::virgule(regle.seconde_baisse.part),
            deuxieme,
            c
        ),
    };
    let mut phrases = vec![format!(
        "Au-delà de {} sur un même lieu de travail, continus ou non, la limite d'un grand déplacement baisse : {} ; au-delà du {} mois, plus aucun forfait n'est exonéré, seuls les frais réels justifiés le sont (la facture de chaque jour, dans le « Détail »).",
        a,
        dites,
        c
    )];
    for (depuis, p) in paliers {
        let limite = limite_dite(*p, base)?;
        phrases.push(match (choisi, depuis) {
            (true, _) => format!("Choisi sous « Durée sur ce lieu » : {}.", limite),
            (false, Some(j)) => format!("À partir du {}, plus de {} sur le lieu écrit au contrat : {}.", j.jj_mm_aaaa(), a, limite),
            (false, None) => format!("Plus de {} sur le lieu écrit au contrat : {}.", a, limite),
        });
    }
    Ok(phrases.join(" "))
}

/// QUAND LE COMPTE D'UNE AFFECTATION REPART, ET POURQUOI, sous le nom de « Durée sur ce lieu » : le choix de l'editeur
/// (`droit::regles::Decisions::absence_du_lieu`), dit comme tel, et la case ou la personne choisit elle-meme.
pub fn quand_le_compte_repart() -> R<String> {
    let regles = droit::regles::regles()?;
    let absence = regles.decisions.absence_du_lieu.absence.nombre();
    let baisse = regles.affectation_sur_un_lieu.premiere_baisse.depuis.nombre();
    Ok(format!(
        "Au même endroit, le compte repart de zéro après plus de {} sans y revenir. Les textes baissent le forfait quand un déplacement se prolonge au-delà de {} au même endroit, ou quand « la mission se poursuit ». Dans le spectacle vivant, chaque contrat d'usage est le plus souvent une nouvelle mission : un autre spectacle, d'autres dates. Aucun texte ne dit quand on repart de zéro : nous avons choisi {}. Si votre situation est différente, choisissez vous-même la durée ici.",
        absence, baisse, absence
    ))
}

/// L'AIDE D'UNE LIGNE QUI CHOISIT UN PALIER SANS ETRE DE GRAND DEPLACEMENT (un repas en petit deplacement) : le choix n'y
/// change rien.
pub(crate) fn aide_hors_grand_deplacement(choisi: PalierDAffectation) -> R<String> {
    Ok(format!(
        "« Durée sur ce lieu » ({}) ne change rien à ce repas : il ne vaut que pour la limite d'un grand déplacement (une nuitée, une double résidence, un repas le jour d'une nuitée ou le lendemain).",
        choisi.dit()?
    ))
}

/// LE PALIER DU JOUR `jour`, sur le lieu `lieu` ecrit ce jour-la, les jours du salarie lieu par lieu (`par_lieu`), quand
/// il baisse la limite (a partir du 4e mois) ; `None` sinon.
fn palier_du_jour(par_lieu: &BTreeMap<String, BTreeSet<Jour>>, lieu: &str, jour: &Jour) -> R<Option<PalierDAffectation>> {
    let Some(cle) = cle_du_lieu(lieu) else {
        return Ok(None);
    };
    // Les jours du lieu jusqu'au jour, lui compris.
    let mut jours: Vec<Jour> = match par_lieu.get(&cle) {
        Some(js) => js.range(..=*jour).copied().collect(),
        None => Vec::new(),
    };
    if jours.last() != Some(jour) {
        jours.push(*jour);
    }
    let premier = debut_de_l_affectation(&jours)?;
    let depuis = jours[premier];
    let comme_suivis = droit::regles::regles()?.en_attente.duree_sur_un_lieu.duree.fait(|c| match c {
        droit::en_attente::JoursSurUnLieu::LaSomme => depuis.apres(Duree::des_jours(jours[premier..].iter().skip(1).copied())),
    })?;
    let mois = Anciennete::revolue(&depuis, &comme_suivis).mois_entiers()?.plus(Duree::UN_MOIS);
    Ok(Some(PalierDAffectation::du_mois(mois)?).filter(|p| *p != PalierDAffectation::TroisPremiersMois))
}

/// LE RANG DU PREMIER JOUR DE L'AFFECTATION QUI FINIT AU DERNIER DE `jours` (tries, sur un meme lieu) : en remontant, la
/// premiere absence de plus de trois mois de date a date la coupe (decision de l'editeur, voir l'en-tete). Deux jours
/// `a` puis `b` sont separes de plus de trois mois quand l'absence, du lendemain de `a` a la veille de `b`, depasse trois
/// mois de date a date : `b` vient apres le jour qui est trois mois apres le lendemain de `a`.
fn debut_de_l_affectation(jours: &[Jour]) -> R<usize> {
    let absence = droit::regles::regles()?.decisions.absence_du_lieu.absence;
    let mut premier = jours.len().saturating_sub(1);
    while premier > 0 {
        let (a, b) = (jours[premier - 1], jours[premier]);
        if b > a.lendemain()?.apres(absence.nombre())? {
            break;
        }
        premier -= 1;
    }
    Ok(premier)
}
