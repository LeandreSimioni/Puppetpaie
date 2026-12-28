//! CE QU'UN BULLETIN IMPORTE NOMME : le logiciel qui l'a fait, la cotisation ou le regroupement de cotisations d'une de ses
//! lignes, un de ses totaux. La table de lecture des bulletins, le plan comptable et les ecarts connus s'ecrivent par eux.

use crate::forme_bareme::{
    IdDeCotisation, APEC_T1, APEC_T2, AUTRES_1, AUTRES_2, AUTRES_3, AUTRES_4, CCN, CONTRIBUTION_DE_RUPTURE, FCAP, FORFAIT_SOCIAL, PARITARISME, VERSEMENT_MOBILITE,
    VERSEMENT_MOBILITE_ADDITIONNEL, VERSEMENT_MOBILITE_REGIONAL,
};
use socle::echec::R;

crate::cle_opaque! {
    /// LE LOGICIEL DE PAIE D'UN BULLETIN IMPORTE, reconnu a sa signature : une cle de `logiciels` de la table de lecture
    /// des bulletins (`bulletins-lecture-base.json`), ou le notre (`import::bulletin_lu::PUPPETPAIE`). Une cle du logiciel (`droit::cle_opaque!`) ; aucun : un autre
    /// logiciel.
    ///
    /// Logiciel d'un bulletin importé : le logiciel de paie qu'un bulletin importé est reconnu avoir fait, à sa
    /// signature (une clé de `logiciels` de `bulletins-lecture-base.json`). Une clé du logiciel (`droit::cle_opaque!`)
    /// ; aucun : un autre. Que portent un bulletin lu, le bulletin d'une paie versée, ce qu'une page dit d'elle-même
    /// dans le compte rendu de l'import, une comparaison ; l'incident d'un écart d'import l'écrit « autre » quand il
    /// n'y en a pas (`import::ecarts::LogicielDuRapport`, une écriture).
    pub struct LogicielDUnBulletin, "logiciel d'un bulletin";
}

/// CE QUE LA COMPARAISON D'UN BULLETIN IMPORTE NOMME, au grain ou un bulletin l'imprime : une cotisation du bareme, ou
/// un regroupement de cotisations que le modele du bulletin imprime sur une ligne (les contributions que l'employeur
/// paie seul, `autres` ; celles de la convention, `convention` ; les tranches de l'Apec, `apec`), ou un total du
/// bulletin. La cle de `cotisations` de la table de lecture des bulletins ; elle s'ecrit par son texte et se trie comme
/// lui (`as_str`).
///
/// Regroupement de la comparaison : aussi ce que la table de lecture des bulletins dit qu'une ligne de cotisation
/// imprimée est, lu à sa porte : `cotisations` de `bulletins-lecture-base.json` ; ce que la comparaison d'un bulletin
/// importé au calcul nomme, au grain où un bulletin l'imprime : une cotisation du barème
/// (`Cotisation(IdDeCotisation)`), les contributions que l'employeur paie seul (`autres`), celles de la convention
/// (`convention`), les tranches de l'Apec (`apec`), ou un total du bulletin (`Total(TotalDuBulletin)` :
/// `cotisations_salariales`, `cotisations_patronales`, `net_social`, `net_imposable`). Écrit par son texte, trié comme
/// lui ; la clé de `cotisations` de la table de lecture des bulletins. Que portent un écart, la ligne de cotisation
/// qu'un bulletin imprime (`importe::CotisationImprimee.cotisation` : la cotisation d'une paie validée, la cotisation
/// ou le regroupement d'une paie importée), l'incident d'un écart d'import, et les `regroupements` du plan comptable
/// (`autres`, `convention`, `apec` seuls, à part des `lignes`, qui ne prennent que des cotisations).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum RegroupementDeComparaison {
    Cotisation(IdDeCotisation),
    Autres,
    Convention,
    Apec,
    Total(TotalDuBulletin),
}

/// Un total que le bulletin importe imprime et que la comparaison confronte au calcul.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TotalDuBulletin {
    CotisationsSalariales,
    CotisationsPatronales,
    NetSocial,
    NetImposable,
}

impl TotalDuBulletin {
    pub const TOUS: [TotalDuBulletin; 4] = [TotalDuBulletin::CotisationsSalariales, TotalDuBulletin::CotisationsPatronales, TotalDuBulletin::NetSocial, TotalDuBulletin::NetImposable];

    /// Son nom ecrit.
    pub fn cle(self) -> &'static str {
        match self {
            TotalDuBulletin::CotisationsSalariales => "cotisations_salariales",
            TotalDuBulletin::CotisationsPatronales => "cotisations_patronales",
            TotalDuBulletin::NetSocial => "net_social",
            TotalDuBulletin::NetImposable => "net_imposable",
        }
    }

    /// Son nom en mots, tel que l'arrete du 25/02/2016 (le modele du bulletin) le nomme.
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
    /// Les contributions que l'employeur paie seul et que le modele du bulletin agrege dans « Autres charges dues par
    /// l'employeur » (arrete du 25/02/2016, art. 3), quand la ligne n'a pas de part salariale : `Autres`. La caisse des
    /// Conges Spectacles y va aussi au bulletin ; la comparaison ne l'y range que si le bulletin importe ne l'imprime pas
    /// a part (`REPLIS`). Thalie Sante, que la table de lecture des bulletins ne lit pas a part, s'y compare toujours.
    /// Le forfait social aussi, que l'arrete y nomme (« le forfait social »).
    pub const DE_L_EMPLOYEUR_SEUL: [IdDeCotisation; 9] =
        [AUTRES_1, AUTRES_2, AUTRES_3, AUTRES_4, VERSEMENT_MOBILITE, VERSEMENT_MOBILITE_ADDITIONNEL, VERSEMENT_MOBILITE_REGIONAL, FORFAIT_SOCIAL, CONTRIBUTION_DE_RUPTURE];
    /// Les cotisations de la convention (FNAS, FCAP, paritarisme), sur une ligne du modele : `Convention`.
    pub const DE_LA_CONVENTION: [IdDeCotisation; 3] = [CCN, FCAP, PARITARISME];
    /// Les tranches de l'Apec, sur une ligne du modele : `Apec`.
    pub const DE_L_APEC: [IdDeCotisation; 2] = [APEC_T1, APEC_T2];

    /// Son nom ecrit : la cle de la cotisation, ou celle du regroupement ou du total.
    pub fn as_str(&self) -> &str {
        match self {
            RegroupementDeComparaison::Cotisation(id) => id.as_str(),
            RegroupementDeComparaison::Autres => "autres",
            RegroupementDeComparaison::Convention => "convention",
            RegroupementDeComparaison::Apec => "apec",
            RegroupementDeComparaison::Total(t) => t.cle(),
        }
    }

    /// Celui qu'ecrit `texte` : un regroupement ou un total par son nom, sinon la cotisation de cette cle (vide, elle se
    /// refuse).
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
