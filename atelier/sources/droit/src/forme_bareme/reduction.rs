//! LA REDUCTION GENERALE DES COTISATIONS PATRONALES (CSS L. 241-13, D. 241-7), telle que le bareme livre l'ecrit une fois : sa
//! formule, ses nombres, le jour du SMIC qu'elle lit, son partage entre les organismes, chacun avec sa phrase. Les
//! couches de la pile ne disent que qui la doit et sous quels codes elle se declare (`CodesDeLaReductionEnDsn`).

use super::{datee, Pile, TauxDeCotisation};
use crate::source::{regle, regles, Fondement};
use socle::echec::R;
use socle::grandeurs::{Coefficient, Heures, Montant, Par};
use socle::valeur_de_texte::{Diviseur, NombreFixe, Fois, FractionDeTexte, TauxDUneCase};

socle::noms_fermes! {
    /// L'ASSIETTE DU FNAL QUE L'EMPLOYEUR DOIT (CCH L. 813-5) : la reduction generale a un parametre pour chacune.
    ///
    /// Assiette du FNAL : le salaire plafonné sous cinquante salariés, tout le salaire à partir de cinquante.
    AssietteDuFnal, "assiette du FNAL" {
        Plafonnee = "plafonnee",
        Deplafonnee = "deplafonnee",
    }
}

socle::noms_fermes! {
    /// LE SEUIL DE SMIC D'UN TAUX REDUIT, qu'une ligne nomme.
    ///
    /// Seuil de SMIC : la rémunération au-delà de laquelle un taux réduit de 2025 ne s'applique plus.
    SeuilDeSmic, "seuil de SMIC" {
        Maladie = "maladie",
        Famille = "famille",
    }
}

impl AssietteDuFnal {
    /// Celle d'un employeur dont l'effectif n'a franchi aucun seuil.
    pub fn sous_le_seuil() -> AssietteDuFnal {
        AssietteDuFnal::Plafonnee
    }
}

regle! {
    /// Un seuil en nombre de SMIC.
    pub struct EnSmic {
        pub smic: Fois,
    }
}

regles! {
    /// LES SEUILS DE SMIC DES TAUX REDUITS (CSS D. 241-1-2 et D. 241-3-2), abroges au 1er janvier 2026 : une ligne de taux
    /// reduit vaut tant qu'ils valent (`vigueur`).
    pub struct SeuilsDeSmic {
        #[serde(deserialize_with = "datee::regle_facultative")]
        pub maladie: Option<EnSmic>,
        #[serde(deserialize_with = "datee::regle_facultative")]
        pub famille: Option<EnSmic>,
    }
}

impl SeuilsDeSmic {
    /// Le seuil nomme, au jour de la pile ; aucun quand son texte ne vaut plus.
    pub fn du(&self, seuil: SeuilDeSmic) -> Option<&EnSmic> {
        match seuil {
            SeuilDeSmic::Maladie => self.maladie.as_ref(),
            SeuilDeSmic::Famille => self.famille.as_ref(),
        }
    }
}

regle! {
    /// Un nombre de la formule.
    pub struct NombreDeLaFormule {
        pub valeur: NombreFixe,
    }
}

regles! {
    /// Un nombre de la formule, selon le FNAL de l'employeur.
    pub struct SelonLeFnal {
        pub plafonnee: NombreDeLaFormule,
        pub deplafonnee: NombreDeLaFormule,
    }
}

impl SelonLeFnal {
    pub fn de(&self, fnal: AssietteDuFnal) -> &NombreDeLaFormule {
        match fnal {
            AssietteDuFnal::Plafonnee => &self.plafonnee,
            AssietteDuFnal::Deplafonnee => &self.deplafonnee,
        }
    }
}

regle! {
    /// « (T/0,6) × (1,6 × SMIC […] / rémunération […] - 1) ».
    pub struct CalculParT {
        pub diviseur: Diviseur<Coefficient>,
        pub plafond: Fois,
    }
}

regles! {
    /// La formule jusqu'en 2025 : `t` est le coefficient le plus haut.
    pub struct FormuleParT {
        pub calcul: CalculParT,
        #[serde(deserialize_with = "datee::regle")]
        pub t: SelonLeFnal,
    }
}

regle! {
    /// « [(1/2) × (3 × salaire minimum […] / rémunération […] - 1)] » ; la reduction s'annule au plafond.
    pub struct CalculParTdelta {
        pub fraction: FractionDeTexte,
        pub plafond: Fois,
    }
}

regles! {
    /// La formule depuis 2026 : le coefficient le plus haut est `tmin` + `tdelta`.
    pub struct FormuleParTdelta {
        pub calcul: CalculParTdelta,
        pub tmin: NombreDeLaFormule,
        pub tdelta: SelonLeFnal,
        pub puissance: NombreDeLaFormule,
    }
}

regles! {
    /// LA FORMULE DE LA REDUCTION GENERALE, celle du jour.
    pub enum FormuleDeLaReduction {
        ParT(FormuleParT),
        ParTdelta(FormuleParTdelta),
    }
}

regle! {
    /// LE SMIC QUE LA REDUCTION LIT : celui qui s'appliquait `au` jour que le texte dit. Son montant est au SMIC du bareme
    /// (`Pile::smic_horaire`), et nulle part ailleurs.
    pub struct SmicDeLaReduction {
        pub au: socle::date::Jour,
    }
}

regle! {
    /// La part d'un organisme dans la reduction, en points de cotisation.
    pub struct PointsImputes {
        pub points: TauxDUneCase,
    }
}

regles! {
    /// LE PARTAGE DE LA REDUCTION entre les organismes : a chacun, le rapport de ses points au coefficient le plus haut.
    pub struct ImputationDeLaReduction {
        #[serde(deserialize_with = "datee::regle")]
        pub agirc_arrco: PointsImputes,
        pub partage: Fondement,
    }
    designe {
        /// Les points du chomage : le taux de l'employeur au regime general.
        pub chomage: TauxDeCotisation,
    }
}

regle! {
    /// La majoration du coefficient d'un salarie declare a une caisse de conges (CSS D. 241-10, IV).
    pub struct MajorationDesCaisses {
        pub fraction: FractionDeTexte,
    }
}

regles! {
    /// LA REDUCTION GENERALE DU BAREME LIVRE, tout ce que la loi en fixe.
    ///
    /// Réduction générale : sa formule, ses nombres et le SMIC qu'elle lit, écrits une fois au barème.
    pub struct ReductionDuBareme {
        #[serde(deserialize_with = "datee::regle")]
        pub formule: FormuleDeLaReduction,
        #[serde(deserialize_with = "datee::regle")]
        pub smic: SmicDeLaReduction,
        pub imputation: ImputationDeLaReduction,
        #[serde(deserialize_with = "datee::regle")]
        pub majoration_des_caisses: MajorationDesCaisses,
        /// Du coefficient.
        pub arrondi: crate::regles::ArrondiDit,
    }
}

impl ReductionDuBareme {
    /// Le nombre de SMIC ou la reduction s'annule.
    pub fn plafond(&self) -> Fois {
        match &self.formule {
            FormuleDeLaReduction::ParT(f) => f.calcul.plafond,
            FormuleDeLaReduction::ParTdelta(f) => f.calcul.plafond,
        }
    }

    /// Le coefficient le plus haut, dont chaque organisme prend sa part.
    pub fn coefficient_maximal(&self, fnal: AssietteDuFnal) -> Coefficient {
        match &self.formule {
            FormuleDeLaReduction::ParT(f) => f.t.de(fnal).valeur.nombre(),
            FormuleDeLaReduction::ParTdelta(f) => f.tmin.valeur.nombre() + f.tdelta.de(fnal).valeur.nombre(),
        }
    }

    /// Les textes d'une reduction calculee : la formule, le SMIC qu'elle lit, et la majoration quand une `caisse` de conges
    /// l'ouvre.
    pub fn textes(&self, fnal: AssietteDuFnal, caisse: bool) -> Option<Fondement> {
        let mut textes = match &self.formule {
            FormuleDeLaReduction::ParT(f) => vec![&f.calcul.source, &f.t.de(fnal).source],
            FormuleDeLaReduction::ParTdelta(f) => vec![&f.calcul.source, &f.tmin.source, &f.tdelta.de(fnal).source, &f.puissance.source],
        };
        textes.push(&self.smic.source);
        if caisse {
            textes.push(&self.majoration_des_caisses.source);
        }
        Fondement::reunis(textes)
    }
}

impl Pile {
    /// LE SMIC HORAIRE DE LA REDUCTION GENERALE et des seuils de SMIC : celui du bareme, au jour que son texte dit.
    pub fn smic_de_la_reduction(&self) -> R<Par<Montant, Heures>> {
        match crate::contexte::smic_en_vigueur(&self.smic_horaire, &self.reduction_generale.smic.au) {
            Some((_, smic)) => Ok(smic),
            None => Err(socle::fichiers::absent("smic_horaire")),
        }
    }

    /// Le seuil de SMIC qu'une ligne nomme.
    pub fn seuil_de_smic(&self, seuil: SeuilDeSmic) -> R<Fois> {
        match self.seuils_de_smic.du(seuil) {
            Some(s) => Ok(s.smic),
            None => Err(socle::fichiers::absent(seuil.nom())),
        }
    }
}
