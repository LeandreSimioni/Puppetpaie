//! L'INDEMNITE KILOMETRIQUE AU BAREME DE L'ADMINISTRATION FISCALE. Les indemnites forfaitaires kilometriques « sont
//! réputées utilisées conformément à leur objet dans les limites fixées par les barèmes kilométriques annuellement
//! publiés par l’administration fiscale » (BOSS, Frais professionnels, § 390,
//! `atelier/reference/sources/boss/boss-frais-professionnels-20261013.txt`). Le bareme (brochure pratique de l'impot sur
//! le revenu, tableaux 5 a 7, `atelier/reference/sources/impots-bareme-kilometrique/` ; `forme_bareme::BaremeKilometrique`)
//! se lit par vehicule, par puissance, selon qu'il est 100 % electrique, sur « la distance annuelle parcourue à titre
//! professionnel ». Le moteur paie le bareme : sur une ligne, ce que le bareme donne aux kilometres de l'annee jusqu'a
//! elle comprise, moins ce qu'il donne aux kilometres de l'annee avant elle (`indemnite`), les kilometres comptes avec le
//! vehicule de la ligne (`KilometresDeLAnnee`). Payer chaque mois ou tout en decembre revient au meme.

use socle::echec::{Classe, R};
use socle::grandeurs::{Montant, Unites};

use crate::contexte::IdSalarie;
use crate::fiche::{CaseARemplir, CaseSalarie, ChampsSalarie, PuissanceAdministrative, VehiculePersonnel};
use crate::forme_bareme::BaremeKilometrique;

/// Ce que dit la ligne d'un salarie dont la fiche ne dit pas son vehicule ; la case a remplir va a part
/// (`CaseARemplir`).
pub const VEHICULE_A_DIRE: &str = "Il manque son véhicule.";

/// Ce que dit la ligne d'un salarie dont la fiche dit un vehicule dont le tableau distingue les puissances, sans dire la
/// sienne.
pub const PUISSANCE_A_DIRE: &str = "Il manque la puissance de son véhicule.";

/// Ce que dit la ligne d'un salarie dont la fiche dit une puissance d'un autre vehicule que le sien.
pub const PUISSANCE_A_REDIRE: &str = "La puissance de son véhicule n'est pas une de celles de ce véhicule : choisissez-la de nouveau.";

/// LES PUISSANCES D'UN VEHICULE, telles que son tableau les distingue : celles d'une voiture (tableau 5), celles d'une
/// moto (tableau 6) ; un cyclomoteur n'en a pas (tableau 7).
pub fn puissances_de(v: VehiculePersonnel) -> &'static [PuissanceAdministrative] {
    use PuissanceAdministrative as P;
    match v {
        VehiculePersonnel::Voiture => &[P::TroisCvEtMoins, P::QuatreCv, P::CinqCv, P::SixCv, P::SeptCvEtPlus],
        VehiculePersonnel::Moto => &[P::UnOuDeuxCv, P::TroisAQuatreOuCinqCv, P::PlusDeCinqCv],
        VehiculePersonnel::Cyclomoteur => &[],
    }
}

/// LE VEHICULE PERSONNEL D'UN SALARIE, tel que le bareme le lit : son genre, sa puissance quand son tableau en
/// distingue (`puissances_de`), et s'il est 100 % electrique. Il ne se fait que d'une fiche qui le dit entier
/// (`de_la_fiche`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Vehicule {
    genre: VehiculePersonnel,
    puissance: Option<PuissanceAdministrative>,
    electrique: bool,
}

impl Vehicule {
    /// LE VEHICULE QUE DIT LA FICHE `f` (les cases `vehicule_personnel`, `puissance_vehicule`, `vehicule_electrique`, a
    /// un jour), celle du salarie `cle` que l'ecran nomme `nom` ; refus (`Classe::Manque`) : la phrase qui dit ce qui
    /// manque, la case a remplir a part (`CaseARemplir`). Un cyclomoteur ne lit pas de puissance : sa case n'existe pas
    /// pour lui. « 100 % électrique » est une case a cocher : decochee, elle dit non (`droit::fiche::cochee`).
    pub fn de_la_fiche(f: &ChampsSalarie, cle: &IdSalarie, nom: &socle::texte::NomDePersonne) -> R<Vehicule> {
        let manque = |case: CaseSalarie, phrase: &'static str| CaseARemplir::du_salarie(cle, nom, case).refus(Classe::Manque, phrase);
        let Some(genre) = f.vehicule_personnel else {
            return Err(manque(CaseSalarie::VehiculePersonnel, VEHICULE_A_DIRE));
        };
        let electrique = crate::fiche::cochee(f.vehicule_electrique);
        let possibles = puissances_de(genre);
        let puissance = match (possibles.is_empty(), f.puissance_vehicule) {
            (true, _) => None,
            (false, None) => return Err(manque(CaseSalarie::PuissanceVehicule, PUISSANCE_A_DIRE)),
            (false, Some(p)) if possibles.contains(&p) => Some(p),
            (false, Some(_)) => return Err(manque(CaseSalarie::PuissanceVehicule, PUISSANCE_A_REDIRE)),
        };
        Ok(Vehicule { genre, puissance, electrique })
    }
}

/// CE QUE LE BAREME `b` DONNE POUR `d` KILOMETRES DE L'ANNEE avec le vehicule `v` : la formule de la tranche ou tombe
/// `d` (« jusqu'à 5 000 km », « de 5 001 à 20 000 km », « au-delà de 20 000 km »), au centime. INFERENCE : la brochure ne
/// dit pas d'arrondi ; le montant d'une ligne de paie est au centime (`Montant::au_centime`). Une ligne du bareme
/// absente, repetee, ou des tranches qui ne se suivent pas sont un bareme mal livre : refus.
pub fn montant_au_bareme(b: &BaremeKilometrique, v: &Vehicule, d: Unites) -> R<Montant> {
    let mut lignes = b.lignes.iter().filter(|l| l.vehicule == v.genre && l.puissance == v.puissance && l.electrique == v.electrique);
    let nomme = match v.puissance {
        Some(p) => format!("{} {}", v.genre.as_str(), p.as_str()),
        None => v.genre.as_str().to_string(),
    };
    let mal_livre = |quoi: &str| socle::refus!("Le barème kilométrique ({}{}) {} : le signaler au développeur.", nomme, if v.electrique { ", électrique" } else { "" }, quoi);
    let (Some(ligne), None) = (lignes.next(), lignes.next()) else {
        return Err(mal_livre("n'a pas une ligne et une seule"));
    };
    let mut avant: Option<Unites> = None;
    for (i, t) in ligne.tranches.iter().enumerate() {
        let derniere = i + 1 == ligne.tranches.len();
        match (t.jusqu_a, derniere) {
            (None, false) => return Err(mal_livre("a une tranche sans fin avant la dernière")),
            (Some(j), _) if avant.is_some_and(|a| j <= a) => return Err(mal_livre("a des tranches qui ne se suivent pas")),
            (Some(j), _) if d > j => avant = Some(j),
            _ => return Ok((d * t.par_km + t.plus).au_centime()),
        }
    }
    Err(mal_livre("n'a pas de tranche pour cette distance"))
}

/// L'INDEMNITE D'UNE LIGNE DE `ici` KILOMETRES, quand l'annee en compte deja `avant` avec le meme vehicule : le bareme
/// aux kilometres de l'annee jusqu'a elle comprise, moins le bareme aux kilometres d'avant elle (`montant_au_bareme`).
pub fn indemnite(b: &BaremeKilometrique, v: &Vehicule, avant: Unites, ici: Unites) -> R<Montant> {
    Ok(montant_au_bareme(b, v, avant + ici)? - montant_au_bareme(b, v, avant)?)
}

/// LES KILOMETRES DE L'ANNEE CIVILE D'UN SALARIE DANS LA COMPAGNIE, VEHICULE PAR VEHICULE : le bareme d'une ligne est
/// celui de son vehicule, sur les kilometres de l'annee faits avec ce vehicule. INFERENCE, avec la decision de l'editeur :
/// la brochure (tableaux 5 a 7) lit « la distance annuelle parcourue à titre professionnel » par vehicule et ne dit rien
/// d'un salarie qui en change dans l'annee ; Leandre (02/12/2026) : « il suffit de dater la modification », le vehicule
/// est une case datee de la fiche, chaque ligne prend celui de son jour, et les kilometres se comptent par vehicule. Deux
/// vehicules que la fiche dit pareils (meme genre, meme puissance, 100 % electrique ou non) se comptent ensemble.
#[derive(Debug, Clone, Default)]
pub struct KilometresDeLAnnee {
    par_vehicule: Vec<(Vehicule, Unites)>,
}

impl KilometresDeLAnnee {
    /// `km` de plus, faits avec `v`.
    pub fn ajouter(&mut self, v: Vehicule, km: Unites) {
        match self.par_vehicule.iter_mut().find(|(x, _)| *x == v) {
            Some((_, deja)) => *deja += km,
            None => self.par_vehicule.push((v, km)),
        }
    }

    /// Ceux de `autre` en plus, vehicule par vehicule.
    pub fn joindre(&mut self, autre: &KilometresDeLAnnee) {
        for (v, km) in &autre.par_vehicule {
            self.ajouter(*v, *km);
        }
    }

    /// Les kilometres faits avec `v` ; aucun : zero.
    pub fn avec(&self, v: &Vehicule) -> Unites {
        let mut total = socle::grandeurs::nulle::<Unites>();
        for (x, km) in &self.par_vehicule {
            if x == v {
                total += *km;
            }
        }
        total
    }
}
