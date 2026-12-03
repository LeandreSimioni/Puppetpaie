//! L'AFFECTATION SUR UN MEME LIEU DE TRAVAIL (arrete du 4 septembre 2025, art. 5, II,
//! `atelier/reference/sources/dfs/arrete-2025-frais-professionnels/legifrance-arrete-frais-professionnels-20250904-20261130.txt`
//! l. 163-177) : au-dela de trois mois « sur un même lieu de travail de façon continue ou discontinue », la limite d'une
//! indemnite de grand deplacement baisse (`ligne::PalierDAffectation`). Le moteur compte les mois depuis le lieu que la
//! compagnie ecrit au contrat (Leandre, 30/11/2026 : « on va partir du fait que les gens, ils écrivent le lieu ») ; le
//! choix d'une ligne l'emporte (`ligne::Frais::affectation`), et l'aide dit encore ce que le compte donnait.
//!
//! LES JOURS QUI COMPTENT. Le BOSS, Frais professionnels, § 1300 (`atelier/reference/sources/boss/boss-frais-professionnels-20261013.txt`
//! l. 1551-1552) : « La durée de déplacement sur un même chantier ou site s'entend de la durée d'affectation. Cette durée
//! d'affectation prend en compte le cas échéant les périodes de suspension du contrat de travail avec ou sans versement
//! de la rémunération. » Les jours d'un engagement sur un lieu sont donc tous ceux de la periode de son contrat
//! (`Carte::contrat`), suspensions comprises, sur le lieu ecrit au contrat ; un jour qui a son propre lieu de ligne va a
//! ce lieu-la (`lieu_ecrit`, la regle de `Engagement::lieu_de`) ; s'y ajoutent les jours de ses lignes hors de cette
//! periode (un repas ou une nuitee la veille). Ce sont ceux de tous ses engagements valides jusqu'au mois de la paie
//! (`stock::mois_valides`), et ceux de la carte qui se calcule ; un jour compte une fois par lieu. Un contrat paye au
//! mois n'en compte aucun : le lieu de son contrat est celui ou il travaille d'habitude (`jours_de_la_carte`).
//!
//! UNE AFFECTATION, ET QUAND LE COMPTE REPART. Le BOSS, § 1300 (l. 1548-1549) : « dont la durée, continue ou discontinue
//! dans un même lieu, n'est pas supérieure à trois mois de date à date » ; il ne dit pas quand des passages discontinus
//! cessent d'etre une meme affectation. DECISION DE L'EDITEUR (Leandre, 30/11/2026 : « d'une année sur l'autre ça compte
//! pas », « Discontinue ça voudrait dire une semaine sur deux par exemple », « 3 mois c'est bien ») : les jours sur un
//! meme lieu forment une affectation tant que deux passages n'y sont pas separes de plus de trois mois de date a date
//! sans y etre ; au-dela, le compte repart a zero (`debut_de_l_affectation`). Aucun texte ne fixe ce seuil.
//!
//! COMMENT LE MOIS SE COMPTE. L'abattement vaut « à compter du 1er jour du quatrième mois », puis « du 1er jour du 25ème
//! mois » (l. 1556, 1559). DECISION DE L'EDITEUR (Leandre, 30/11/2026, devant un jour le 1er decembre et un jour le
//! 1er mars au meme theatre : « Mais c'est en jour non ? Si on vient de temps en temps c'est pas 3 mois ») : la duree
//! d'une affectation est le temps passe sur le lieu, la somme de ses jours (ceux des contrats, suspensions comprises),
//! mesuree « de date à date » (l. 1549) comme s'ils se suivaient. Le n-ieme jour d'une affectation, compte depuis son
//! premier, tombe au k-ieme mois de date a date : le jour qui est n - 1 jours apres le premier est dans le k-ieme mois
//! revolu (`socle::date::Anciennete::revolue`). Une semaine sur deux pendant six mois fait environ trois mois.
//!
//! UN DEPLACEMENT, PAS LE LIEU HABITUEL. L'affectation est celle d'un deplacement (art. 5, I : « en déplacement
//! professionnel ») : seuls comptent les engagements qui portent un frais de deplacement (`crate::est_un_deplacement` :
//! repas, nuitee, double residence, journee a l'etranger) ; le lieu ou un permanent travaille d'habitude n'en est pas un.

use std::collections::{BTreeMap, BTreeSet};

use droit::contexte::{Contexte, IdSalarie};
use socle::date::{Anciennete, Duree, Jour};
use socle::echec::{refus, R};
use socle::grandeurs::MontantUnitaire;
use socle::liste::ListeFermee;
use socle::mois::Mois;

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
/// (`stock::objets` : la carte de leur premier mois, les faits de leurs mois d'apres, leurs avenants), le lieu de la
/// carte, celui de chaque ligne, celui de chaque jour. Proposer les lieux deja ecrits pendant qu'on en tape un evite
/// d'ecrire le meme lieu de deux facons, qui feraient deux lieux et deux comptes d'affectation (Leandre, 30/11/2026 :
/// « si le lieu qu'on est en train d'écrire il ressemble à un autre, on nous le propose »). DE DEUX ECRITURES D'UN MEME
/// LIEU, LA PLUS FREQUENTE, a egalite la derniere lue : celle que la compagnie ecrit d'habitude, donc celle qui garde ses
/// comptes ensemble ; une ecriture neuve ne la remplace qu'en devenant la plus frequente. Dans l'ordre de leur cle.
fn lieux_ecrits(racine: &std::path::Path) -> R<Vec<String>> {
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
    for o in crate::stock::objets(racine)?.iter() {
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
        .map(|ecritures| ecritures.into_iter().max_by_key(|(_, vu)| *vu).map(|(e, _)| e).ok_or_else(|| refus("un lieu sans écriture : le signaler au développeur")))
        .collect()
}

/// UN LIEU DEJA ECRIT QUI RESSEMBLE A CE QU'ON TAPE (`lieux_qui_ressemblent`) : le lieu tel que la compagnie l'a ecrit
/// (`ecrit`), qu'un clic ecrit tel quel, coupe autour de la partie qui ressemble a ce qu'on tape (`avant`, `tape`,
/// `apres`, qui le refont bout a bout : la liste met `tape` en gras).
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
pub fn lieux_qui_ressemblent(racine: &std::path::Path, tape: &str) -> R<Vec<LieuQuiRessemble>> {
    let Some(cherche) = cle_du_lieu(tape) else { return Ok(Vec::new()) };
    let mut ressemblent = Vec::new();
    for lieu in lieux_ecrits(racine)? {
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
    let introuvable = || refus("la partie d'un lieu qui ressemble à ce qui est tapé ne se retrouve pas : le signaler au développeur");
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

/// LE LIEU ECRIT AU CONTRAT POUR `jour`, comme `Engagement::lieu_de` le lit : celui des lignes de travail ce jour-la,
/// sinon celui de la carte, sauf pour un contrat paye au mois (`Carte::mensuelle`), dont le lieu est celui ou il
/// travaille d'habitude et pas celui d'un deplacement (`jours_de_la_carte`) ; `None` : aucun n'est ecrit.
fn lieu_ecrit(carte: &Carte, travail: &BTreeMap<Jour, String>, jour: &Jour) -> R<Option<String>> {
    Ok(match travail.get(jour) {
        Some(l) => Some(l.clone()),
        None if carte.mensuelle()? => None,
        None => carte.lieu.as_ref().map(|l| l.trim().to_string()).filter(|l| cle_du_lieu(l).is_some()),
    })
}

/// LES JOURS D'UNE CARTE JUSQU'AU `jusqu_au`, et leur lieu ecrit : ceux de la periode de son contrat, suspensions
/// comprises (BOSS § 1300, l. 1551-1552), et ceux de ses lignes de travail et de frais de deplacement.
fn jours_de_la_carte(carte: &Carte, regles: &droit::catalogue::Regles, des: Option<Jour>, jusqu_au: Jour) -> R<Vec<(Jour, String)>> {
    let deplacement = |l: &crate::LignePaie| l.frais().is_some_and(|f| crate::est_un_deplacement(&regles.de(&f.rubrique)));
    if !carte.lignes().iter().any(deplacement) {
        return Ok(Vec::new());
    }
    // UN CONTRAT PAYE AU MOIS ne compte aucun jour. Le grand deplacement est celui du salarie « empêché de regagner chaque
    // jour sa résidence habituelle » (arrete du 4 septembre 2025, art. 5, I, 1°, l. 127-130 du texte cite en tete), et
    // les repas se jugent au regard de « son lieu habituel de travail » (art. 3, l. 90 et 103) ; INFERENCE : le lieu
    // ecrit au contrat d'un permanent est son lieu habituel de travail, d'ou il part en deplacement, pas le lieu d'un
    // deplacement. Ses lignes de frais n'ecrivent pas de lieu (`ligne::FormeSaisie::Frais`) : le lieu d'un de ses
    // deplacements n'est ecrit nulle part, le moteur ne compte pas sa duree (`Compte::SansLieu`), et la ligne la dit
    // (« Durée sur ce lieu », `ligne::Frais::affectation`).
    if carte.mensuelle()? {
        return Ok(Vec::new());
    }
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
    let mut out = Vec::new();
    for j in jours.into_iter().filter(|j| *j <= jusqu_au) {
        if let Some(l) = lieu_ecrit(carte, &travail, &j)? {
            out.push((j, l));
        }
    }
    Ok(out)
}

/// Ajoute des jours, chacun sous la cle de son lieu.
fn poser(par_lieu: &mut BTreeMap<String, BTreeSet<Jour>>, jours: impl IntoIterator<Item = (Jour, String)>) {
    for (j, l) in jours {
        if let Some(k) = cle_du_lieu(&l) {
            par_lieu.entry(k).or_default().insert(j);
        }
    }
}

/// LES JOURS DE CHAQUE MOIS VALIDE de l'historique, chacun dans son mois (la vue d'un mois porte le contrat entier).
fn jours_du_mois_valide(v: &crate::stock::MoisValide, regles: &droit::catalogue::Regles) -> R<Vec<(Jour, String)>> {
    Ok(jours_de_la_carte(&v.carte, regles, Some(v.mois.premier_jour()), v.mois.dernier_jour())?.into_iter().filter(|(j, _)| v.mois.contient(j)).collect())
}

/// LA LECTURE QUE NOTE UNE PAIE QUI COMPTE UNE AFFECTATION : `affectations <mois> <salarie>`.
fn cle(mois: Mois, salarie: &IdSalarie) -> droit::contexte::CleLue {
    droit::contexte::CleLue::Datee(socle::fichiers::LectureDatee::Affectations { mois, salarie: salarie.clone() })
}

/// L'EMPREINTE DES JOURS DE `salarie` SUR CHAQUE LIEU dans ses engagements valides jusqu'au mois `mois` : ce dont depend
/// une paie qui compte une affectation. Elle ne change que si un de ces jours ou son lieu change : une retouche d'un
/// brouillon, ou d'un engagement valide qui ne touche ni ses jours ni son lieu, ne refait pas ses paies.
pub(crate) fn empreinte(racine: &std::path::Path, mois: Mois, salarie: &IdSalarie) -> R<socle::fichiers::Empreinte> {
    let mut par_lieu: BTreeMap<String, BTreeSet<Jour>> = BTreeMap::new();
    let regles = droit::catalogue::Regles::lire(racine)?;
    for v in crate::stock::mois_valides(racine, salarie, mois)?.iter() {
        poser(&mut par_lieu, jours_du_mois_valide(v, &regles)?);
    }
    Ok(socle::fichiers::Empreinte::des_octets(socle::ecriture::canonique(&par_lieu).as_bytes()))
}

/// LES JOURS D'AFFECTATION D'UN SALARIE, lieu par lieu (sous la cle du lieu, `cle_du_lieu`), et la carte qui se calcule.
pub(crate) struct Affectations<'a> {
    carte: &'a Carte,
    travail: BTreeMap<Jour, String>,
    par_lieu: BTreeMap<String, BTreeSet<Jour>>,
}

/// LES JOURS D'AFFECTATION DU SALARIE `salarie` jusqu'au mois `mois` : ceux de ses engagements valides
/// (`stock::mois_valides`, lus une fois), et ceux de la carte `carte` qui se calcule. LA CARTE NE COMPTE PAS DEUX FOIS :
/// quand l'engagement valide de meme numero de contrat est dans l'historique (sa version ecrite), la carte remplace son
/// mois `mois`, et ses autres mois restent ceux de l'historique ; sinon elle compte tous ses jours jusqu'a la fin du mois.
/// La lecture se note (`affectations <mois> <salarie>`, `empreinte`) : qu'un engagement valide d'un autre mois change de
/// jours ou de lieu, la paie se recalcule.
pub(crate) fn affectations<'a>(ctx: &Contexte, salarie: &IdSalarie, carte: &'a Carte, mois: Mois) -> R<Affectations<'a>> {
    let valides = crate::stock::mois_valides(&ctx.racine, salarie, mois)?;
    socle::fichiers::noter_lecture(&cle(mois, salarie), socle::fichiers::ValeurLue::Empreinte(empreinte(&ctx.racine, mois, salarie)?));
    let sa_version_ecrite = carte.numero.as_ref().filter(|n| valides.iter().any(|v| v.numero.as_ref() == Some(*n)));
    let mut par_lieu: BTreeMap<String, BTreeSet<Jour>> = BTreeMap::new();
    let regles = droit::catalogue::Regles::lire(&ctx.racine)?;
    for v in valides.iter() {
        if sa_version_ecrite.is_some() && v.numero.as_ref() == sa_version_ecrite && v.mois == mois {
            continue;
        }
        poser(&mut par_lieu, jours_du_mois_valide(v, &regles)?);
    }
    let siens = jours_de_la_carte(carte, &regles, None, mois.dernier_jour())?;
    match sa_version_ecrite {
        Some(_) => poser(&mut par_lieu, siens.into_iter().filter(|(j, _)| mois.contient(j))),
        None => poser(&mut par_lieu, siens),
    }
    Ok(Affectations { carte, travail: lieux_du_travail(carte), par_lieu })
}

/// CE QUE LE COMPTE DONNE POUR UN JOUR D'UNE LIGNE DE GRAND DEPLACEMENT.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Compte {
    /// Le `mois`-ieme mois sur le lieu `lieu` (tel que le contrat l'ecrit ce jour-la), dans l'affectation qui commence
    /// le `depuis`.
    Au { palier: PalierDAffectation, mois: u32, lieu: String, depuis: Jour },
    /// Aucun lieu n'est ecrit pour ce jour : le moteur ne peut pas compter, et la limite reste celle des trois premiers
    /// mois tant que la compagnie n'a ni ecrit le lieu ni choisi (Leandre, 30/11/2026 : « on va partir du fait que les
    /// gens, ils écrivent le lieu »).
    SansLieu,
    /// La ligne ne dit pas ses jours : de meme, rien ne se compte.
    SansJour,
}

impl Compte {
    fn palier(&self) -> PalierDAffectation {
        match self {
            Compte::Au { palier, .. } => *palier,
            Compte::SansLieu | Compte::SansJour => PalierDAffectation::TroisPremiersMois,
        }
    }
}

/// CE QUE LE MOTEUR RETIENT POUR UN JOUR D'UNE LIGNE DE GRAND DEPLACEMENT, et pourquoi (l'aide de la ligne le dit).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum PalierDuJour {
    /// La ligne le choisit (« Durée sur ce lieu ») ; le compte se dit a cote, pour que rien ne se cache.
    Choisi(PalierDAffectation, Compte),
    /// Le moteur le compte.
    Compte(Compte),
}

impl PalierDuJour {
    fn palier(&self) -> PalierDAffectation {
        match self {
            PalierDuJour::Choisi(p, _) => *p,
            PalierDuJour::Compte(c) => c.palier(),
        }
    }

    /// Ce que l'aide de la ligne en dit, avec la limite du I `base` quand la ligne en a une.
    fn dit(&self, base: Option<MontantUnitaire>) -> String {
        let a_choisir = "le logiciel ne peut pas compter les mois sur un même lieu, et garde la limite des 3 premiers mois tant que le lieu n'est pas écrit ou que la durée n'est pas choisie sous « Durée sur ce lieu »";
        match self {
            PalierDuJour::Choisi(p, compte) => {
                let donnerait = match compte {
                    Compte::Au { palier, mois, lieu, .. } => format!("le lieu écrit au contrat donnerait le {} mois à « {} », {}", rang(*mois), lieu, limite_dite(*palier, base)),
                    Compte::SansLieu => "aucun lieu n'est écrit au contrat pour ce jour : le logiciel ne pourrait pas compter".to_string(),
                    Compte::SansJour => "la ligne ne dit pas ses jours : le logiciel ne pourrait pas compter".to_string(),
                };
                format!("Choisi sous « Durée sur ce lieu » : {} ; {}.", limite_dite(*p, base), donnerait)
            }
            PalierDuJour::Compte(Compte::Au { palier, mois, lieu, depuis }) => format!(
                "{} mois à « {} », en additionnant les jours passés à ce lieu depuis le {}, premier jour de cette affectation, ses engagements validés en déplacement compris : {}.",
                rang(*mois),
                lieu,
                depuis.jj_mm_aaaa(),
                limite_dite(*palier, base)
            ),
            PalierDuJour::Compte(Compte::SansLieu) => format!("Aucun lieu n'est écrit au contrat pour ce jour : {}.", a_choisir),
            PalierDuJour::Compte(Compte::SansJour) => format!("La ligne ne dit pas ses jours : {}.", a_choisir),
        }
    }
}

/// « 1er », « 7e ».
fn rang(mois: u32) -> String {
    if mois == 1 {
        "1er".to_string()
    } else {
        format!("{}e", mois)
    }
}

/// La limite a un palier, telle que l'aide la dit, chiffree sur la limite du I `base` quand la ligne en a une.
fn limite_dite(palier: PalierDAffectation, base: Option<MontantUnitaire>) -> String {
    let montant = match base {
        Some(b) => format!(", {}", socle::texte::euros(palier.limite(b))),
        None => String::new(),
    };
    match palier {
        PalierDAffectation::TroisPremiersMois => format!("limite entière{}", montant),
        PalierDAffectation::JusquAuVingtQuatriemeMois => format!("limite à 85 %{}", montant),
        PalierDAffectation::JusquAuSoixantiemeMois => format!("limite à 70 %{}", montant),
        PalierDAffectation::AuDelaDuSoixantiemeMois => "plus aucun forfait n'est exonéré, seuls les frais réels justifiés le sont".to_string(),
    }
}

/// UN PALIER D'UNE LIGNE : le palier, ses jours, et ce que le moteur retient pour le premier d'entre eux.
pub(crate) type PalierDeLaLigne = (PalierDAffectation, Vec<DateDeLigne>, PalierDuJour);

/// LA REGLE, telle que l'aide de chaque ligne de grand deplacement la dit : les paliers, chiffres sur sa limite du I
/// (`base`, quand elle en a une ; a l'etranger, l'indemnite du jour la donne) ; au-dela du 60e mois, plus aucun forfait
/// (l'arrete, art. 5, II, l. 176-177 : « L'employeur ne peut bénéficier de la déduction pour les périodes d'affectation
/// au-delà du soixantième mois »), seuls les frais reels justifies (BOSS, frais professionnels, § 120) ; et quand le compte repart (la decision de l'editeur, `debut_de_l_affectation`).
fn regle(base: Option<MontantUnitaire>) -> String {
    let paliers = match base {
        Some(l) => format!(
            "{} les 3 premiers mois, {} du 4e au 24e, {} du 25e au 60e",
            socle::texte::euros(l),
            socle::texte::euros(PalierDAffectation::JusquAuVingtQuatriemeMois.limite(l)),
            socle::texte::euros(PalierDAffectation::JusquAuSoixantiemeMois.limite(l))
        ),
        None => "85 % du 4e au 24e mois, 70 % du 25e au 60e".to_string(),
    };
    format!(
        "Au-delà de 3 mois sur un même lieu de travail, continus ou non, la limite d'un grand déplacement baisse (arrêté du 4 septembre 2025, art. 5, II) : {} ; au-delà du 60e mois, plus aucun forfait n'est exonéré, seuls les frais réels justifiés le sont (« justificatif conservé »). Ce sont les jours passés sur le lieu qui s'additionnent (environ 92 jours font 3 mois), tant que deux passages n'y sont pas séparés de plus de 3 mois ; au-delà, le compte repart à zéro (décision de l'éditeur : aucun texte ne fixe ce seuil).",
        paliers
    )
}

/// L'AIDE D'UNE LIGNE DE GRAND DEPLACEMENT : la regle (`regle`), puis le palier que le moteur retient pour ses jours, et
/// pourquoi.
pub(crate) fn aide(paliers: &[PalierDeLaLigne], base: Option<MontantUnitaire>) -> String {
    let mut phrases = vec![regle(base)];
    for (_, jours, retenu) in paliers {
        let dit = retenu.dit(base);
        match jours.first() {
            Some(d) if paliers.len() > 1 => phrases.push(format!("À partir du {} : {}", d.jour().jj_mm_aaaa(), dit)),
            _ => phrases.push(dit),
        }
    }
    phrases.join(" ")
}

/// L'AIDE D'UNE LIGNE QUI CHOISIT UN PALIER SANS ETRE DE GRAND DEPLACEMENT (un repas en petit deplacement) : le choix n'y
/// change rien.
pub(crate) fn aide_hors_grand_deplacement(choisi: PalierDAffectation) -> R<String> {
    Ok(format!(
        "« Durée sur ce lieu » ({}) ne change rien à ce repas : il ne vaut que pour la limite d'un grand déplacement (une nuitée, une double résidence, un repas le jour d'une nuitée ou le lendemain).",
        choisi.libelle()?
    ))
}

impl Affectations<'_> {
    /// LES PALIERS DES JOURS D'UNE LIGNE (`dates`), groupes par palier dans l'ordre de leurs jours, chacun avec ce que le
    /// moteur retient pour le premier d'entre eux : celui que la ligne choisit (`choisi`), sinon celui que le moteur
    /// compte, jour par jour (`compte_du_jour`).
    pub(crate) fn paliers_de_la_ligne(&self, choisi: Option<PalierDAffectation>, dates: &[DateDeLigne]) -> R<Vec<PalierDeLaLigne>> {
        let retenu = |c: Compte| match choisi {
            Some(p) => PalierDuJour::Choisi(p, c),
            None => PalierDuJour::Compte(c),
        };
        if dates.is_empty() {
            let r = retenu(Compte::SansJour);
            return Ok(vec![(r.palier(), Vec::new(), r)]);
        }
        let mut out: Vec<PalierDeLaLigne> = Vec::new();
        for d in dates {
            let r = retenu(self.compte_du_jour(&d.jour())?);
            let p = r.palier();
            match out.iter_mut().find(|(q, _, _)| *q == p) {
                Some((_, jours, _)) => jours.push(d.clone()),
                None => out.push((p, vec![d.clone()], r)),
            }
        }
        Ok(out)
    }

    /// CE QUE LE COMPTE DONNE POUR LE JOUR `jour` d'une ligne de la carte, sur le lieu ecrit ce jour-la.
    fn compte_du_jour(&self, jour: &Jour) -> R<Compte> {
        let Some(lieu) = lieu_ecrit(self.carte, &self.travail, jour)? else {
            return Ok(Compte::SansLieu);
        };
        let Some(cle) = cle_du_lieu(&lieu) else {
            return Ok(Compte::SansLieu);
        };
        // Les jours du lieu jusqu'au jour, lui compris.
        let mut jours: Vec<Jour> = match self.par_lieu.get(&cle) {
            Some(js) => js.range(..=*jour).copied().collect(),
            None => Vec::new(),
        };
        if jours.last() != Some(jour) {
            jours.push(*jour);
        }
        let premier = debut_de_l_affectation(&jours)?;
        let depuis = jours[premier];
        let presents = u32::try_from(jours.len() - premier - 1).map_err(|_| refus("un compte de jours d'affectation trop grand : le signaler au développeur"))?;
        let comme_suivis = depuis.apres(Duree::jours(presents))?;
        let mois = Anciennete::revolue(&depuis, &comme_suivis).fois_entieres(Anciennete::mois_fixes(1))? + 1;
        let palier = match mois {
            0..=3 => PalierDAffectation::TroisPremiersMois,
            4..=24 => PalierDAffectation::JusquAuVingtQuatriemeMois,
            25..=60 => PalierDAffectation::JusquAuSoixantiemeMois,
            _ => PalierDAffectation::AuDelaDuSoixantiemeMois,
        };
        Ok(Compte::Au { palier, mois, lieu, depuis })
    }
}

/// LE RANG DU PREMIER JOUR DE L'AFFECTATION QUI FINIT AU DERNIER DE `jours` (tries, sur un meme lieu) : en remontant, la
/// premiere absence de plus de trois mois de date a date la coupe (decision de l'editeur, voir l'en-tete). Deux jours
/// `a` puis `b` sont separes de plus de trois mois quand l'absence, du lendemain de `a` a la veille de `b`, depasse trois
/// mois de date a date : `b` vient apres le jour qui est trois mois apres le lendemain de `a`.
fn debut_de_l_affectation(jours: &[Jour]) -> R<usize> {
    let mut premier = jours.len().saturating_sub(1);
    while premier > 0 {
        let (a, b) = (jours[premier - 1], jours[premier]);
        if b > a.apres(Duree::jours(1))?.apres(Duree::mois(3))? {
            break;
        }
        premier -= 1;
    }
    Ok(premier)
}
