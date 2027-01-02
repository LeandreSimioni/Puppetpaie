//! CE QU'UNE FORMULE ECRIT, ET CE QU'ELLE REND : ses nombres, dans leur unite ; le calcul qu'elle fait, ecrit avec ses valeurs ; son texte.

use super::{Coefficient, Effectif, Heures, Jours, Montant, NombreDeMois, Taux};
use crate::arrondi::{Arrondi, Unite, Vers};
pub use crate::date::Jour;
use crate::mois::Annee;
use crate::echec::R;
use rust_decimal::Decimal;
use std::cmp::Ordering;
use std::ops::{Add, Sub};

/// LE TEXTE D'UNE FORMULE : son nom, l'adresse de la version qui la dit, quand il vaut, et ce qu'il dit d'autre.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TexteDUneFormule {
    pub nom: &'static str,
    pub lien: &'static str,
    pub depuis: Option<Jour>,
    pub jusque: Option<Jour>,
    pub notes: Vec<Note>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Note {
    SigneLe(Jour),
    Renvoi(&'static str),
    PourChaque(&'static str),
    AvantLeCalculSuivant,
}

pub fn selon(nom: &'static str, lien: &'static str) -> TexteDUneFormule {
    TexteDUneFormule { nom, lien, depuis: None, jusque: None, notes: Vec::new() }
}

impl TexteDUneFormule {
    pub fn a_partir_du(self, j: &'static str) -> Self {
        TexteDUneFormule { depuis: Some(jour(j)), ..self }
    }

    pub fn jusqu_au(self, j: &'static str) -> Self {
        TexteDUneFormule { jusque: Some(jour(j)), ..self }
    }

    pub fn pour_l_annee(self, annee: &'static str) -> Self {
        let [an, ..] = entiers(annee, b'-');
        TexteDUneFormule { depuis: Some(Jour { an: an as i32, mois: 1, jour: 1 }), jusque: Some(Jour { an: an as i32, mois: 12, jour: 31 }), ..self }
    }

    fn note(mut self, n: Note) -> Self {
        self.notes.push(n);
        self
    }

    pub fn signe_le(self, j: &'static str) -> Self {
        self.note(Note::SigneLe(jour(j)))
    }

    pub fn renvoie(self, ou: &'static str) -> Self {
        self.note(Note::Renvoi(ou))
    }

    pub fn pour_chaque(self, quoi: &'static str) -> Self {
        self.note(Note::PourChaque(quoi))
    }

    pub fn avant_le_calcul_suivant(self) -> Self {
        self.note(Note::AvantLeCalculSuivant)
    }

    /// Vaut-il ce jour-la ?
    pub fn est_valable(&self, quand: impl QuandVaut) -> bool {
        let j = quand.jour();
        self.depuis.is_none_or(|d| d <= j) && self.jusque.is_none_or(|f| j <= f)
    }

    fn rend<T>(self, resultat: Resultat<T>) -> Rendue<T> {
        Rendue { selon: self, resultat }
    }

    pub fn vaut<T: Somme>(self, calcul: Pose) -> Rendue<T> {
        self.rend(Resultat::Vaut { valeur: T::dit(calcul.valeur), calcul: calcul.ecrit })
    }

    pub fn choisit<T>(self, choix: T) -> Rendue<T> {
        self.rend(Resultat::Choisi(choix))
    }

    pub fn rien_n_est_du<T>(self, pourquoi: &'static str) -> Rendue<T> {
        self.rend(Resultat::RienNEstDu(pourquoi))
    }

    pub fn il_n_y_en_a_pas<T>(self, pourquoi: &'static str) -> Rendue<T> {
        self.rend(Resultat::Aucun(pourquoi))
    }

    pub fn hors_de_sa_date<T>(self) -> Rendue<T> {
        self.rend(Resultat::HorsDeSaDate)
    }
}

/// Ce qu'une formule regarde pour savoir si son texte vaut.
pub trait QuandVaut {
    fn jour(&self) -> Jour;
}

impl QuandVaut for Jour {
    fn jour(&self) -> Jour {
        *self
    }
}

/// CE QU'UNE FORMULE REND.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rendue<T> {
    pub selon: TexteDUneFormule,
    pub resultat: Resultat<T>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Resultat<T> {
    Vaut { valeur: T, calcul: String },
    Choisi(T),
    /// La condition qui le dit.
    RienNEstDu(&'static str),
    Aucun(&'static str),
    /// Son texte ne vaut pas ce jour-la.
    HorsDeSaDate,
}

impl<T: Somme> Rendue<T> {
    /// Ce qui est du.
    pub fn montant(&self) -> R<Montant> {
        match &self.resultat {
            Resultat::Vaut { valeur, .. } | Resultat::Choisi(valeur) => Ok(valeur.montant()),
            Resultat::RienNEstDu(_) | Resultat::Aucun(_) => Ok(Montant::ZERO),
            Resultat::HorsDeSaDate => Err(crate::refus!("{} : le logiciel n'a pas le texte qui valait à cette date ({}).", T::NOM, self.selon.nom)),
        }
    }

    /// Elle, telle qu'on la lit : le calcul fait, ou pourquoi rien n'est du, et son texte.
    pub fn ecrite(&self) -> R<String> {
        let du = crate::texte::euros(self.montant()?);
        let dit = match &self.resultat {
            Resultat::RienNEstDu(pourquoi) => format!("rien n'est dû, {}", pourquoi),
            Resultat::Aucun(pourquoi) => format!("aucune, {}", pourquoi),
            Resultat::Vaut { calcul, .. } if *calcul != du => format!("{} = {}", calcul, du),
            Resultat::Vaut { .. } | Resultat::Choisi(_) | Resultat::HorsDeSaDate => du,
        };
        Ok(format!("{} : {} ({})", T::NOM, dit, self.selon.nom))
    }
}

/// Une somme qu'une formule recoit ou rend, sous le nom que son texte lui donne.
pub trait Somme: Copy {
    const NOM: &'static str;

    fn dit(m: Montant) -> Self;

    fn montant(self) -> Montant;

    /// Elle, posee dans un calcul.
    fn pose(self) -> Pose {
        Pose::seule(self.montant())
    }
}

/// UNE VALEUR POSEE DANS UN CALCUL, et l'ecriture de ce calcul.
#[derive(Debug, Clone)]
pub struct Pose {
    valeur: Montant,
    ecrit: String,
    rang: Rang,
}

/// Ce qui demande des parentheses a cote d'un autre signe.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Rang {
    Somme,
    Produit,
    Seule,
}

impl Pose {
    fn seule(valeur: Montant) -> Pose {
        Pose { valeur, ecrit: crate::texte::euros(valeur), rang: Rang::Seule }
    }

    pub fn valeur(self) -> Montant {
        self.valeur
    }

    fn a_cote_de(&self, rang: Rang) -> String {
        if self.rang < rang { format!("({})", self.ecrit) } else { self.ecrit.clone() }
    }

    fn arrondie(self, a: Arrondi, dit: &str) -> Pose {
        Pose { valeur: a.de(self.valeur), ecrit: format!("{} {}", self.a_cote_de(Rang::Seule), dit), rang: Rang::Somme }
    }

    pub fn fois_taux(self, t: Taux) -> Pose {
        Pose { valeur: self.valeur.fois_taux(t), ecrit: format!("{} % × {}", crate::texte::virgule(t), self.a_cote_de(Rang::Seule)), rang: Rang::Produit }
    }

    pub fn min(self, o: Pose) -> Pose {
        Pose { valeur: self.valeur.min(o.valeur), ecrit: format!("le plus petit de ({} ; {})", self.ecrit, o.ecrit), rang: Rang::Seule }
    }

    pub fn max(self, o: Pose) -> Pose {
        Pose { valeur: self.valeur.max(o.valeur), ecrit: format!("le plus grand de ({} ; {})", self.ecrit, o.ecrit), rang: Rang::Seule }
    }

    pub fn au_centime(self) -> Pose {
        self.arrondie(Arrondi::a(Unite::Centime, Vers::LePlusProche), "arrondi au centime")
    }

    /// Un demi compte pour un.
    pub fn a_l_euro(self) -> Pose {
        self.arrondie(Arrondi::a(Unite::Entier, Vers::LePlusProche), "arrondi à l'euro")
    }
}

impl Add for Pose {
    type Output = Pose;
    fn add(self, o: Pose) -> Pose {
        Pose { valeur: self.valeur + o.valeur, ecrit: format!("{} + {}", self.ecrit, o.a_cote_de(Rang::Produit)), rang: Rang::Somme }
    }
}

impl Sub for Pose {
    type Output = Pose;
    fn sub(self, o: Pose) -> Pose {
        Pose { valeur: self.valeur - o.valeur, ecrit: format!("{} − {}", self.ecrit, o.a_cote_de(Rang::Produit)), rang: Rang::Somme }
    }
}

impl PartialEq for Pose {
    fn eq(&self, o: &Pose) -> bool {
        self.valeur == o.valeur
    }
}

impl PartialOrd for Pose {
    fn partial_cmp(&self, o: &Pose) -> Option<Ordering> {
        self.valeur.partial_cmp(&o.valeur)
    }
}

/// « 3/4 ».
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FractionEcrite(u32, u32);

impl FractionEcrite {
    pub fn de(self, p: Pose) -> Pose {
        Pose { valeur: super::fraction_de(p.valeur, self.0, self.1), ecrit: format!("{}/{} × {}", self.0, self.1, p.a_cote_de(Rang::Seule)), rang: Rang::Produit }
    }
}

/// Les deux ou trois nombres entiers que ce signe separe.
const fn entiers(ecrit: &'static str, signe: u8) -> [u32; 3] {
    let (o, mut i, mut rang, mut n) = (ecrit.as_bytes(), 0, 0, [0u32; 3]);
    while i < o.len() {
        if o[i] == signe {
            rang += 1;
        } else {
            assert!(o[i].is_ascii_digit(), "un nombre s'ecrit en chiffres");
            n[rang] = n[rang] * 10 + (o[i] - b'0') as u32;
        }
        i += 1;
    }
    n
}

pub const fn fraction(ecrite: &'static str) -> FractionEcrite {
    let [n, d, _] = entiers(ecrite, b'/');
    assert!(d != 0, "une fraction a un denominateur");
    FractionEcrite(n, d)
}

/// « 2014-01-01 ».
pub const fn jour(ecrit: &'static str) -> Jour {
    let [an, mois, jour] = entiers(ecrit, b'-');
    assert!(mois >= 1 && mois <= 12 && jour >= 1 && jour <= 31, "un jour s'ecrit 2014-01-01");
    Jour { an: an as i32, mois, jour }
}

/// « 1000.50 » : ses chiffres, le point pour virgule.
const fn decimal(ecrit: &'static str) -> Decimal {
    let (o, mut i, mut n, mut decimales, mut apres) = (ecrit.as_bytes(), 0, 0u32, 0, false);
    while i < o.len() {
        if o[i] == b'.' {
            assert!(!apres, "un nombre a une seule virgule");
            apres = true;
        } else {
            assert!(o[i].is_ascii_digit(), "un nombre s'ecrit en chiffres");
            assert!(n < u32::MAX / 10, "un nombre trop long pour une formule");
            n = n * 10 + (o[i] - b'0') as u32;
            if apres {
                decimales += 1;
            }
        }
        i += 1;
    }
    assert!(!o.is_empty(), "un nombre a des chiffres");
    Decimal::from_parts(n, 0, 0, false, decimales)
}

macro_rules! nombres {
    ($($unite:ident => $nom:ident),*) => {$(
        pub const fn $unite(ecrit: &'static str) -> $nom {
            $nom(decimal(ecrit))
        }
    )*};
}

nombres!(pour_cent => Taux, salaries => Effectif, heures => Heures, jours => Jours, mois => NombreDeMois, fois => Coefficient);

pub fn euros(ecrit: &'static str) -> Pose {
    Pose::seule(Montant(decimal(ecrit)))
}

macro_rules! sommes {
    ($($nom:ident = $dit:literal;)*) => {$(
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
        pub struct $nom(Montant);

        impl Somme for $nom {
            const NOM: &'static str = $dit;

            fn dit(m: Montant) -> $nom {
                $nom(m)
            }

            fn montant(self) -> Montant {
                self.0
            }
        }
    )*};
}

sommes! {
    TaxeSurLesSalairesDeLAnnee = "taxe sur les salaires de l'année";
    TaxeSurLesSalairesAPayer = "taxe sur les salaires à payer";
    DecoteDeLaTaxe = "décote";
    LiquidationDeLaSomme = "liquidation de la somme";
    SommeARecevoir = "somme à recevoir";
    MontantAArrondir = "montant à arrondir";
    MontantArrondi = "montant arrondi";
}

/// Le jour de versement des remunerations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct JourDeVersement(pub Jour);

impl QuandVaut for JourDeVersement {
    fn jour(&self) -> Jour {
        self.0
    }
}

/// L'annee au titre de laquelle une taxe est due.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct AnneeDeLaTaxe(pub Annee);

impl QuandVaut for AnneeDeLaTaxe {
    fn jour(&self) -> Jour {
        self.0.premier_jour()
    }
}

macro_rules! faits {
    ($($nom:ident),*) => {$(
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub struct $nom(pub bool);

        impl $nom {
            pub fn vraie(self) -> bool {
                self.0
            }
        }
    )*};
}

faits!(RegleValableCeJour, RegleFinieAvantCeJour, RegleSuivanteDansLeLogiciel);

/// Quelle version d'une regle s'applique un jour donne.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegleAAppliquer {
    CelleCi,
    /// Elle continue de valoir, et sa peremption se dit.
    CelleCiPerimee,
    LaSuivante,
}
