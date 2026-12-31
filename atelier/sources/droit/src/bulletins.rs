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

/// OU LE MODELE RANGE UNE COTISATION.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum PartieDuBulletin {
    Obligatoires,
    Exonerations,
    Facultatives,
}

/// LE MODELE DU BULLETIN, tel que son texte l'ecrit.
#[derive(Clone, Debug)]
pub struct ModeleDuBulletin {
    pub rangees: Vec<RangeeDuModele>,
    pub libelles: LibellesDuBulletin,
    /// La base, le taux, le salarie, l'employeur.
    pub colonnes: [String; 4],
    /// Les rangees du texte ou la paie ne range aucune ligne.
    pub sans_ligne: Vec<String>,
    pub source: crate::source::Fondement,
}

/// Une rangee du modele, et les lignes de la paie qu'elle porte.
#[derive(Clone, Debug, PartialEq)]
pub struct RangeeDuModele {
    /// Aucun : sa ligne garde le sien, sous le titre de son groupe.
    pub libelle: Option<String>,
    pub groupe: Option<String>,
    pub partie: PartieDuBulletin,
    /// Sans base ni taux, elle totalise ses lignes.
    pub totalisee: bool,
    /// Le salarie y a une part.
    pub salarie: bool,
    pub lignes: Vec<IdDeCotisation>,
}

/// Les libelles des autres rangees du modele.
#[derive(Clone, Debug)]
pub struct LibellesDuBulletin {
    pub brut: String,
    pub obligatoires: String,
    pub total_des_obligatoires: String,
    pub exonerations: String,
    pub facultatives: String,
    pub net_social: String,
    pub remboursements: String,
    pub net_avant_impot: String,
    pub impot: String,
    pub cumul_annuel: String,
    pub net_imposable: String,
    pub net_des_heures_exonerees: String,
    pub impot_preleve: String,
    pub net_a_payer: String,
    pub total_verse: String,
}

impl ModeleDuBulletin {
    /// La place de sa rangee ; `seul` : l'employeur la paie seul.
    pub fn place(&self, id: &IdDeCotisation, seul: bool) -> Option<usize> {
        self.rangees.iter().position(|r| r.lignes.contains(id) && (seul || !r.totalisee || r.salarie))
    }
}

impl RegroupementDeComparaison {
    pub fn de_la_cotisation(id: &IdDeCotisation, seul: bool) -> R<Option<RegroupementDeComparaison>> {
        let regles = crate::regles::regles()?;
        let l = &regles.lignes_du_bulletin;
        let avec = |autre: &IdDeCotisation| l.modele.rangees.iter().any(|r| r.lignes.contains(id) && r.lignes.contains(autre));
        Ok(if avec(&crate::forme_bareme::APEC_T2) {
            Some(RegroupementDeComparaison::Apec)
        } else if seul && l.autres_charges.cotisations.contains(id) {
            Some(RegroupementDeComparaison::Autres)
        } else if avec(&crate::forme_bareme::CCN) {
            Some(RegroupementDeComparaison::Convention)
        } else {
            None
        })
    }

    pub fn cotisations(&self) -> R<Vec<IdDeCotisation>> {
        let regles = crate::regles::regles()?;
        let l = &regles.lignes_du_bulletin;
        let avec = |autre: &IdDeCotisation| l.modele.rangees.iter().filter(|r| r.lignes.contains(autre)).flat_map(|r| r.lignes.iter().cloned()).collect();
        Ok(match self {
            RegroupementDeComparaison::Cotisation(id) => vec![id.clone()],
            RegroupementDeComparaison::Autres => l.autres_charges.cotisations.clone(),
            RegroupementDeComparaison::Convention => avec(&crate::forme_bareme::CCN),
            RegroupementDeComparaison::Apec => avec(&crate::forme_bareme::APEC_T2),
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
