use super::{datee, Pile, TauxDeCotisation};
use crate::grammaire::calculs;
use crate::grammaire::reduction_generale::ValeursDeLaReduction;
use crate::mots::{NomDeCotisation, NomDeDefinition};
use crate::source::{regle, regles, Fondement};
use socle::echec::R;
use socle::grandeurs::{Coefficient, Heures, Montant, Par};
use socle::valeur_de_texte::{Diviseur, NombreFixe, Fois, FractionDeTexte, TauxDUneCase};

socle::noms_fermes! {
    AssietteDuFnal, "assiette du FNAL" {
        Plafonnee = "plafonnee",
        Deplafonnee = "deplafonnee",
    }
}

socle::noms_fermes! {
    SeuilDeSmic, "seuil de SMIC" {
        Maladie = "maladie",
        Famille = "famille",
    }
}

impl AssietteDuFnal {
    pub fn sous_le_seuil() -> AssietteDuFnal {
        AssietteDuFnal::Plafonnee
    }
}

/// TANT DE FOIS LE SMIC, que la phrase d'une cotisation dit.
#[derive(Debug, Clone)]
pub struct EnSmic {
    fois: Coefficient,
    source: Fondement,
}

impl<'de> serde::Deserialize<'de> for EnSmic {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<EnSmic, D::Error> {
        #[derive(serde::Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Ecrite {
            cotisation: NomDeCotisation,
            definition: NomDeDefinition,
        }
        let e = Ecrite::deserialize(d)?;
        let (fois, source) = calculs().and_then(|c| c.revenus_en_smic(&e.cotisation, &e.definition)).map_err(serde::de::Error::custom)?;
        Ok(EnSmic { fois, source })
    }
}

impl socle::valeur_de_texte::Regle for EnSmic {
    fn citations(&self) -> Vec<&str> {
        self.source.citations()
    }
}

regles! {
    pub struct SeuilsDeSmic {
        #[serde(deserialize_with = "datee::regle_facultative")]
        pub maladie: Option<EnSmic>,
        #[serde(deserialize_with = "datee::regle_facultative")]
        pub famille: Option<EnSmic>,
    }
}

impl SeuilsDeSmic {
    pub fn du(&self, seuil: SeuilDeSmic) -> Option<&EnSmic> {
        match seuil {
            SeuilDeSmic::Maladie => self.maladie.as_ref(),
            SeuilDeSmic::Famille => self.famille.as_ref(),
        }
    }
}

regle! {
    pub struct NombreDeLaFormule {
        pub valeur: NombreFixe,
    }
}

regles! {
    pub struct SelonLeFnal {
        pub plafonnee: NombreDeLaFormule,
        pub deplafonnee: NombreDeLaFormule,
    }
}

/// Tmin ET Tdelta QUE LA GRAMMAIRE LIT, au jour du bareme.
fn valeurs_lues<'de, D: serde::Deserializer<'de>>(d: D) -> Result<ValeursDeLaReduction, D::Error> {
    #[derive(serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Ecrite {
        /// Le numero du taux de la contribution au logement.
        taux_du: Coefficient,
    }
    let e = <Ecrite as serde::Deserialize>::deserialize(d)?;
    let jour = datee::jour_lu::<D::Error>()?;
    calculs()
        .and_then(|c| {
            datee::vues(c.jours_de_la_reduction());
            c.valeurs_de_la_reduction(e.taux_du, jour).cloned()
        })
        .map_err(serde::de::Error::custom)
}

regles! {
    pub struct ValeursSelonLeFnal {
        #[serde(deserialize_with = "valeurs_lues")]
        pub plafonnee: ValeursDeLaReduction,
        #[serde(deserialize_with = "valeurs_lues")]
        pub deplafonnee: ValeursDeLaReduction,
    }
}

impl ValeursSelonLeFnal {
    pub fn de(&self, fnal: AssietteDuFnal) -> &ValeursDeLaReduction {
        match fnal {
            AssietteDuFnal::Plafonnee => &self.plafonnee,
            AssietteDuFnal::Deplafonnee => &self.deplafonnee,
        }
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
    pub struct CalculParT {
        pub diviseur: Diviseur<Coefficient>,
        pub plafond: Fois,
    }
}

regles! {
    pub struct FormuleParT {
        pub calcul: CalculParT,
        #[serde(deserialize_with = "datee::regle")]
        pub t: SelonLeFnal,
    }
}

regle! {
    pub struct CalculParTdelta {
        pub fraction: FractionDeTexte,
        pub plafond: Fois,
    }
}

regles! {
    pub struct FormuleParTdelta {
        pub calcul: CalculParTdelta,
        pub valeurs: ValeursSelonLeFnal,
        pub puissance: NombreDeLaFormule,
    }
}

regles! {
    pub enum FormuleDeLaReduction {
        ParT(FormuleParT),
        ParTdelta(FormuleParTdelta),
    }
}

regle! {
    pub struct SmicDeLaReduction {
        pub au: socle::date::Jour,
    }
}

regle! {
    pub struct PointsImputes {
        pub points: TauxDUneCase,
    }
}

regles! {
    pub struct ImputationDeLaReduction {
        #[serde(deserialize_with = "datee::regle")]
        pub agirc_arrco: PointsImputes,
        pub partage: Fondement,
    }
    designe {
        pub chomage: TauxDeCotisation,
    }
}

regle! {
    pub struct MajorationDesCaisses {
        pub fraction: FractionDeTexte,
    }
}

regles! {
    pub struct ReductionDuBareme {
        #[serde(deserialize_with = "datee::regle")]
        pub formule: FormuleDeLaReduction,
        #[serde(deserialize_with = "datee::regle")]
        pub smic: SmicDeLaReduction,
        pub imputation: ImputationDeLaReduction,
        #[serde(deserialize_with = "datee::regle")]
        pub majoration_des_caisses: MajorationDesCaisses,
    }
}

impl ReductionDuBareme {
    pub fn plafond(&self) -> Fois {
        match &self.formule {
            FormuleDeLaReduction::ParT(f) => f.calcul.plafond,
            FormuleDeLaReduction::ParTdelta(f) => f.calcul.plafond,
        }
    }

    pub fn coefficient_maximal(&self, fnal: AssietteDuFnal) -> Coefficient {
        match &self.formule {
            FormuleDeLaReduction::ParT(f) => f.t.de(fnal).valeur.nombre(),
            FormuleDeLaReduction::ParTdelta(f) => f.valeurs.de(fnal).ensemble(),
        }
    }

    pub fn textes(&self, fnal: AssietteDuFnal, caisse: bool) -> Option<Fondement> {
        let mut textes = match &self.formule {
            FormuleDeLaReduction::ParT(f) => vec![&f.calcul.source, &f.t.de(fnal).source],
            FormuleDeLaReduction::ParTdelta(f) => vec![&f.calcul.source, &f.valeurs.de(fnal).source, &f.puissance.source],
        };
        textes.push(&self.smic.source);
        if caisse {
            textes.push(&self.majoration_des_caisses.source);
        }
        Fondement::reunis(textes)
    }
}

impl Pile {
    pub fn smic_de_la_reduction(&self) -> R<Par<Montant, Heures>> {
        match crate::contexte::smic_en_vigueur(&self.smic_horaire, &self.reduction_generale.smic.au) {
            Some((_, smic)) => Ok(smic),
            None => Err(socle::fichiers::absent("smic_horaire")),
        }
    }

    pub fn seuil_de_smic(&self, seuil: SeuilDeSmic) -> R<Coefficient> {
        match self.seuils_de_smic.du(seuil) {
            Some(s) => Ok(s.fois),
            None => Err(socle::fichiers::absent(seuil.nom())),
        }
    }
}
