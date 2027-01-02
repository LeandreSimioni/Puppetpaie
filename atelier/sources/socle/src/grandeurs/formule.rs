//! CE QU'UNE FORMULE ECRIT, ET CE QU'ELLE REND : ses nombres, dans leur unite ; le calcul qu'elle fait, ecrit avec ses valeurs ; son texte.

use super::{Coefficient, Effectif, Heures, Jours, Montant, NombreDeMois, Taux};
use crate::arrondi::{Arrondi, Unite, Vers};
pub use crate::date::Jour;
use crate::echec::{Echec, R};
use rust_decimal::Decimal;
use std::cmp::Ordering;
use std::marker::PhantomData;
use std::ops::{Add, Sub};

/// LE TEXTE D'UNE FORMULE : son nom, l'adresse de la version qui la dit, quand il vaut, et ce qu'il dit d'autre.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TexteDUneFormule {
    pub nom: &'static str,
    pub lien: &'static str,
    pub depuis: Option<Jour>,
    pub jusque: Option<Jour>,
    pub renvois: Vec<&'static str>,
    /// Un fait que la personne repond, et qui il vise, mot pour mot.
    pub qui: Vec<(&'static str, &'static str)>,
}

/// UN TEXTE QU'ON APPLIQUE : sa date a ete regardee. Lui seul rend une somme.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TexteApplique {
    texte: TexteDUneFormule,
    /// Quand il continue de valoir au-dela du dernier jour qu'il dit.
    perimee: Option<Perimee>,
}

/// Une regle qui n'est plus a jour et qui s'applique encore.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Perimee {
    pub nom: &'static str,
    pub lien: &'static str,
    pub depuis: Jour,
    /// Le nom et le lien du texte qui la fait continuer.
    pub selon: (&'static str, &'static str),
}

/// CE QUE LES FORMULES ONT FAIT, et ce qu'elles ont a dire a la personne : aucune somme ne se prend sans lui.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Compte {
    pub etapes: Vec<Etape>,
    pub perimees: Vec<Perimee>,
}

/// Une somme du compte : son nom, son calcul ou pourquoi rien n'est du, son texte et l'adresse de ce texte.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Etape {
    pub nom: &'static str,
    pub dit: String,
    pub selon: (&'static str, &'static str),
}

/// Ce qui arrete un compte.
pub enum Arret {
    /// Un texte dit que rien n'est du : aucun calcul ne suit.
    RienNEstDu,
    Refus(Echec),
}

/// Le compte entier : la somme due, et lui.
pub fn compte(calcul: impl FnOnce(&mut Compte) -> Result<Montant, Arret>) -> R<(Montant, Compte)> {
    let mut c = Compte::default();
    match calcul(&mut c) {
        Ok(du) => Ok((du, c)),
        Err(Arret::RienNEstDu) => Ok((Montant::ZERO, c)),
        Err(Arret::Refus(e)) => Err(e),
    }
}

pub fn selon(nom: &'static str, lien: &'static str) -> TexteDUneFormule {
    TexteDUneFormule { nom, lien, depuis: None, jusque: None, renvois: Vec::new(), qui: Vec::new() }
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

    /// Une decision : le jour de sa signature.
    pub fn signe_le(self, j: &'static str) -> TexteApplique {
        TexteApplique { texte: self.a_partir_du(j), perimee: None }
    }

    pub fn renvoie(mut self, ou: &'static str) -> Self {
        self.renvois.push(ou);
        self
    }

    pub fn qui(mut self, fait: &'static str, vise: &'static str) -> Self {
        self.qui.push((fait, vise));
        self
    }

    /// Lui, si `regle` dit de l'appliquer ce jour-la ; sinon lui encore, qui ne s'applique pas.
    pub fn a_sa_date(self, quand: impl QuandVaut, suivante: RegleSuivanteDansLeLogiciel, regle: fn(RegleValableCeJour, RegleFinieAvantCeJour, RegleSuivanteDansLeLogiciel) -> Rendue<RegleAAppliquer>) -> Result<TexteApplique, TexteApplique> {
        let jour = quand.jour();
        let finie = self.jusque.filter(|f| *f < jour);
        let valable = self.depuis.is_none_or(|d| d <= jour) && finie.is_none();
        let choix = regle(RegleValableCeJour(valable), RegleFinieAvantCeJour(finie.is_some()), suivante);
        let decision = (choix.selon.texte.nom, choix.selon.texte.lien);
        let perimee = finie.map(|depuis| Perimee { nom: self.nom, lien: self.lien, depuis, selon: decision });
        let applique = |perimee| TexteApplique { texte: self, perimee };
        match choix.choix() {
            Some(RegleAAppliquer::CelleCi) => Ok(applique(None)),
            Some(RegleAAppliquer::CelleCiPerimee) => Ok(applique(perimee)),
            Some(RegleAAppliquer::LaSuivante) | None => Err(applique(None)),
        }
    }
}

impl TexteApplique {
    fn rend<T, E>(self, resultat: Resultat<T>) -> Rendue<T, E> {
        Rendue { selon: self, resultat, etat: PhantomData }
    }

    /// Une valeur nommee avant de servir, dans la meme formule.
    pub fn nomme<T: Somme>(&self, calcul: Pose) -> T {
        T::dit(calcul.valeur, Cle(()))
    }

    pub fn vaut<T: Somme, E>(self, calcul: Pose) -> Rendue<T, E> {
        self.rend(Resultat::Vaut { valeur: T::dit(calcul.valeur, Cle(())), calcul: calcul.ecrit })
    }

    pub fn choisit<T>(self, choix: T) -> Rendue<T> {
        self.rend(Resultat::Choisi(choix))
    }

    pub fn rien_n_est_du<T, E>(self, pourquoi: &'static str) -> Rendue<T, E> {
        self.rend(Resultat::RienNEstDu(pourquoi))
    }

    pub fn il_n_y_en_a_pas<T, E>(self, pourquoi: &'static str) -> Rendue<T, E> {
        self.rend(Resultat::Aucun(pourquoi))
    }

    pub fn hors_de_sa_date<T, E>(self) -> Rendue<T, E> {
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

/// CE QU'UNE FORMULE REND. Son etat dit ce qu'on peut en faire : calculee, elle n'entre dans aucun autre calcul.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rendue<T, E = Calculee> {
    selon: TexteApplique,
    resultat: Resultat<T>,
    etat: PhantomData<E>,
}

/// Un texte doit encore la regler.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Calculee;

/// Son texte l'a reglee « avant le calcul suivant » : elle peut y entrer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AvantLeCalculSuivant;

/// Un texte l'ecrit en chiffres : rien n'est a regler.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ecrite;

/// Ce qui peut entrer dans un autre calcul.
pub trait PretePourLaSuite {}
impl PretePourLaSuite for AvantLeCalculSuivant {}
impl PretePourLaSuite for Ecrite {}

/// Une somme qu'aucun texte ne regle : elle passe telle quelle. Le module d'equivalence la declare.
#[diagnostic::on_unimplemented(message = "un texte doit d'abord régler « {Self} »")]
pub trait PasseTelleQuelle: Somme {}

/// Son texte l'a reglee.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reglee;

/// Un montant qu'un texte doit encore regler : ce qu'une formule a calcule, ou ce que la paie a compte.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Calcule<T>(T);

impl<T: Somme> Calcule<T> {
    pub fn par_la_paie(m: Montant) -> Calcule<T> {
        Calcule(T::dit(m, Cle(())))
    }

    pub fn pose(self) -> Pose {
        self.0.pose()
    }

    pub fn telle_quelle(self) -> T
    where
        T: PasseTelleQuelle,
    {
        self.0
    }
}

/// Ce qui seul fabrique une somme : ce fichier.
pub struct Cle(());

#[derive(Debug, Clone, PartialEq, Eq)]
enum Resultat<T> {
    Vaut { valeur: T, calcul: String },
    Choisi(T),
    /// La condition qui le dit.
    RienNEstDu(&'static str),
    Aucun(&'static str),
    /// Son texte ne vaut pas ce jour-la.
    HorsDeSaDate,
}

impl<T: Copy> Rendue<T> {
    /// Ce qu'une formule a choisi.
    pub fn choix(&self) -> Option<T> {
        match self.resultat {
            Resultat::Choisi(c) => Some(c),
            _ => None,
        }
    }
}

impl<T: Somme> Rendue<T> {
    /// Elle, a regler par un texte.
    pub fn a_regler(&self, compte: &mut Compte) -> Result<Calcule<T>, Arret> {
        self.prise(compte).map(Calcule::par_la_paie)
    }

    pub fn telle_quelle(&self, compte: &mut Compte) -> Result<T, Arret>
    where
        T: PasseTelleQuelle,
    {
        self.prise(compte).map(|m| T::dit(m, Cle(())))
    }
}

impl<T: Somme, E: PretePourLaSuite> Rendue<T, E> {
    pub fn pour_le_calcul_suivant(&self, compte: &mut Compte) -> Result<T, Arret> {
        self.prise(compte).map(|m| T::dit(m, Cle(())))
    }
}

impl<T: Somme> Rendue<T, Reglee> {
    /// Ce qui est du.
    pub fn montant(&self, compte: &mut Compte) -> Result<Montant, Arret> {
        self.prise(compte)
    }
}

impl<T: Somme, E> Rendue<T, E> {
    fn prise(&self, compte: &mut Compte) -> Result<Montant, Arret> {
        let (du, dit) = match &self.resultat {
            Resultat::Vaut { valeur, calcul } => {
                let du = crate::texte::euros(valeur.montant());
                (Ok(valeur.montant()), if *calcul == du { du } else { format!("{} = {}", calcul, du) })
            }
            Resultat::Choisi(valeur) => (Ok(valeur.montant()), crate::texte::euros(valeur.montant())),
            Resultat::RienNEstDu(pourquoi) => (Err(Arret::RienNEstDu), format!("rien n'est dû, {}", pourquoi)),
            Resultat::Aucun(pourquoi) => (Ok(Montant::ZERO), format!("aucune, {}", pourquoi)),
            Resultat::HorsDeSaDate => return Err(Arret::Refus(crate::refus!("{} : le logiciel n'a pas le texte qui valait à cette date ({}).", T::NOM, self.selon.texte.nom))),
        };
        compte.etapes.push(Etape { nom: T::NOM, dit, selon: (self.selon.texte.nom, self.selon.texte.lien) });
        let neuve = self.selon.perimee.clone().filter(|p| !compte.perimees.contains(p));
        compte.perimees.extend(neuve);
        du
    }
}

/// Une somme qu'une formule recoit ou rend, sous le nom que son texte lui donne.
pub trait Somme: Copy {
    const NOM: &'static str;

    fn dit(m: Montant, cle: Cle) -> Self;

    fn montant(self) -> Montant;

    /// Elle, posee dans un calcul.
    fn pose(self) -> Pose {
        Pose::seule(self.montant())
    }
}

/// Une somme que les textes rangent sous ce nom.
#[diagnostic::on_unimplemented(message = "le texte vise « {F} », et « {Self} » n'en est pas")]
pub trait EstUn<F>: Somme {}

/// Une somme que les textes rangent sous l'un de ces noms ; `Rang`, lequel.
#[diagnostic::on_unimplemented(message = "le texte vise « {L} », et « {Self} » n'en est pas")]
pub trait LUnDe<L, Rang>: Somme {}

pub struct Premier;
pub struct Deuxieme;
pub struct Troisieme;
pub struct Quatrieme;

impl<T: EstUn<A>, A, B> LUnDe<(A, B), Premier> for T {}
impl<T: EstUn<B>, A, B> LUnDe<(A, B), Deuxieme> for T {}
impl<T: EstUn<A>, A, B, C, D> LUnDe<(A, B, C, D), Premier> for T {}
impl<T: EstUn<B>, A, B, C, D> LUnDe<(A, B, C, D), Deuxieme> for T {}
impl<T: EstUn<C>, A, B, C, D> LUnDe<(A, B, C, D), Troisieme> for T {}
impl<T: EstUn<D>, A, B, C, D> LUnDe<(A, B, C, D), Quatrieme> for T {}
impl<T: EstUn<A>, A, B, C> LUnDe<(A, B, C), Premier> for T {}
impl<T: EstUn<B>, A, B, C> LUnDe<(A, B, C), Deuxieme> for T {}
impl<T: EstUn<C>, A, B, C> LUnDe<(A, B, C), Troisieme> for T {}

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

// Les types d'une formule : le module d'equivalence les declare, depuis le francais type (`equivalence`).

#[macro_export]
macro_rules! somme_d_une_formule {
    ($nom:ident = $dit:literal) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
        pub struct $nom($crate::grandeurs::Montant);

        impl $crate::grandeurs::formule::Somme for $nom {
            const NOM: &'static str = $dit;

            fn dit(m: $crate::grandeurs::Montant, _: $crate::grandeurs::formule::Cle) -> $nom {
                $nom(m)
            }

            fn montant(self) -> $crate::grandeurs::Montant {
                self.0
            }
        }
    };
}

/// Le jour qu'une formule regarde.
#[macro_export]
macro_rules! jour_d_une_formule {
    ($nom:ident) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
        pub struct $nom(pub $crate::date::Jour);

        impl $crate::grandeurs::formule::QuandVaut for $nom {
            fn jour(&self) -> $crate::date::Jour {
                self.0
            }
        }
    };
}

/// L'annee qu'une formule regarde.
#[macro_export]
macro_rules! annee_d_une_formule {
    ($nom:ident) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
        pub struct $nom(pub $crate::mois::Annee);

        impl $crate::grandeurs::formule::QuandVaut for $nom {
            fn jour(&self) -> $crate::date::Jour {
                self.0.premier_jour()
            }
        }
    };
}

#[macro_export]
macro_rules! fait_d_une_formule {
    ($nom:ident) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub struct $nom(pub bool);

        impl $nom {
            pub fn vraie(self) -> bool {
                self.0
            }
        }
    };
}

// Ce que toute regle datee demande a la decision sur sa date.
crate::fait_d_une_formule!(RegleValableCeJour);
crate::fait_d_une_formule!(RegleFinieAvantCeJour);
crate::fait_d_une_formule!(RegleSuivanteDansLeLogiciel);

/// Quelle version d'une regle s'applique un jour donne.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegleAAppliquer {
    CelleCi,
    /// Elle continue de valoir, et sa peremption se dit.
    CelleCiPerimee,
    LaSuivante,
}
