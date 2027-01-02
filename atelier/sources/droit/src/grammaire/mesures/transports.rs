//! LE BAREME KILOMETRIQUE ET LE FORFAIT MOBILITES DURABLES.

use super::loi::LORSQUE;
use super::{notion, Fautes, Rapport};
use crate::fiche::{PuissanceAdministrative, VehiculePersonnel};
use crate::grammaire::seuils::Effet;
use crate::grammaire::{Lecteur, Lu, Regle};
use crate::mots::{TextesDesTransports, TextesDuBaremeKilometrique};
use crate::source::{Fondement, Source};
use socle::echec::R;
use socle::grandeurs::{Coefficient, Kilometres, Montant, Par, Taux};
use socle::valeur_de_texte::Fois;

mesures! {
    /// LES LIMITES DE L'ANNEE D'UN FORFAIT MOBILITES : la sienne, et celle qu'il partage avec l'abonnement.
    pub struct ForfaitMobilites {
        pub par_an: Montant,
        pub avec_l_abonnement: Montant,
    }
    pub struct MajorationDesElectriques {
        pub taux: Taux,
    }
}

/// CE QU'UN KILOMETRE VAUT, et la somme fixe qui s'y ajoute.
#[derive(Debug, Clone, Copy)]
pub struct TarifKilometrique {
    par_km: Par<Montant, Kilometres>,
    plus: Montant,
}

/// LE TARIF D'UN VEHICULE ET D'UNE PUISSANCE, en trois tranches de l'annee.
#[derive(Debug, Clone)]
pub struct LigneKilometrique {
    pub vehicule: VehiculePersonnel,
    pub puissance: Option<PuissanceAdministrative>,
    jusqu_a: [(Kilometres, TarifKilometrique); 2],
    au_dela: TarifKilometrique,
    pub source: Fondement,
}

#[derive(Debug, Clone)]
pub struct BaremeKilometrique {
    pub lignes: Vec<LigneKilometrique>,
    pub majoration_des_electriques: MajorationDesElectriques,
}

#[derive(Debug, Clone)]
pub struct Transports {
    pub forfait_mobilites: ForfaitMobilites,
    pub bareme_kilometrique: BaremeKilometrique,
}

impl BaremeKilometrique {
    /// La ligne de ce vehicule et de cette puissance.
    pub fn ligne(&self, vehicule: VehiculePersonnel, puissance: Option<PuissanceAdministrative>) -> R<&LigneKilometrique> {
        self.lignes.iter().find(|l| l.vehicule == vehicule && l.puissance == puissance).ok_or_else(|| socle::refus!("Le barème kilométrique ne dit pas le tarif de ce véhicule ({}) et de sa puissance.", vehicule.as_str()))
    }
}

impl LigneKilometrique {
    pub fn montant(&self, d: Kilometres) -> Montant {
        let tarif = match self.jusqu_a.iter().find(|(fin, _)| d <= *fin) {
            Some((_, tarif)) => tarif,
            None => &self.au_dela,
        };
        tarif.par_km * d + tarif.plus
    }
}

const VEHICULES: [(&str, VehiculePersonnel); 3] = [("automobile", VehiculePersonnel::Voiture), ("motocyclette", VehiculePersonnel::Moto), ("cyclomoteur", VehiculePersonnel::Cyclomoteur)];

const PUISSANCES: [(&str, PuissanceAdministrative); 8] = [
    ("trois_cv_et_moins", PuissanceAdministrative::TroisCvEtMoins),
    ("quatre_cv", PuissanceAdministrative::QuatreCv),
    ("cinq_cv", PuissanceAdministrative::CinqCv),
    ("six_cv", PuissanceAdministrative::SixCv),
    ("sept_cv_et_plus", PuissanceAdministrative::SeptCvEtPlus),
    ("un_ou_deux_cv", PuissanceAdministrative::UnOuDeuxCv),
    ("trois_quatre_ou_cinq_cv", PuissanceAdministrative::TroisAQuatreOuCinqCv),
    ("plus_de_cinq_cv", PuissanceAdministrative::PlusDeCinqCv),
];

fn nomme<T: Copy>(noms: &[(&'static str, T)], lu: &Lu) -> Option<T> {
    noms.iter().find(|(nom, _)| *lu == notion(nom)).map(|(_, t)| *t)
}

impl Lecteur<'_> {
    pub(super) fn transports(&self, t: &TextesDesTransports, formules: &mut Vec<String>) -> R<Transports> {
        let mut f = Fautes::default();
        let forfait_mobilites = f.note(self.forfait_mobilites(t, formules));
        let bareme_kilometrique = f.note(self.bareme_kilometrique(&t.bareme_kilometrique, formules));
        f.sinon((|| Some(Transports { forfait_mobilites: forfait_mobilites?, bareme_kilometrique: bareme_kilometrique? }))())
    }

    fn forfait_mobilites(&self, t: &TextesDesTransports, formules: &mut Vec<String>) -> R<ForfaitMobilites> {
        let n = notion;
        let prise_en_charge = [Lu::Regle(Regle::Effet(Effet::Exonere)), n("impot"), n("avantage"), n("prise_en_charge"), n("frais"), n("carburant"), n("alimentation"), n("vehicule"), n("electrique"), n("hybride"), n("hydrogene")];
        let par_an = self.selon(&t.forfait_mobilites, &prise_en_charge, formules, |x| {
            let (par_an, du_carburant): (Montant, Montant) = (x.posee(Rapport::AuPlus)?, x.posee(Rapport::AuPlus)?);
            if du_carburant > par_an { Err(x.faute("la limite du carburant dépasse celle dont elle fait partie")) } else { Ok(par_an) }
        })?;
        let cumul = [LORSQUE, n("prise_en_charge"), n("frais"), n("transport_personnel"), n("cumul"), n("avantage"), n("pouvoir"), n("plus_grand_des_montants")];
        let avec_l_abonnement = self.selon(&t.forfait_et_abonnement, &cumul, formules, |x| {
            let _les_deux: Fois = x.posee(Rapport::Vaut)?;
            x.posee(Rapport::Vaut)
        })?;
        let source = Fondement::reunis(vec![&t.forfait_mobilites, &t.forfait_et_abonnement]).ok_or_else(|| socle::fichiers::absent("le texte du forfait mobilités durables"))?;
        Ok(ForfaitMobilites { par_an, avec_l_abonnement, source })
    }

    fn bareme_kilometrique(&self, t: &TextesDuBaremeKilometrique, formules: &mut Vec<String>) -> R<BaremeKilometrique> {
        let n = notion;
        self.selon(&t.distance, &[n("distance")], formules, |_| Ok(()))?;
        let lignes = t.tarifs.sources().into_iter().map(|s| self.ligne_kilometrique(s, formules)).collect::<R<Vec<_>>>()?;
        for (_, v) in VEHICULES {
            let mut lues: Vec<Option<PuissanceAdministrative>> = lignes.iter().filter(|l| l.vehicule == v).map(|l| l.puissance).collect();
            let mut attendues: Vec<Option<PuissanceAdministrative>> = crate::kilometrique::puissances_de(v).iter().copied().map(Some).collect();
            if attendues.is_empty() {
                attendues.push(None);
            }
            for p in &attendues {
                match lues.iter().position(|l| l == p) {
                    Some(i) => drop(lues.remove(i)),
                    None => return Err(socle::refus!("Le barème kilométrique ne dit pas le tarif de chaque puissance ({}).", v.as_str())),
                }
            }
            if !lues.is_empty() {
                return Err(socle::refus!("Le barème kilométrique dit deux fois le tarif d'un véhicule, ou celui d'une puissance inconnue ({}).", v.as_str()));
            }
        }
        let electriques = [n("vehicule"), n("electrique"), n("frais_de_deplacement"), n("majore")];
        let taux = self.selon(&t.electriques, &electriques, formules, |x| x.posee(Rapport::Vaut))?;
        Ok(BaremeKilometrique { lignes, majoration_des_electriques: MajorationDesElectriques { taux, source: t.electriques.clone() } })
    }

    /// Une rangee du tableau, sous le titre et les en-tetes de ses colonnes.
    fn ligne_kilometrique(&self, s: &Source, formules: &mut Vec<String>) -> R<LigneKilometrique> {
        let lus = self.lire(s)?;
        let mal_dite = || self.faute(s, "elle ne dit pas le tarif d'un véhicule en trois tranches");
        let [tarif, vehicule, rangee @ ..] = &lus[..] else { return Err(mal_dite()) };
        if *tarif != notion("tarif") {
            return Err(mal_dite());
        }
        let vehicule = nomme(&VEHICULES, vehicule).ok_or_else(mal_dite)?;
        let (puissance, tranches) = match rangee {
            [titre, p, suite @ ..] if *titre == notion("puissance_administrative") => (Some(nomme(&PUISSANCES, p).ok_or_else(mal_dite)?), suite),
            _ => (None, rangee),
        };
        const PAR_KM: Lu = Lu::Regle(Regle::FoisLaDistance);
        let [Lu::Regle(Regle::Jusqu), Lu::Kilometres(fin_1), d1, Lu::Nombre(km_1), debut, Lu::Kilometres(fin_2), d2, Lu::Nombre(km_2), Lu::Regle(Regle::Plus), Lu::Nombre(plus), Lu::Regle(Regle::AuDelaDe), Lu::Kilometres(au_dela), d3, Lu::Nombre(km_3)] = tranches else {
            return Err(mal_dite());
        };
        let debut = match debut {
            Lu::Kilometres(k) => *k,
            Lu::Nombre(k) => Kilometres::dits(*k),
            _ => return Err(mal_dite()),
        };
        if [d1, d2, d3].into_iter().any(|d| *d != PAR_KM) || debut != *fin_1 + Kilometres::UN || fin_1 >= fin_2 || au_dela != fin_2 {
            return Err(self.faute(s, "ses tranches ne se suivent pas"));
        }
        let euros = |c: &Coefficient| Montant::UN_EURO * *c;
        let tarif = |km: &Coefficient, plus: Montant| TarifKilometrique { par_km: Par::pour_un(euros(km)), plus };
        let virgule = |c: &Coefficient| socle::texte::virgule(*c);
        formules.push(format!(
            "[{}] = jusqu'à {} km : d × {} ; jusqu'à {} km : d × {} + {} ; au-delà : d × {}",
            [Some(vehicule.as_str()), puissance.map(|p| p.as_str())].into_iter().flatten().collect::<Vec<_>>().join(", "),
            socle::texte::virgule(*fin_1),
            virgule(km_1),
            socle::texte::virgule(*fin_2),
            virgule(km_2),
            virgule(plus),
            virgule(km_3)
        ));
        Ok(LigneKilometrique {
            vehicule,
            puissance,
            jusqu_a: [(*fin_1, tarif(km_1, Montant::ZERO)), (*fin_2, tarif(km_2, euros(plus)))],
            au_dela: tarif(km_3, Montant::ZERO),
            source: Fondement::de(vec![s.clone()].into()),
        })
    }
}
