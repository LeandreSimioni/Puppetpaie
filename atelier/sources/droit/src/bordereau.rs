//! CE QU'UNE LIGNE DU BORDEREAU URSSAF LIT (`organismes-base.json`, `ctp_urssaf.lignes[]`) : une assiette agregee du
//! bordereau (`assiette`) ou un montant (`montant`). Deux listes fermees, declarees une fois : chaque valeur et son nom, le
//! seul endroit ou il s'ecrit ; une ligne qui en nomme une autre se refuse a la lecture du fichier. Ce que chacune somme,
//! la DSN le dit (`declarations::dsn::assiettes_ctp`).

use crate::assiette::Assiette;
use socle::noms_fermes;

noms_fermes! {
    /// UNE ASSIETTE AGREGEE DU BORDEREAU URSSAF (S21.G00.23.004) : la somme, sur les paies du mois, d'une assiette de
    /// chacune, pour une population (toutes, les permanents, les intermittents, les artistes, les techniciens).
    AssietteDuBordereau, "Assiette du bordereau" {
        Brut = "brut",
        Csg = "csg",
        BrutX115 = "brut_x115",
        BrutX110 = "brut_x110",
        BrutPermanent = "brut_permanent",
        /// Le meme, moins la part exoneree de la remuneration d'un apprenti, que le CTP 726 porte (CTP 100).
        BrutPermanentHorsExoneration = "brut_permanent_hors_exoneration",
        CsgPermanent = "csg_permanent",
        /// La tranche 1 des permanents, moins la part exoneree de la remuneration d'un apprenti (CTP 100, plafonne).
        T1Permanent = "t1_permanent",
        T1X115Permanent = "t1_x115_permanent",
        /// Le brut majore de 11,5 % des permanents qui ne sont pas artistes (`Assiette::BrutX115`, le brut pour un contrat
        /// que l'employeur ne declare pas a la caisse des Conges Spectacles) : le FNAL sur la totalite a partir de cinquante
        /// salaries (CTP 236).
        BrutX115Permanent = "brut_x115_permanent",
        ChomagePermanent = "chomage_permanent",
        /// Le meme, moins la part exoneree de la remuneration d'un apprenti, que le CTP 423 porte (CTP 772).
        ChomagePermanentHorsExoneration = "chomage_permanent_hors_exoneration",
        /// La part exoneree de la remuneration des apprentis d'un etablissement hors d'Alsace-Moselle (CTP 726), d'un
        /// etablissement de la zone (CTP 727), et de tous pour l'assurance chomage (CTP 423).
        ApprentiExonere = "apprenti_exonere",
        ApprentiExonereAlsaceMoselle = "apprenti_exonere_alsace_moselle",
        ApprentiChomage = "apprenti_chomage",
        CpfCdd = "cpf_cdd",
        CfpPermanent = "cfp_permanent",
        /// Le forfait social sur les contributions patronales de prevoyance (CTP 479) : la somme des 81.003 de la
        /// cotisation 071 que le nominatif de chaque paie declare.
        ForfaitSocial = "forfait_social",
        /// La contribution sur les indemnites de rupture (CTP 719).
        ContributionDeRupture = "contribution_de_rupture",
        BrutIntermittent = "brut_intermittent",
        CsgIntermittent = "csg_intermittent",
        /// La taxe d'apprentissage des salaries d'un etablissement hors du Bas-Rhin, du Haut-Rhin et de la Moselle (CTP
        /// 992, part principale).
        TaPrincipale = "ta_principale",
        /// La taxe d'apprentissage des salaries d'un etablissement du Bas-Rhin, du Haut-Rhin ou de la Moselle (CTP 993 :
        /// L. 6241-1-1, II, son taux de 0,44 % « pour les établissements situés dans les départements du Bas-Rhin, du
        /// Haut-Rhin et de la Moselle »).
        TaAlsaceMoselle = "ta_alsace_moselle",
        BrutTechnicien = "brut_technicien",
        BrutX115Technicien = "brut_x115_technicien",
        BrutArtiste = "brut_artiste",
        BrutX115Artiste = "brut_x115_artiste",
        /// Les artistes intermittents d'un etablissement hors du Bas-Rhin, du Haut-Rhin et de la Moselle (CTP 312).
        BrutArtisteHorsAlsaceMoselle = "brut_artiste_hors_alsace_moselle",
        /// Les artistes intermittents d'un etablissement du Bas-Rhin, du Haut-Rhin ou de la Moselle (CTP 313, qui porte
        /// leur regime local).
        BrutArtisteAlsaceMoselle = "brut_artiste_alsace_moselle",
        /// Les salaries d'un etablissement du Bas-Rhin, du Haut-Rhin ou de la Moselle dont le regime local ne passe pas
        /// par le CTP 313 : tous, sauf les artistes intermittents, et sans la part exoneree d'un apprenti (CTP 381).
        BrutRegimeLocal = "brut_regime_local",
        /// L'indemnite d'activite partielle abattue (CTP 060).
        CsgRemplacement = "csg_remplacement",
        /// Les salaries domicilies hors de France (`fiche::DomicileFiscal::HorsDeFrance`) qui ne sont pas artistes : leur
        /// cotisation maladie (CTP 206, « SALARIES NON RESIDENTS ACTIFS », 5,50 %).
        BrutNonResident = "brut_non_resident",
        /// Les artistes domicilies hors de France : leur cotisation maladie (CTP 286, « ARTISTES SALARIES NON RESIDENTS »,
        /// 3,85 %).
        BrutArtisteNonResident = "brut_artiste_non_resident",
    }
}

impl AssietteDuBordereau {
    /// L'assiette du calcul que celle-ci somme sur toutes les paies du mois, quand elle n'est que cela ; `None` : elle
    /// somme pour une population, ou autre chose qu'une assiette.
    pub fn de_toutes_les_paies(self) -> Option<Assiette> {
        match self {
            AssietteDuBordereau::Csg => Some(Assiette::Csg),
            AssietteDuBordereau::CsgRemplacement => Some(Assiette::CsgRemplacement),
            AssietteDuBordereau::ContributionDeRupture => Some(Assiette::ContributionDeRupture),
            AssietteDuBordereau::BrutX115 => Some(Assiette::BrutX115),
            AssietteDuBordereau::BrutX110 => Some(Assiette::BrutX110),
            _ => None,
        }
    }

    /// Ne somme-t-elle que les salaries d'un etablissement d'Alsace-Moselle ? Sa ligne ne s'ecrit alors que si elle
    /// n'est pas nulle, comme celle d'une population (`statut`, `nature`) : un CTP de la zone n'a rien a faire au
    /// bordereau d'une compagnie qui n'y emploie personne.
    pub fn de_l_alsace_moselle(self) -> bool {
        matches!(self, AssietteDuBordereau::BrutArtisteAlsaceMoselle | AssietteDuBordereau::BrutRegimeLocal | AssietteDuBordereau::TaAlsaceMoselle)
    }

    /// Ne somme-t-elle que les salaries d'un etablissement HORS du Bas-Rhin, du Haut-Rhin et de la Moselle ? Son CTP ne
    /// concerne pas un etablissement de la zone : le 992 est la taxe « hors établissements situés dans les départements
    /// du Bas-Rhin, du Haut-Rhin et de la Moselle » (table d'equivalence Urssaf, l. 289), le 312 les artistes que le
    /// 313 remplace dans la zone. Le bordereau d'un etablissement de la zone ne l'ecrit pas (`dsn::lignes_bordereau`).
    pub fn hors_alsace_moselle(self) -> bool {
        matches!(self, AssietteDuBordereau::TaPrincipale | AssietteDuBordereau::BrutArtisteHorsAlsaceMoselle)
    }

    /// Ne somme-t-elle que les salaries domicilies hors de France ? Sa ligne ne s'ecrit alors que si elle n'est pas
    /// nulle, comme celle d'une population.
    pub fn des_non_residents(self) -> bool {
        matches!(self, AssietteDuBordereau::BrutNonResident | AssietteDuBordereau::BrutArtisteNonResident)
    }

    /// Sa ligne ne s'ecrit-elle que si elle n'est pas nulle (`dsn::lignes_bordereau`) ? Celle d'une population
    /// (Alsace-Moselle, non-residents), et le forfait social : un mois dont aucune paie n'en porte l'assiette (aucune
    /// contribution de l'employeur aux garanties collectives) n'a rien a declarer sous le 479, comme son nominatif n'a ni
    /// base 05 ni cotisation 071 (`dsn::cotisations`) ; l'activite partielle et la contribution
    /// sur les indemnites de rupture de meme.
    pub fn ne_s_ecrit_que_non_nulle(self) -> bool {
        self.de_l_alsace_moselle() || self.des_non_residents() || matches!(self, AssietteDuBordereau::ForfaitSocial | AssietteDuBordereau::CsgRemplacement | AssietteDuBordereau::ContributionDeRupture)
    }
}

noms_fermes! {
    /// UN MONTANT DU BORDEREAU URSSAF (S21.G00.23.005) : une reduction ou une deduction, que le nominatif declare.
    MontantDuBordereau, "Montant du bordereau" {
        ReductionGeneralePermanent = "reduction_generale_permanent",
        ReductionGeneraleUrssaf = "reduction_generale_urssaf",
        ReductionHeuresEnPlus = "reduction_heures_en_plus",
        DeductionHeuresSupplementaires = "deduction_heures_supplementaires",
        /// Ce que le salaire minimum retire de la CSG et de la CRDS de l'activite partielle (CTP 616).
        EcretementCsgRemplacement = "ecretement_csg_remplacement",
    }
}
