use crate::forme_bareme::IdDeCotisation;
use socle::echec::R;

crate::cle_opaque! {
    pub struct LogicielDUnBulletin, "logiciel d'un bulletin";
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum RegroupementDeComparaison {
    Cotisation(IdDeCotisation),
    Autres,
    Convention,
    Apec,
    Total(TotalDuBulletin),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TotalDuBulletin {
    CotisationsSalariales,
    CotisationsPatronales,
    NetSocial,
    NetImposable,
}

impl TotalDuBulletin {
    pub const TOUS: [TotalDuBulletin; 4] = [TotalDuBulletin::CotisationsSalariales, TotalDuBulletin::CotisationsPatronales, TotalDuBulletin::NetSocial, TotalDuBulletin::NetImposable];

    pub fn cle(self) -> &'static str {
        match self {
            TotalDuBulletin::CotisationsSalariales => "cotisations_salariales",
            TotalDuBulletin::CotisationsPatronales => "cotisations_patronales",
            TotalDuBulletin::NetSocial => "net_social",
            TotalDuBulletin::NetImposable => "net_imposable",
        }
    }

    pub fn dit(self) -> &'static str {
        match self {
            TotalDuBulletin::CotisationsSalariales => "le total des cotisations salariales",
            TotalDuBulletin::CotisationsPatronales => "le total des cotisations patronales",
            TotalDuBulletin::NetSocial => "le montant net social",
            TotalDuBulletin::NetImposable => "le net imposable",
        }
    }
}

impl RegroupementDeComparaison {
    pub fn de_la_cotisation(id: &IdDeCotisation, seul: bool) -> R<Option<RegroupementDeComparaison>> {
        let regles = crate::regles::regles()?;
        let l = &regles.lignes_du_bulletin;
        let reunit = |r: &crate::regles::LigneDuBulletin| r.cotisations.contains(id);
        Ok(if reunit(&l.apec) {
            Some(RegroupementDeComparaison::Apec)
        } else if seul && reunit(&l.autres_charges) {
            Some(RegroupementDeComparaison::Autres)
        } else if reunit(&l.convention) {
            Some(RegroupementDeComparaison::Convention)
        } else {
            None
        })
    }

    pub fn cotisations(&self) -> R<Vec<IdDeCotisation>> {
        let regles = crate::regles::regles()?;
        let l = &regles.lignes_du_bulletin;
        Ok(match self {
            RegroupementDeComparaison::Cotisation(id) => vec![id.clone()],
            RegroupementDeComparaison::Autres => l.autres_charges.cotisations.clone(),
            RegroupementDeComparaison::Convention => l.convention.cotisations.clone(),
            RegroupementDeComparaison::Apec => l.apec.cotisations.clone(),
            RegroupementDeComparaison::Total(_) => Vec::new(),
        })
    }

    pub fn as_str(&self) -> &str {
        match self {
            RegroupementDeComparaison::Cotisation(id) => id.as_str(),
            RegroupementDeComparaison::Autres => "autres",
            RegroupementDeComparaison::Convention => "convention",
            RegroupementDeComparaison::Apec => "apec",
            RegroupementDeComparaison::Total(t) => t.cle(),
        }
    }

    pub fn lire(texte: &str) -> R<RegroupementDeComparaison> {
        Ok(match texte {
            "autres" => RegroupementDeComparaison::Autres,
            "convention" => RegroupementDeComparaison::Convention,
            "apec" => RegroupementDeComparaison::Apec,
            _ => match TotalDuBulletin::TOUS.iter().copied().find(|t| t.cle() == texte) {
                Some(t) => RegroupementDeComparaison::Total(t),
                None => RegroupementDeComparaison::Cotisation(IdDeCotisation::lire(texte)?),
            },
        })
    }
}

impl Ord for RegroupementDeComparaison {
    fn cmp(&self, autre: &Self) -> std::cmp::Ordering {
        self.as_str().cmp(autre.as_str())
    }
}

impl PartialOrd for RegroupementDeComparaison {
    fn partial_cmp(&self, autre: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(autre))
    }
}

impl std::fmt::Display for RegroupementDeComparaison {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

impl serde::Serialize for RegroupementDeComparaison {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.as_str())
    }
}

impl<'de> serde::Deserialize<'de> for RegroupementDeComparaison {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let texte = <String as serde::Deserialize>::deserialize(d)?;
        RegroupementDeComparaison::lire(&texte).map_err(|e| serde::de::Error::custom(e.phrase))
    }
}

impl socle::valeur_de_texte::Designation for RegroupementDeComparaison {}
