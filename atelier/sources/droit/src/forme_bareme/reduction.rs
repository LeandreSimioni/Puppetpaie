use super::{datee, Pile, TauxDeCotisation};
use crate::grammaire::calculs;
use crate::grammaire::reduction_generale::{RecouvrementDuChomage, ReductionDeLaLoi};
use crate::mots::{NomDeCotisation, NomDeDefinition};
use crate::source::{regles, Fondement};
use socle::conditions::CaisseDesConges;
use socle::echec::R;
use socle::grandeurs::{Coefficient, Heures, Montant, NonNul, Par, Smic};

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

/// LA REDUCTION GENERALE QUE LA GRAMMAIRE LIT, au jour du bareme, et sur quoi elle s'impute.
#[derive(Debug, Clone)]
pub struct ReductionDuBareme {
    pub loi: ReductionDeLaLoi,
    chomage: TauxDeCotisation,
}

impl socle::valeur_de_texte::Regle for ReductionDuBareme {}

impl<'de> serde::Deserialize<'de> for ReductionDuBareme {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<ReductionDuBareme, D::Error> {
        regles! {
            pub struct Ecrite {} designe {
                pub chomage: TauxDeCotisation,
            }
        }
        let e = <Ecrite as serde::Deserialize>::deserialize(d)?;
        let jour = datee::jour_lu::<D::Error>()?;
        let loi = calculs()
            .and_then(|c| {
                datee::vues(c.jours_de_la_reduction());
                c.reduction_de_la_loi(jour).cloned()
            })
            .map_err(serde::de::Error::custom)?;
        Ok(ReductionDuBareme { loi, chomage: e.chomage })
    }
}

impl ReductionDuBareme {
    pub fn coefficient(&self, fnal: AssietteDuFnal, smic: Smic, remuneration: NonNul<Montant>, caisse: CaisseDesConges) -> R<Coefficient> {
        self.loi.coefficient(fnal, smic, remuneration, caisse)
    }

    /// Ce que l'Urssaf, l'assurance chomage et la retraite en recoivent.
    pub fn parts(&self, fnal: AssietteDuFnal, montant: Montant, recouvre: RecouvrementDuChomage) -> R<[Montant; 3]> {
        self.loi.parts(fnal, montant, self.chomage.taux(), recouvre)
    }

    pub fn textes(&self, fnal: AssietteDuFnal, caisse: CaisseDesConges) -> R<Option<Fondement>> {
        self.loi.sources(fnal, caisse)
    }
}

impl Pile {
    pub fn smic_de_la_reduction(&self) -> R<Par<Smic, Heures>> {
        crate::contexte::smic(&self.reduction_generale.loi.smic_au)
    }

    pub fn seuil_de_smic(&self, seuil: SeuilDeSmic) -> R<Coefficient> {
        match self.seuils_de_smic.du(seuil) {
            Some(s) => Ok(s.fois),
            None => Err(socle::fichiers::absent(seuil.nom())),
        }
    }
}
