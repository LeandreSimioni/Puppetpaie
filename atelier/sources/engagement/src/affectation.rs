//! L'AFFECTATION SUR UN MEME LIEU DE TRAVAIL (arrete du 4 septembre 2025, art. 5, II,
//! `atelier/reference/sources/dfs/arrete-2025-frais-professionnels/legifrance-arrete-frais-professionnels-20250904-20261130.txt`
//! l. 163-177) : au-dela de trois mois « sur un même lieu de travail de façon continue ou discontinue », la limite d'une
//! indemnite de grand deplacement baisse (`ligne::PalierDAffectation`). Le moteur compte les mois depuis le lieu que la
//! compagnie ecrit au contrat (Leandre, 30/11/2026 : « on va partir du fait que les gens, ils écrivent le lieu ») ; le
//! choix d'une ligne l'emporte (`ligne::Frais::affectation`).
//!
//! COMMENT IL COMPTE. Le BOSS, Frais professionnels, § 1300 (`atelier/reference/sources/boss/boss-frais-professionnels-20261013.txt`
//! l. 1548-1559) : « limitée aux déplacements dont la durée, continue ou discontinue dans un même lieu, n'est pas
//! supérieure à trois mois de date à date » ; « La durée de déplacement sur un même chantier ou site s'entend de la
//! durée d'affectation » ; l'abattement vaut « à compter du 1er jour du quatrième mois », puis « du 1er jour du 25ème
//! mois ». INFERENCE (aucun texte depose ne dit comment mettre bout a bout des periodes discontinues) : la duree
//! d'affectation sur un lieu est la somme de ses jours, et elle se mesure de date a date comme si ces jours se
//! suivaient. Les jours d'un salarie sur un lieu sont ceux de ses lignes de travail que le contrat met sur ce lieu, et
//! ceux de ses lignes de frais de deplacement (repas, nuitee, double residence) que le lieu du jour y met
//! (`lieu_ecrit`), de tous ses engagements valides jusqu'au mois de la paie, et de la carte qui se calcule ; un jour
//! compte une fois. Le n-ieme jour sur un lieu, compte depuis le premier, tombe au k-ieme mois de date a date : le jour
//! qui est n - 1 jours apres le premier est dans le k-ieme mois revolu (`socle::date::Anciennete::revolue`). Les jours
//! d'entre deux contrats ne comptent pas (« discontinue »).

use std::collections::{BTreeMap, BTreeSet};

use droit::contexte::{Contexte, IdSalarie};
use socle::date::{Anciennete, Duree, Jour};
use socle::echec::{refus, R};
use socle::grandeurs::MontantUnitaire;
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

/// Les lieux que les lignes de travail d'une carte ecrivent, jour par jour (le lieu du jour, sinon celui de sa ligne :
/// `crate::jours_des_lignes`).
fn lieux_du_travail(carte: &Carte) -> BTreeMap<Jour, String> {
    carte.dates().into_iter().filter_map(|d| d.lieu().map(|l| (d.jour(), l.trim().to_string()))).filter(|(_, l)| cle_du_lieu(l).is_some()).collect()
}

/// LE LIEU ECRIT AU CONTRAT POUR `jour`, comme `Engagement::lieu_de` le lit : celui des lignes de travail ce jour-la,
/// sinon celui de la carte ; `None` : aucun n'est ecrit.
fn lieu_ecrit(carte: &Carte, travail: &BTreeMap<Jour, String>, jour: &Jour) -> Option<String> {
    match travail.get(jour) {
        Some(l) => Some(l.clone()),
        None => carte.lieu.as_ref().map(|l| l.trim().to_string()).filter(|l| cle_du_lieu(l).is_some()),
    }
}

/// Les jours d'une carte et leur lieu ecrit : ceux de ses lignes de travail et de ses lignes de frais de deplacement.
fn jours_de_la_carte(carte: &Carte) -> Vec<(Jour, String)> {
    let travail = lieux_du_travail(carte);
    let mut jours: BTreeSet<Jour> = carte.dates().iter().map(DateDeLigne::jour).collect();
    for l in carte.lignes() {
        if l.frais().is_some_and(|f| crate::a_un_lieu(&f.rubrique)) {
            jours.extend(l.dates().iter().map(DateDeLigne::jour));
        }
    }
    jours.into_iter().filter_map(|j| lieu_ecrit(carte, &travail, &j).map(|l| (j, l))).collect()
}

/// LES JOURS D'AFFECTATION D'UN SALARIE, lieu par lieu (sous la cle du lieu, `cle_du_lieu`), et la carte qui se calcule.
pub(crate) struct Affectations<'a> {
    carte: &'a Carte,
    travail: BTreeMap<Jour, String>,
    par_lieu: BTreeMap<String, BTreeSet<Jour>>,
}

/// Ajoute les jours d'une carte.
fn poser(par_lieu: &mut BTreeMap<String, BTreeSet<Jour>>, carte: &Carte) {
    for (j, l) in jours_de_la_carte(carte) {
        if let Some(k) = cle_du_lieu(&l) {
            par_lieu.entry(k).or_default().insert(j);
        }
    }
}

/// LES JOURS D'AFFECTATION DU SALARIE `salarie` jusqu'au mois `mois` : ceux de ses engagements valides de chaque mois
/// depuis son premier engagement, et ceux de la carte `carte` qui se calcule. Comme la paie ne lit, des autres
/// engagements, que ceux qui sont valides (`stock::empreinte_de_saisie`), la saisie de chaque mois lu se note pour ce
/// salarie (`stock::cle_de_saisie`) : qu'un engagement d'un mois d'avant se valide, change de lieu ou s'en retire, la
/// paie se recalcule.
pub(crate) fn affectations<'a>(ctx: &Contexte, salarie: &IdSalarie, carte: &'a Carte, mois: Mois) -> R<Affectations<'a>> {
    let mut par_lieu: BTreeMap<String, BTreeSet<Jour>> = BTreeMap::new();
    let premier = crate::stock::objets(&ctx.racine)?.iter().filter(|o| o.carte().salarie.as_ref() == Some(salarie)).map(crate::stock::Objet::premier_mois).min();
    for m in premier.map(|p| p.jusqu_a(mois)).into_iter().flatten() {
        let Some(s) = crate::stock::vue_et_empreinte(&ctx.racine, m)? else { continue };
        socle::fichiers::noter_lecture(&crate::stock::cle_de_saisie(m, Some(salarie)), socle::fichiers::ValeurLue::Saisie(crate::stock::empreinte_de_saisie(&s.0, Some(salarie))));
        for x in s.0.engagements.iter().filter(|x| x.valide.is_some() && x.salarie.as_ref() == Some(salarie)) {
            poser(&mut par_lieu, x);
        }
    }
    poser(&mut par_lieu, carte);
    Ok(Affectations { carte, travail: lieux_du_travail(carte), par_lieu })
}

/// CE QUE LE MOTEUR RETIENT POUR UN JOUR D'UNE LIGNE DE GRAND DEPLACEMENT, et pourquoi (l'aide de la ligne le dit).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum PalierDuJour {
    /// La ligne le choisit (« Même lieu depuis plus de 3 mois »).
    Choisi(PalierDAffectation),
    /// Le moteur l'a compte : le `mois`-ieme mois sur le lieu `lieu` (tel que le contrat l'ecrit ce jour-la), depuis le
    /// premier jour qu'il y compte (`depuis`).
    Compte { palier: PalierDAffectation, mois: u32, lieu: String, depuis: Jour },
    /// Aucun lieu n'est ecrit pour ce jour : le moteur ne peut pas compter, et la limite reste celle des trois premiers
    /// mois tant que la compagnie n'a ni ecrit le lieu ni choisi (Leandre, 30/11/2026 : « on va partir du fait que les
    /// gens, ils écrivent le lieu »).
    SansLieu,
    /// La ligne ne dit pas ses jours : de meme, rien ne se compte.
    SansJour,
}

impl PalierDuJour {
    fn palier(&self) -> PalierDAffectation {
        match self {
            PalierDuJour::Choisi(p) | PalierDuJour::Compte { palier: p, .. } => *p,
            PalierDuJour::SansLieu | PalierDuJour::SansJour => PalierDAffectation::TroisPremiersMois,
        }
    }

    /// Ce que l'aide de la ligne en dit, avec la limite `limite` a ce palier quand la ligne en a une.
    fn dit(&self, limite: Option<MontantUnitaire>) -> String {
        let montant = |sep: &str| match limite {
            Some(l) => format!("{}{}", sep, socle::texte::euros(l)),
            None => String::new(),
        };
        let a_choisir = "le logiciel ne peut pas compter les mois sur un même lieu, et garde la limite des 3 premiers mois tant que ce n'est pas écrit ou choisi sous « Même lieu depuis plus de 3 mois »";
        match self {
            PalierDuJour::Choisi(p) => format!("Choisi sous « Même lieu depuis plus de 3 mois » : {}{}.", p.dit(), montant(", ")),
            PalierDuJour::Compte { palier, mois, lieu, depuis } => {
                let rang = if *mois == 1 { "1er".to_string() } else { format!("{}e", mois) };
                let limite = match palier {
                    PalierDAffectation::TroisPremiersMois => format!("limite entière{}", montant(", ")),
                    PalierDAffectation::JusquAuVingtQuatriemeMois => format!("limite à 85 %{}", montant(", ")),
                    PalierDAffectation::JusquAuSoixantiemeMois => format!("limite à 70 %{}", montant(", ")),
                    PalierDAffectation::AuDelaDuSoixantiemeMois => "plus rien n'est exonéré".to_string(),
                };
                format!(
                    "{} mois à « {} », compté sur ses jours à ce lieu depuis le {}, tous ses engagements validés compris : {}.",
                    rang,
                    lieu,
                    depuis.jj_mm_aaaa(),
                    limite
                )
            }
            PalierDuJour::SansLieu => format!("Aucun lieu n'est écrit au contrat pour ce jour : {}.", a_choisir),
            PalierDuJour::SansJour => format!("La ligne ne dit pas ses jours : {}.", a_choisir),
        }
    }
}

/// UN PALIER D'UNE LIGNE : le palier, ses jours, et ce que le moteur retient pour le premier d'entre eux.
pub(crate) type PalierDeLaLigne = (PalierDAffectation, Vec<DateDeLigne>, PalierDuJour);

/// L'AIDE D'UNE LIGNE DE GRAND DEPLACEMENT : la regle, chiffree sur sa limite du I (`limite`, quand elle en a une ; a
/// l'etranger, l'indemnite du jour la donne), puis le palier que le moteur retient pour ses jours, et pourquoi.
pub(crate) fn aide(paliers: &[PalierDeLaLigne], limite: Option<MontantUnitaire>) -> String {
    let regle = match limite {
        Some(l) => format!(
            "Au-delà de 3 mois sur un même lieu de travail, continus ou non, la limite d'un grand déplacement baisse (arrêté du 4 septembre 2025, art. 5, II) : {} les 3 premiers mois, {} du 4e au 24e, {} du 25e au 60e, plus rien d'exonéré au-delà.",
            socle::texte::euros(l),
            socle::texte::euros(PalierDAffectation::JusquAuVingtQuatriemeMois.limite(l)),
            socle::texte::euros(PalierDAffectation::JusquAuSoixantiemeMois.limite(l))
        ),
        None => "Au-delà de 3 mois sur un même lieu de travail, continus ou non, la limite d'un grand déplacement baisse (arrêté du 4 septembre 2025, art. 5, II) : 85 % du 4e au 24e mois, 70 % du 25e au 60e, plus rien d'exonéré au-delà.".to_string(),
    };
    let mut phrases = vec![regle];
    for (p, jours, retenu) in paliers {
        let dit = retenu.dit(limite.map(|l| p.limite(l)));
        match jours.first() {
            Some(d) if paliers.len() > 1 => phrases.push(format!("À partir du {} : {}", d.jour().jj_mm_aaaa(), dit)),
            _ => phrases.push(dit),
        }
    }
    phrases.join(" ")
}

impl Affectations<'_> {
    /// LES PALIERS DES JOURS D'UNE LIGNE (`dates`), groupes par palier dans l'ordre de leurs jours, chacun avec ce que le
    /// moteur retient pour le premier d'entre eux : celui que la ligne choisit (`choisi`), sinon celui que le moteur
    /// compte, jour par jour (`palier_du_jour`). Une ligne sans jour n'a que celui qu'elle choisit.
    pub(crate) fn paliers_de_la_ligne(&self, choisi: Option<PalierDAffectation>, dates: &[DateDeLigne]) -> R<Vec<PalierDeLaLigne>> {
        if dates.is_empty() {
            let retenu = match choisi {
                Some(p) => PalierDuJour::Choisi(p),
                None => PalierDuJour::SansJour,
            };
            return Ok(vec![(retenu.palier(), Vec::new(), retenu)]);
        }
        let mut out: Vec<PalierDeLaLigne> = Vec::new();
        for d in dates {
            let retenu = self.palier_du_jour(choisi, &d.jour())?;
            let p = retenu.palier();
            match out.iter_mut().find(|(q, _, _)| *q == p) {
                Some((_, jours, _)) => jours.push(d.clone()),
                None => out.push((p, vec![d.clone()], retenu)),
            }
        }
        Ok(out)
    }

    /// LE PALIER DU JOUR `jour` d'une ligne de la carte : celui que la ligne choisit (`choisi`), sinon celui que le
    /// moteur compte sur le lieu ecrit ce jour-la.
    fn palier_du_jour(&self, choisi: Option<PalierDAffectation>, jour: &Jour) -> R<PalierDuJour> {
        if let Some(p) = choisi {
            return Ok(PalierDuJour::Choisi(p));
        }
        let Some(lieu) = lieu_ecrit(self.carte, &self.travail, jour) else {
            return Ok(PalierDuJour::SansLieu);
        };
        let Some(cle) = cle_du_lieu(&lieu) else {
            return Ok(PalierDuJour::SansLieu);
        };
        // Le rang du jour parmi ceux du lieu, lui compris, et le premier d'entre eux.
        // Le rang du jour parmi ceux du lieu, lui compris, et le premier d'entre eux ; un lieu sans aucun jour compte :
        // le jour est le premier.
        let (rang, depuis) = match self.par_lieu.get(&cle).and_then(|js| js.first().map(|p| (js, *p))) {
            Some((js, premier)) => (js.range(..=*jour).count() + usize::from(!js.contains(jour)), premier.min(*jour)),
            None => (1, *jour),
        };
        let ecart = u32::try_from(rang - 1).map_err(|_| refus("un compte de jours d'affectation trop grand : le signaler au développeur"))?;
        let comme_suivis = depuis.apres(Duree::jours(ecart))?;
        let mois = Anciennete::revolue(&depuis, &comme_suivis).fois_entieres(Anciennete::mois_fixes(1))? + 1;
        let palier = match mois {
            0..=3 => PalierDAffectation::TroisPremiersMois,
            4..=24 => PalierDAffectation::JusquAuVingtQuatriemeMois,
            25..=60 => PalierDAffectation::JusquAuSoixantiemeMois,
            _ => PalierDAffectation::AuDelaDuSoixantiemeMois,
        };
        Ok(PalierDuJour::Compte { palier, mois, lieu, depuis })
    }
}
