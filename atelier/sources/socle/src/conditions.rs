//! LES CONDITIONS DE LA PAIE : ce qu'une regle demande avant de valoir, quand aucune liste ne le dit deja (le statut, la nature du
//! contrat, le motif de sa rupture sont des listes). Chacune a son type, de la case qui la dit jusqu'a la regle qui la lit : deux
//! conditions ne s'echangent pas. Elle s'ecrit `true` ou `false`.

macro_rules! conditions {
    ($($(#[$dit:meta])* $nom:ident;)*) => {
        $(
        $(#[$dit])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, serde::Serialize, serde::Deserialize)]
        #[serde(transparent)]
        pub struct $nom(bool);

        impl $nom {
            /// Cette condition, la ou se lit le fait qui la dit.
            pub const fn si(oui: bool) -> $nom {
                $nom(oui)
            }

            pub const fn vraie(self) -> bool {
                self.0
            }

            /// Elle ne s'ecrit pas quand elle est fausse, la ou une forme le dit.
            pub const fn fausse(&self) -> bool {
                !self.0
            }
        }

        impl std::borrow::Borrow<bool> for $nom {
            fn borrow(&self) -> &bool {
                &self.0
            }
        }

        impl crate::valeur_de_texte::Designation for $nom {}

        impl crate::grandeurs::Nommee for $nom {
            const TYPE: crate::grandeurs::TypeDUnMot = crate::grandeurs::TypeDUnMot::Condition(Condition::$nom);

            fn valeur(&self) -> crate::grandeurs::ValeurDUnMot {
                crate::grandeurs::ValeurDUnMot::OuiNon(self.0)
            }
        }
        )*

        /// Leur liste fermee.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize)]
        pub enum Condition {
            $($nom,)*
        }

        /// Ce que `$m` fait de chaque condition.
        #[macro_export]
        macro_rules! pour_chaque_condition {
            ($m:ident) => {
                $m!($($crate::conditions::$nom),*);
            };
        }
    };
}

conditions! {
    // Le salarie, son metier.
    Cadre;
    /// Il releve du regime local.
    AlsaceMoselle;
    DomicileFiscalEnFrance;
    /// Une convention fiscale reserve son impot a son pays.
    ExonereParUneConvention;
    VehiculeElectrique;
    ForfaitJours;
    Experimente3241;

    // Son contrat.
    DureeIndeterminee;
    /// Il est court, au sens du prelevement a la source.
    ContratCourt;
    /// La caisse des Conges Spectacles paie ses conges.
    CaisseDesConges;
    /// Un contrat a duree indeterminee qui suit un contrat a duree determinee.
    SuiteDuCdd;
    PrimeAnciennete;
    TempsPartiel;
    EnAlternance;
    /// La contribution au compte personnel de formation d'un CDD est due.
    CpfCdd;
    /// La majoration de la contribution chomage d'un contrat court est due.
    MajorationChomage;
    /// Un emploi du spectacle que les annexes du chomage ne nomment pas.
    HorsDesAnnexes;
    /// Le lieu de travail est celui de tous les jours.
    AuLieuHabituel;
    EnApprentissage;
    /// L'apprenti prepare un diplome du niveau qu'il a deja.
    DejaCeNiveau;
    /// L'alternant a un baccalaureat professionnel, ou plus.
    BacPro;

    // Ses absences.
    TempsPartielTherapeutique;
    /// La compagnie recoit les indemnites journalieres a la place du salarie.
    AvecSubrogation;
    /// Le maintien ne passe pas le net que le salarie aurait touche.
    PlafondNet;
    Remunere;
    AcquiertConges;
    /// Une caisse paie ces conges.
    ParUneCaisse;
    /// Le jour de fete est chome.
    ChomeDeDroit;

    // Sa fin.
    FauteGrave;
    MotifEconomique;
    InaptitudeProfessionnelle;
    EnDroitALaRetraite;
    PreavisNonEffectue;
    /// La compagnie verse l'indemnite de fin de contrat.
    PrecariteDue;
    /// Des droits aux allocations de chomage sont deja ouverts.
    DroitOuvert;

    // La compagnie, son etablissement, son spectacle.
    SousFranchise;
    ExempteParLaLoi;
    Association1679a;
    /// Dans toute la compagnie.
    MoinsDeOnzeSalaries;
    /// Dans la zone ou se compte le versement mobilite.
    MoinsDeOnzeDansLaZone;
    AuMoinsVingtSalaries;
    CinquanteSalariesEtPlus;
    CinquanteSalaries3241;
    VersementMobiliteExonere;
    /// Le taux collectif de l'arrete vaut pour l'etablissement.
    TauxCollectif;
    PlafondCongesSpectacles;
    EmploieDesPermanents;
    CotiserSurLesFrais;
    PlafondArtisteJoursPayes;
    CascSvpExemptee;
    EmissionTv1734;
    DerogationAnnexeIii3097;

    // Une ligne de la paie.
    /// Elle cotise.
    Soumis;
    Imposable;
    /// Les Conges Spectacles la comptent.
    CongesSpectacles;
    AuSalaireDeBase;
    /// Une absence, son maintien : ce que le salaire retabli ne compte pas.
    Retabli;
    Suspension;
    ArretDeTravail;
    CongesPris;
    HeuresDejaComptees;
    PerdueEnPartieAuxConges;
    RuptureDUnCdi;
    PrimeAnnuelle;
    /// La CSG et la CRDS s'y prennent sans abattement.
    CsgSansAbattement;
    /// La DSN la declare a part.
    PrimeDeclaree;
    /// Recue en nature, pas en argent.
    EnNature;
    /// Un revenu qui ne cotise pas, que le montant net social compte.
    RevenuHorsDuBrut;
    /// L'indemnite d'activite partielle.
    RevenuDeRemplacement;
    /// La gratification d'un stagiaire, dans la franchise.
    Gratification;
    /// L'employeur y paie sa contribution de rupture.
    ContributionDeRupture;
    /// Le logement est fourni pendant la mission.
    Loge;
}
