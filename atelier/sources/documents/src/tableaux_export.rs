//! La machinerie commune des etats exportes : un tableau, six facons de l'ecrire --
//! CSV, texte tabule, XLSX, PDF, HTML, JSON --, et les ecrivains du livre de paie, qui a les siens.
//!
//! UN ETAT DECLARE, LA MACHINERIE ECRIT. Un etat rend un `Tableau` : ses colonnes (et lesquelles portent un
//! montant), ses sections (un groupe de lignes et son sous-total), un total general, ses avertissements et les
//! sources qui le fondent. Chaque ligne est un dictionnaire ordonne cle -> valeur : une ligne qui oublie une
//! colonne laisse une case vide. Une cle PRESENTE a `None` (la source ne dit pas ce montant) se lit « — » au PDF
//! et a la page HTML ; une cle ABSENTE reste vide.
//!
//! LES TOTAUX se calculent ici, avec la regle du livre de paie : un montant `None` ne compte pas pour zero, et
//! une colonne qu'aucune ligne ne declare a un total VIDE, pas 0,00.
//!
//! Le `.xlsx` s'ecrit par `classeur` : montants en nombres exacts, formats `# ##0.00 €`, largeurs 14 / 26,
//! volet fige sous l'en-tete. Il se prouve par son contenu, pas a l'octet. Le PDF est celui de la
//! fabrique (`fabrique_pdf`), decrit comme `tableaux.description_pdf`.

use droit::assiette::Assiette;
use droit::fiche::Lue as _;
use std::borrow::Cow;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use fabrique_pdf::forme as pdf;
use fabrique_pdf::mesure;
use crate::classeur::{Feuille, Style, Vertical, CORPS_DU_CLASSEUR};
use serde::{Serialize, Serializer};
use socle::ecran::SorteDeRangee;

use droit::avis::{Detail, Selon};
use droit::contexte::Contexte;
use droit::source::TexteALire;
use socle::echec::{erreur, Classe};
use socle::grandeurs::{Brut, Cachets, Coefficient, DeLaPaie, Heures, Jours, JoursOuvrables, Montant, Notion, Taux};
use engagement::ligne::{QuantiteDeLigne, TauxDeLigne};
use socle::echec::Echec;
use socle::mois::{Mois, MoisDeLAnnee};
pub use socle::echec::R;
use crate::plan_comptable::{EtatDExport, FormatDExport};

/// Un refus `Refuse`.
pub fn refus(m: impl Into<String>) -> Echec {
    erreur(Classe::Refuse, m)
}

/// `FORMATS_TABLEAU` : les six formats de la machinerie, dans l'ordre du format.
pub const FORMATS_TABLEAU: [FormatDExport; 6] = [FormatDExport::Csv, FormatDExport::Tsv, FormatDExport::Xlsx, FormatDExport::Pdf, FormatDExport::Html, FormatDExport::Json];

// ------------------------------------------------------------------ valeurs

/// LE RANG D'UNE LIGNE DANS SON ETAT, dit a partir de un : le numero d'ordre d'une embauche au registre du personnel. Il
/// s'ecrit en nombre entier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RangDansLEtat(usize);

impl RangDansLEtat {
    /// Celui de l'element d'indice `i` d'une suite, compte a partir de zero.
    pub fn de_l_indice(i: usize) -> RangDansLEtat {
        RangDansLEtat(i + 1)
    }
}

impl std::fmt::Display for RangDansLEtat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(&self.0, f)
    }
}

impl Serialize for RangDansLEtat {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        self.0.serialize(s)
    }
}

/// Une valeur de cellule : une grandeur (elle s'ecrit en texte, son echelle gardee : `ecrit::texte`), un compte, un
/// rang, un mois (`AAAA-MM`), un texte.
#[derive(Clone, Debug)]
pub enum Val {
    Montant(Montant),
    Taux(Taux),
    Coefficient(Coefficient),
    Heures(Heures),
    Cachets(Cachets),
    Jours(Jours),
    JoursOuvrables(JoursOuvrables),
    /// La quantite d'une ligne de paie, dans l'unite de sa rubrique.
    Quantite(QuantiteDeLigne),
    /// Le taux d'une ligne de paie : un montant unitaire, ou la part de sa base.
    TauxDeLigne(TauxDeLigne),
    /// Un compte (« combien de… » : des bulletins, des salaries, des mois).
    Compte(usize),
    Rang(RangDansLEtat),
    Mois(Mois),
    Txt(String),
}

/// Chaque grandeur que la case `$v` (une `&Val`) porte, nommee `$g`, passee a `$e` ; puis les bras des cases qui n'en
/// portent pas (un compte, un rang, un mois, un texte).
macro_rules! chaque_grandeur {
    ($v:expr, $g:ident => $e:expr; $($p:pat => $f:expr),+ $(,)?) => {
        match *$v {
            Val::Montant($g) => $e,
            Val::Taux($g) => $e,
            Val::Coefficient($g) => $e,
            Val::Heures($g) => $e,
            Val::Cachets($g) => $e,
            Val::Jours($g) => $e,
            Val::JoursOuvrables($g) => $e,
            Val::Quantite(q) => match q {
                QuantiteDeLigne::Heures($g) => $e,
                QuantiteDeLigne::Cachets($g) => $e,
                QuantiteDeLigne::Jours($g) => $e,
                QuantiteDeLigne::Services($g) => $e,
                QuantiteDeLigne::Semaines($g) => $e,
                QuantiteDeLigne::PartDuMois($g) => $e,
                QuantiteDeLigne::Unites($g) => $e,
            },
            Val::TauxDeLigne(t) => match t {
                TauxDeLigne::ParUnite(u) => {
                    let $g = u.dans_sa_case();
                    $e
                }
                TauxDeLigne::PartDeLaBase($g) => $e,
                // Des heures majorees : le taux horaire de la ligne qu'elles majorent (leur designation dit le
                // pourcentage).
                TauxDeLigne::Majore($g, _) => $e,
            },
            $($p => $f,)+
        }
    };
}

impl Val {
    /// La valeur en texte : une grandeur son echelle gardee (`12.50`, `ecrit::texte`), un compte ou un rang en chiffres.
    pub fn en_texte_ecrit(&self) -> String {
        chaque_grandeur!(self, g => socle::grandeurs::ecrit::texte::dit(g);
            Val::Compte(n) => n.to_string(),
            Val::Rang(r) => r.to_string(),
            Val::Mois(m) => m.to_string(),
            Val::Txt(ref s) => s.clone(),
        )
    }

    /// Porte-t-elle une grandeur ?
    fn est_une_grandeur(&self) -> bool {
        chaque_grandeur!(self, _g => true;
            Val::Compte(_) | Val::Rang(_) | Val::Mois(_) | Val::Txt(_) => false,
        )
    }

}

impl Serialize for Val {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        chaque_grandeur!(self, g => socle::grandeurs::ecrit::texte::serialize(&g, s);
            Val::Compte(n) => n.serialize(s),
            Val::Rang(r) => r.serialize(s),
            Val::Mois(m) => m.serialize(s),
            Val::Txt(ref t) => s.serialize_str(t),
        )
    }
}

impl From<Montant> for Val {
    fn from(g: Montant) -> Val {
        Val::Montant(g)
    }
}

impl From<Brut> for Val {
    fn from(g: Brut) -> Val {
        Val::Montant(g.montant())
    }
}

impl From<Taux> for Val {
    fn from(g: Taux) -> Val {
        Val::Taux(g)
    }
}

impl From<Coefficient> for Val {
    fn from(g: Coefficient) -> Val {
        Val::Coefficient(g)
    }
}

impl From<Heures> for Val {
    fn from(g: Heures) -> Val {
        Val::Heures(g)
    }
}

impl From<Cachets> for Val {
    fn from(g: Cachets) -> Val {
        Val::Cachets(g)
    }
}

impl From<Jours> for Val {
    fn from(g: Jours) -> Val {
        Val::Jours(g)
    }
}

impl From<JoursOuvrables> for Val {
    fn from(g: JoursOuvrables) -> Val {
        Val::JoursOuvrables(g)
    }
}

impl From<QuantiteDeLigne> for Val {
    fn from(q: QuantiteDeLigne) -> Val {
        Val::Quantite(q)
    }
}

impl From<TauxDeLigne> for Val {
    fn from(t: TauxDeLigne) -> Val {
        Val::TauxDeLigne(t)
    }
}

// ------------------------------------------------------------------ les colonnes

/// CE QU'UNE COLONNE TOTALISEE ADDITIONNE : une seule grandeur, ou un compte ; celle d'une assiette, la grandeur que
/// l'assiette compte (`Assiette::en_heures`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Total {
    Montant,
    Heures,
    Cachets,
    Jours,
    Compte,
    Assiette(Assiette),
}

/// CE QU'UNE COLONNE RECOIT : une colonne qui recoit `V` (un montant, des heures, un compte…) le declare par son type ;
/// une colonne totalisee n'en recoit qu'une sorte, celle qu'elle additionne (`Total`), et une case d'une autre sorte ne
/// s'y pose pas : elle ne compile pas.
pub trait Recoit<V>: Into<ColonneDEtat> + Copy {}

/// LES COLONNES DES ETATS, declarees une fois et rangees par ce qu'elles recoivent : chaque sorte a son type (le texte,
/// une grandeur a droite sans total, un montant, des heures, des cachets, des jours, un compte), son genre ecrit dans la
/// reponse (`Genre`) et son total ; une ligne par colonne, sa cle ecrite (sous laquelle une ligne la porte et le tableau
/// la nomme) et son en-tete ; un etat qui la titre autrement le dit (`titree`). Toutes se nomment ensemble
/// (`ColonneDEtat`, la cle d'une case) ; un etat les prend par `colonne`.
macro_rules! colonnes_des_etats {
    ($( $(#[$ms:meta])* $sorte:ident, [$($v:ty),*], $total:expr, $genre:ident { $( $(#[$m:meta])* $var:ident = $cle:literal, $entete:literal; )* } )*) => {
        /// LA COLONNE D'UN ETAT, quelle que soit sa sorte (voir la declaration) : la cle d'une case. Deux variantes qui
        /// s'ecrivent sous la meme cle ne se posent jamais dans un meme etat : une ligne n'a qu'une case par cle.
        ///
        /// Colonne d'un état : la clé d'une case ; chaque colonne a le type de ce qu'elle reçoit, `Recoit` : un texte,
        /// une grandeur à droite sans total, ou, totalisée, la seule grandeur que son total additionne — un montant,
        /// des heures, des cachets, des jours travaillés, un compte, la base d'une assiette ; ce qui ne s'additionne
        /// pas a sa sorte sans total — les jours d'un compteur de congés, un compte, un montant —, jamais un total
        /// effacé après coup ; ses sortes : `ColonneDeTexte`, `ColonneADroite`, `ColonneDeMontant`, `ColonneDHeures`,
        /// `ColonneDeCachets`, `ColonneDeJoursTravailles`, `ColonneDeJours`, `ColonneDeCompte`,
        /// `ColonneDeCompteSansTotal`, `ColonneDeMontantSansTotal`, `DuMois`, `DeLAssiette`, `DeLaNotion` ; une colonne d'un tableau
        /// exporté, la case d'une de ses lignes, et ce sous quoi le livre de paie nomme ses totaux et compte ce qu'un
        /// bulletin ne déclare pas. Déclarées une fois (`colonnes_des_etats!`) : sa clé écrite, ce qu'elle porte
        /// (`tableaux_export::Genre`), son en-tête, qu'un état peut titrer autrement. Une clé écrite peut porter deux
        /// notions (`mois`, `base`, `assiette`, `du`) : deux variantes, qu'aucun état ne pose ensemble ; un état nomme
        /// toujours sa colonne par sa variante.
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum ColonneDEtat {
            $( $( $(#[$m])* $var, )* )*
            /// Le brut d'un mois de l'annee, au recapitulatif annuel : `m01` a `m12`, sous le nom abrege du mois avec son
            /// point (« Janv. »).
            DuMois(MoisDeLAnnee),
            /// Une assiette du calcul, a l'etat des assiettes : `b_` et son nom, sous son nom.
            DeLAssiette(Assiette),
            /// Un montant de la paie, sous la cle et le nom de sa notion.
            DeLaNotion(Notion),
        }

        impl ColonneDEtat {
            /// Sa cle ecrite.
            pub fn cle(self) -> Cow<'static, str> {
                match self {
                    $( $( ColonneDEtat::$var => Cow::Borrowed($cle), )* )*
                    ColonneDEtat::DuMois(m) => Cow::Owned(format!("m{:02}", m.numero())),
                    ColonneDEtat::DeLAssiette(a) => Cow::Owned(format!("b_{}", a)),
                    ColonneDEtat::DeLaNotion(n) => Cow::Borrowed(n.cle()),
                }
            }

            /// Ce qu'elle porte, tel que la reponse l'ecrit.
            pub fn genre(self) -> Genre {
                match self {
                    $( $( ColonneDEtat::$var => Genre::$genre, )* )*
                    ColonneDEtat::DuMois(_) | ColonneDEtat::DeLAssiette(_) | ColonneDEtat::DeLaNotion(_) => Genre::Montant,
                }
            }

            /// Ce que son total additionne ; `None` : elle n'a pas de total.
            fn total(self) -> Option<Total> {
                match self {
                    $( $( ColonneDEtat::$var => $total, )* )*
                    ColonneDEtat::DeLaNotion(Notion::PlafondDeLaSecuriteSociale) => None,
                    ColonneDEtat::DuMois(_) | ColonneDEtat::DeLaNotion(_) => Some(Total::Montant),
                    ColonneDEtat::DeLAssiette(a) => Some(Total::Assiette(a)),
                }
            }

            /// Son en-tete.
            pub fn entete(self) -> Cow<'static, str> {
                match self {
                    $( $( ColonneDEtat::$var => Cow::Borrowed($entete), )* )*
                    // L'abreviation du mois (« janv. », « mars »), sa premiere lettre en capitale.
                    ColonneDEtat::DuMois(m) => {
                        let abrege = m.nom(socle::mois::Graphie::Abregee);
                        let mut lettres = abrege.chars();
                        Cow::Owned(lettres.next().into_iter().flat_map(char::to_uppercase).chain(lettres).collect())
                    }
                    ColonneDEtat::DeLAssiette(a) => Cow::Borrowed(a.nom()),
                    ColonneDEtat::DeLaNotion(n) => Cow::Borrowed(n.nom()),
                }
            }
        }

        $(
            $(#[$ms])*
            #[derive(Debug, Clone, Copy, PartialEq, Eq)]
            pub enum $sorte {
                $( $(#[$m])* $var, )*
            }

            impl From<$sorte> for ColonneDEtat {
                fn from(c: $sorte) -> ColonneDEtat {
                    match c {
                        $( $sorte::$var => ColonneDEtat::$var, )*
                    }
                }
            }

            impl $sorte {
                /// La colonne d'un tableau, sous son en-tete.
                pub fn colonne(self) -> Colonne {
                    ColonneDEtat::from(self).colonne()
                }

                /// La colonne d'un tableau, sous l'en-tete que l'etat lui donne.
                pub fn titree(self, libelle: impl Into<String>) -> Colonne {
                    ColonneDEtat::from(self).titree(libelle)
                }
            }

            impl Serialize for $sorte {
                fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
                    ColonneDEtat::from(*self).serialize(s)
                }
            }

            $( impl Recoit<$v> for $sorte {} )*
        )*

        /// Les colonnes des etats sous leur nom, quelle que soit leur sorte : `colonne::Brut`, `colonne::DuMois(m)`.
        pub mod colonne {
            $( pub use super::$sorte::*; )*
            pub use super::{DeLAssiette, DeLaNotion, DuMois};
        }
    };
}

/// LE BRUT D'UN MOIS DE L'ANNEE, la colonne du recapitulatif annuel : un montant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DuMois(pub MoisDeLAnnee);

impl From<DuMois> for ColonneDEtat {
    fn from(c: DuMois) -> ColonneDEtat {
        ColonneDEtat::DuMois(c.0)
    }
}

impl Recoit<Brut> for DuMois {}

impl DuMois {
    /// La colonne d'un tableau, sous son en-tete.
    pub fn colonne(self) -> Colonne {
        ColonneDEtat::from(self).colonne()
    }
}

/// UNE ASSIETTE DU CALCUL, la colonne de l'etat des assiettes : la base de l'assiette, dans la grandeur qu'elle compte
/// (`Ligne::assiette`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeLAssiette(pub Assiette);

impl From<DeLAssiette> for ColonneDEtat {
    fn from(c: DeLAssiette) -> ColonneDEtat {
        ColonneDEtat::DeLAssiette(c.0)
    }
}

impl DeLAssiette {
    /// La colonne d'un tableau, sous son en-tete.
    pub fn colonne(self) -> Colonne {
        ColonneDEtat::from(self).colonne()
    }

    /// La colonne d'un tableau, sous l'en-tete que l'etat lui donne.
    pub fn titree(self, libelle: impl Into<String>) -> Colonne {
        ColonneDEtat::from(self).titree(libelle)
    }
}

/// UN MONTANT DE LA PAIE, la colonne qui porte une notion (`socle::grandeurs::Notion`) : sa cle et son en-tete sont ceux de
/// la notion, et `Ligne::de_la_paie` la choisit par le type du montant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeLaNotion(pub Notion);

impl From<DeLaNotion> for ColonneDEtat {
    fn from(c: DeLaNotion) -> ColonneDEtat {
        ColonneDEtat::DeLaNotion(c.0)
    }
}

impl DeLaNotion {
    /// La colonne d'un tableau, sous le nom de sa notion.
    pub fn colonne(self) -> Colonne {
        ColonneDEtat::from(self).colonne()
    }

    /// La colonne d'un tableau, sous l'en-tete que l'etat lui donne.
    pub fn titree(self, libelle: impl Into<String>) -> Colonne {
        ColonneDEtat::from(self).titree(libelle)
    }
}

colonnes_des_etats! {
    /// UNE COLONNE DE TEXTE : un texte, un mois, un rang ; sans total.
    ColonneDeTexte, [], None, Texte {
        APayer = "a_payer", "À payer";
        Acte = "acte", "Acte";
        Actif = "actif", "Fiche";
        Adresse = "adresse", "Adresse";
        Analytique = "analytique", "Analytique";
        Annee = "annee", "Année";
        Au = "au", "au";
        /// La cle de la fiche d'un salarie, sur une ligne de la liste des contrats (la meme notion que `CleSalarie`).
        Cle = "cle", "Clé du salarié";
        /// La cle de la fiche d'un salarie, qui range deux homonymes a part ; aucun tableau ne la montre.
        CleSalarie = "cle_salarie", "Clé du salarié";
        Code = "code", "Code";
        Commune = "commune", "Commune";
        Compte = "compte", "Compte";
        /// Le compte d'un salarie ou se vire son salaire, abrege a ses quatre premiers et quatre derniers caracteres
        /// (`virement_sepa::iban_abrege`).
        Iban = "iban", "IBAN";
        Contrat = "contrat", "Contrat";
        ContratType = "contrat_type", "Type de contrat";
        Cp = "cp", "Code postal";
        Cs = "cs", "N° Congés Spectacles";
        Ctp = "ctp", "CTP";
        Date = "date", "Date";
        Debut = "debut", "Début";
        Destinataire = "destinataire", "Destinataire";
        /// Le premier jour d'une periode de versement.
        Du = "du", "Période du";
        Email = "email", "Courriel";
        Emploi = "emploi", "Emploi";
        Entree = "entree", "Entrée";
        Fichier = "fichier", "Fichier";
        Fin = "fin", "Fin";
        Genre = "genre", "Ligne";
        Identifiant = "identifiant", "SIRET ou code";
        Issue = "issue", "Issue";
        Journal = "journal", "Journal";
        Libelle = "libelle", "Libellé";
        /// Le libelle d'un compte du plan, sur une ecriture ; aucun tableau ne le montre.
        LibelleCompte = "libelle_compte", "Libellé du compte";
        Lieu = "lieu", "à";
        Mode = "mode", "Mode";
        /// Le motif d'un virement de salaire (`motif_de_virement::MotifDeVirement`).
        Motif = "motif", "Motif du virement";
        /// Le mois d'une ligne.
        Mois = "mois", "Mois";
        Naissance = "naissance", "Date de naissance";
        Nationalite = "nationalite", "Nationalité";
        Nature = "nature", "Nature";
        Nir = "nir", "NIR";
        Nom = "nom", "Nom";
        Objet = "objet", "N° d'objet";
        Ordre = "ordre", "N°";
        Organisme = "organisme", "Organisme";
        Origine = "origine", "Reconstitué depuis";
        Periode = "periode", "Période";
        Piece = "piece", "Pièce";
        Prenom = "prenom", "Prénom";
        Qualifiant = "qualifiant", "Qualifiant";
        Qualification = "qualification", "Qualification";
        Quand = "quand", "Date";
        Reference = "reference", "Référence";
        Regle = "regle", "Règle";
        Reponse = "reponse", "Réponse";
        Salarie = "salarie", "Salarié";
        Sexe = "sexe", "Sexe";
        Sortie = "sortie", "Sortie";
        Spectacle = "spectacle", "Spectacle";
        Statut = "statut", "Statut";
        Type = "type", "Type de taux";
        VerseLe = "verse_le", "Versé le";
    }
    /// UNE COLONNE A DROITE SANS TOTAL : une grandeur, quelle qu'elle soit (un taux, une base, un coefficient…).
    ColonneADroite, [Montant, Taux, Coefficient, Heures, Cachets, Jours, QuantiteDeLigne, TauxDeLigne], None, Taux {
        /// L'assiette qu'une ligne du bordereau Urssaf declare : la meme cle qu'`AssiettePas`, a droite sans total.
        AssietteDeclaree = "assiette", "Assiette déclarée";
        /// La base ou la quantite d'une ligne de bulletin, d'une cotisation : a droite, sans total.
        Base = "base", "Base";
        Coefficient = "coefficient", "Coefficient";
        Taux = "taux", "Taux %";
        TauxAt = "taux_at", "Taux AT";
        TauxPat = "taux_pat", "Taux patronal";
        TauxPermanents = "taux_permanents", "Taux %";
        TauxSal = "taux_sal", "Taux sal. %";
    }
    /// UNE COLONNE DE MONTANTS, totalisee.
    ColonneDeMontant, [Montant], Some(Total::Montant), Montant {
        Abattement = "abattement", "Abattement";
        /// L'assiette du prelevement a la source d'une paie.
        AssiettePas = "assiette", "Assiette PAS";
        /// La base de la taxe sur les salaires d'un salarie : la meme cle que `Base`, un montant qui se totalise.
        BaseDeLaTaxe = "base", "Base (assiette CSG sans réduction)";
        Calcule = "calcule", "Part de la tranche A";
        Chomage = "chomage", "dont chômage";
        /// La contribution due d'une annee : la meme cle que `Du`, un montant.
        ContributionDue = "du", "Contribution due";
        Cpnef = "cpnef", "CPNEF (dialogue social)";
        Credit = "credit", "Crédit";
        Debit = "debit", "Débit";
        Dixieme = "dixieme", "Au dixième";
        Gain = "gain", "Gain";
        Indemnite = "indemnite", "Indemnité retenue";
        Maintien = "maintien", "Au maintien";
        MajorationUn = "majoration_1", "Première majoration";
        MajorationDeux = "majoration_2", "Seconde majoration";
        Masse = "masse", "Masse salariale";
        MassePermanents = "masse_permanents", "Masse hors intermittents";
        Montant = "montant", "Montant";
        /// Ce qui se vire : le net a payer, ce qui en reste a verser, ou l'indemnite d'un service civique.
        NetAVirer = "net_paye", "Net à payer";
        PartPat = "part_pat", "Part patronale";
        PartSal = "part_sal", "Part salariale";
        Permanents = "permanents", "Contribution conventionnelle";
        Prelevement = "prelevement", "Prélevé";
        Retraite = "retraite", "dont retraite";
        SoldeCrediteur = "solde_crediteur", "Solde créditeur";
        SoldeDebiteur = "solde_debiteur", "Solde débiteur";
        Taxe = "taxe", "Taxe brute";
        TauxNormal = "taux_normal", "Au taux normal";
        Total = "total", "Total dû";
        TotalHt = "total_ht", "Total HT";
        TrancheA = "tranche_a", "Tranche A déclarée";
        Urssaf = "urssaf", "dont Urssaf";
    }
    /// UNE COLONNE D'HEURES, totalisee.
    ColonneDHeures, [Heures], Some(Total::Heures), Nombre {
        Heures = "heures", "Heures";
    }
    /// UNE COLONNE DE CACHETS, totalisee.
    ColonneDeCachets, [Cachets], Some(Total::Cachets), Nombre {
        Cachets = "cachets", "Cachets";
    }
    /// UNE COLONNE DE JOURS, sans total : ceux du compteur de conges d'un salarie, qui ne s'additionnent pas d'un salarie
    /// a l'autre.
    ColonneDeJours, [JoursOuvrables], None, Nombre {
        Acquis = "acquis", "Acquis N (j)";
        Pris = "pris", "Pris (j)";
        Report = "report", "Report N-1 (j)";
        Solde = "solde", "Solde (j)";
    }
    /// UNE COLONNE DE JOURS TRAVAILLES, totalisee : ceux d'un contrat, tels que sa paie les dit (`PaieDuMois::activite` :
    /// la DSN les declare en journees, au centieme).
    ColonneDeJoursTravailles, [Jours], Some(Total::Jours), Nombre {
        Jours = "jours", "Jours";
    }
    /// UNE COLONNE DE COMPTES (« combien de… »), totalisee.
    ColonneDeCompte, [usize], Some(Total::Compte), Nombre {
        Bulletins = "bulletins", "Bulletins";
    }
    /// UNE COLONNE DE COMPTES SANS TOTAL : ce qui ne s'additionne pas d'une ligne a l'autre.
    ColonneDeCompteSansTotal, [usize], None, Nombre {
        /// Un nombre de mois : la meme cle que `Mois`.
        NombreDeMois = "mois", "Mois";
        /// Les salaries d'un mois : des salaries distincts ne s'additionnent pas d'un mois a l'autre.
        Salaries = "salaries", "Salariés";
    }
    /// UNE COLONNE DE MONTANTS SANS TOTAL : des montants de sortes differentes, l'une sous l'autre.
    ColonneDeMontantSansTotal, [Montant], None, Montant {
        /// Le net imposable et le net a payer d'un bulletin, au livre de paie detaille.
        NetDuBulletin = "net", "Net";
        /// Ce qu'un ecart qui baisse le net laisse a recuperer sur le salarie (`engagement::etats::EcartDeclare::indu`),
        /// a l'etat des virements : ni un virement, ni un net, hors du total.
        ARecuperer = "a_recuperer", "À récupérer sur le salarié";
        /// Ce que la compagnie a note deja verse d'une paie corrigee ou passee d'un autre mois
        /// (`engagement::trop_percu::DejaVerse`), a l'etat des virements : son net est ce qui reste a verser.
        DejaVerse = "deja_verse", "Déjà versé";
    }
}

impl Serialize for ColonneDEtat {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.cle())
    }
}

impl ColonneDEtat {
    /// La colonne d'un tableau, sous son en-tete.
    pub fn colonne(self) -> Colonne {
        Colonne { cle: self, libelle: self.entete().into_owned(), genre: self.genre() }
    }

    /// La colonne d'un tableau, sous l'en-tete que l'etat lui donne.
    pub fn titree(self, libelle: impl Into<String>) -> Colonne {
        Colonne { cle: self, libelle: libelle.into(), genre: self.genre() }
    }
}

/// Une ligne : un dictionnaire ordonne (l'ordre d'insertion compte pour le JSON). Une cle presente a `None` s'ecrit
/// `null` ; une cle absente ne s'ecrit pas. Une ligne detaillee porte ses lignes de detail sous la cle `detail`
/// (`CLE_DU_DETAIL`), apres ses cases ; une ligne sans detail n'a pas cette cle.
#[derive(Clone, Debug, Default)]
pub struct Ligne {
    champs: Vec<(ColonneDEtat, Option<Val>)>,
    /// LES LIGNES QUI LA DETAILLENT (les paies d'un virement), ecrites sous elle, chacune a sa place
    /// (`SorteDeRangee::Detail`) ; un total ne les compte pas : il compte la ligne qu'elles detaillent.
    detail: Vec<Ligne>,
}

/// La cle sous laquelle une ligne porte son detail (`Ligne::detail`) ; aucune colonne d'un etat (`ColonneDEtat`) ne la
/// prend.
const CLE_DU_DETAIL: &str = "detail";

impl Serialize for Ligne {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        let detail = !self.detail.is_empty();
        let mut m = s.serialize_map(Some(self.champs.len() + usize::from(detail)))?;
        for (k, v) in &self.champs {
            m.serialize_entry(k, v)?;
        }
        if detail {
            m.serialize_entry(CLE_DU_DETAIL, &self.detail)?;
        }
        m.end()
    }
}

/// LES CASES D'UNE LIGNE se posent par leur colonne, qui dit ce qu'elle recoit (`Recoit`) : une case d'une colonne
/// totalisee porte toujours la grandeur que son total additionne. Une case se pose une fois ; un cumul se fait sur des
/// grandeurs, avant (`etats_paie::CumulDuLivre`).
impl Ligne {
    pub fn nouvelle() -> Ligne {
        Ligne::default()
    }

    /// `d[k] = v` : remplace en gardant la place, ou ajoute a la fin.
    fn poser(&mut self, k: impl Into<ColonneDEtat>, v: Option<Val>) -> &mut Ligne {
        let k = k.into();
        match self.champs.iter_mut().find(|(c, _)| *c == k) {
            Some(x) => x.1 = v,
            None => self.champs.push((k, v)),
        }
        self
    }

    pub fn t(&mut self, k: ColonneDeTexte, s: impl Into<String>) -> &mut Ligne {
        self.poser(k, Some(Val::Txt(s.into())))
    }

    /// Un texte, ou rien quand il est vide.
    pub fn ot(&mut self, k: ColonneDeTexte, s: Option<impl Into<String>>) -> &mut Ligne {
        self.poser(k, s.map(|s| Val::Txt(s.into())))
    }

    pub fn m(&mut self, k: ColonneDeTexte, m: Mois) -> &mut Ligne {
        self.poser(k, Some(Val::Mois(m)))
    }

    /// Une grandeur dans la case `k` (un montant, un taux, des heures, la quantite ou le taux d'une ligne de paie…).
    pub fn grandeur<G: Into<Val>>(&mut self, k: impl Recoit<G>, v: G) -> &mut Ligne {
        self.poser(k, Some(v.into()))
    }

    /// Une grandeur, ou rien (la source ne la dit pas).
    pub fn grandeur_ou_rien<G: Into<Val>>(&mut self, k: impl Recoit<G>, v: Option<G>) -> &mut Ligne {
        self.poser(k, v.map(Into::into))
    }

    /// Un montant.
    pub fn montant(&mut self, k: impl Recoit<Montant>, v: Montant) -> &mut Ligne {
        self.grandeur(k, v)
    }

    /// Un montant, ou rien.
    pub fn om(&mut self, k: impl Recoit<Montant>, v: Option<Montant>) -> &mut Ligne {
        self.grandeur_ou_rien(k, v)
    }

    /// Un montant de la paie, dans la colonne de sa notion.
    pub fn de_la_paie<N: DeLaPaie>(&mut self, v: N) -> &mut Ligne {
        self.de_la_paie_ou_rien(Some(v))
    }

    /// Un montant de la paie, ou rien, dans la colonne de sa notion.
    pub fn de_la_paie_ou_rien<N: DeLaPaie>(&mut self, v: Option<N>) -> &mut Ligne {
        self.poser(DeLaNotion(N::NOTION), v.map(|m| Val::Montant(m.en_montant())))
    }

    /// Un taux, ou rien (le taux d'une ligne de cotisation).
    pub fn taux(&mut self, k: impl Recoit<Taux>, v: Option<Taux>) -> &mut Ligne {
        self.grandeur_ou_rien(k, v)
    }

    /// La base d'une ligne de cotisation, ou rien : ses euros ou ses heures, dans une colonne a droite sans total.
    pub fn base(&mut self, k: ColonneADroite, v: Option<engagement::calcul::BaseDeCotisation>) -> &mut Ligne {
        match v {
            Some(engagement::calcul::BaseDeCotisation::Montant(m)) => self.montant(k, m),
            Some(engagement::calcul::BaseDeCotisation::Heures(h)) => self.grandeur(k, h),
            None => self.rien(k),
        }
    }

    /// La base de l'assiette `a` d'une paie, ou rien, dans sa colonne (`DeLAssiette`) : dans la grandeur que l'assiette
    /// compte (`Assiette::en_heures`), que son total additionne ; une base d'une autre grandeur se refuse.
    pub fn assiette(&mut self, a: Assiette, v: Option<engagement::calcul::BaseDeCotisation>) -> R<&mut Ligne> {
        let case = match v {
            Some(v) if a.en_heures() => Some(Val::Heures(v.en_heures(a)?)),
            Some(v) => Some(Val::Montant(v.en_euros(a)?)),
            None => None,
        };
        Ok(self.poser(DeLAssiette(a), case))
    }

    /// Un taux de PAS, ou rien (deux decimales, comme la norme l'ecrit).
    pub fn taux_de_pas(&mut self, k: ColonneADroite, v: Option<droit::pas::TauxDePas>) -> &mut Ligne {
        self.taux(k, v.map(|t| t.taux()))
    }

    /// Un compte (« combien de… »).
    pub fn compte(&mut self, k: impl Recoit<usize>, n: usize) -> &mut Ligne {
        self.poser(k, Some(Val::Compte(n)))
    }

    /// Le rang de la ligne dans son etat.
    pub fn rang(&mut self, k: ColonneDeTexte, r: RangDansLEtat) -> &mut Ligne {
        self.poser(k, Some(Val::Rang(r)))
    }

    /// Les lignes qui la detaillent, ecrites sous elle (`Ligne::detail`).
    pub fn detaillee(&mut self, detail: Vec<Ligne>) -> &mut Ligne {
        self.detail = detail;
        self
    }

    /// Une case presente et vide (la source ne la dit pas, ou un total qui n'a pas de sens).
    pub fn rien(&mut self, k: impl Into<ColonneDEtat>) -> &mut Ligne {
        self.poser(k, None)
    }

    /// `d.get(k)` distinguant l'absente (`None`) de la presente a `None` (`Some(None)`).
    pub fn get(&self, k: impl Into<ColonneDEtat>) -> Option<&Option<Val>> {
        let k = k.into();
        self.champs.iter().find(|(c, _)| *c == k).map(|(_, v)| v)
    }

    /// La valeur, ou rien.
    pub fn val(&self, k: impl Into<ColonneDEtat>) -> Option<&Val> {
        self.get(k).and_then(|v| v.as_ref())
    }

    /// Le texte de la case `k`, tel qu'il s'ecrit : rien pour une case vide (absente ou `None`). C'est ce qui range et
    /// groupe les lignes.
    pub fn texte(&self, k: impl Into<ColonneDEtat>) -> String {
        self.val(k).map(Val::en_texte_ecrit).into_iter().collect()
    }

    /// Le mois de la case `k`, quand elle en porte un (`m`).
    pub fn mois(&self, k: ColonneDeTexte) -> Option<Mois> {
        match self.val(k) {
            Some(Val::Mois(m)) => Some(*m),
            _ => None,
        }
    }

    /// La grandeur que la colonne totalisee `k` additionne, dans cette ligne (`lue` la tire de sa case ; une case de
    /// cette colonne ne porte qu'elle, `Recoit`) ; rien quand la case est vide.
    fn totalisee<G>(&self, k: ColonneDEtat, lue: fn(&Val) -> Option<G>) -> Option<G> {
        self.val(k).and_then(lue)
    }
}

// ------------------------------------------------------------------ le tableau

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Genre {
    Montant,
    Nombre,
    Taux,
    Texte,
}

impl Genre {
    pub fn nom(self) -> &'static str {
        match self {
            Genre::Montant => "montant",
            Genre::Nombre => "nombre",
            Genre::Taux => "taux",
            Genre::Texte => "texte",
        }
    }
}

impl Serialize for Genre {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.nom())
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Colonne {
    pub cle: ColonneDEtat,
    pub libelle: String,
    #[serde(rename = "type")]
    pub genre: Genre,
}

impl Colonne {
    pub fn a_droite(&self) -> bool {
        matches!(self.genre, Genre::Montant | Genre::Nombre | Genre::Taux)
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Section {
    pub libelle: String,
    /// Ses lignes, chacune portant celles qui la detaillent (`Ligne::detail`).
    pub lignes: Vec<Ligne>,
    pub total: Option<Ligne>,
}

impl Section {
    pub fn nouvelle(libelle: impl Into<String>, lignes: Vec<Ligne>) -> Section {
        Section { libelle: libelle.into(), lignes, total: None }
    }

    /// Ses lignes dans l'ordre ou elles s'ecrivent : chacune, puis celles qui la detaillent.
    fn a_plat(&self) -> Vec<(&Ligne, SorteDeRangee)> {
        self.lignes.iter().flat_map(|l| std::iter::once((l, SorteDeRangee::Ligne)).chain(l.detail.iter().map(|d| (d, SorteDeRangee::Detail)))).collect()
    }

    /// Porte-t-elle une ligne detaillee (`Ligne::detail`) ?
    fn detaillee(&self) -> bool {
        self.lignes.iter().any(|l| !l.detail.is_empty())
    }
}

/// UN AVERTISSEMENT ET LA CASE QUI LE REGLE : ce qu'un etat dit sans refuser (sa phrase), et, quand le refus qu'il
/// reprend la portait a part, la case a remplir (`droit::fiche::CaseARemplir` : la page du plan comptable ou ajouter un
/// compte, la case d'une fiche). Le journal comptable du mois les rend (`ecritures_comptables::ecritures_du_mois`) ; la
/// route dit chacun une fois : sa phrase seule, ou, avec sa case, comme un refus qui mene a sa case.
#[derive(Clone, Debug, PartialEq)]
pub struct AvertissementSitue {
    pub phrase: String,
    pub detail: String,
    /// Les textes qui le fondent, a lire a cote de lui ; aucun : il constate un fichier de la compagnie.
    pub lire: Vec<droit::source::TexteALire>,
    pub remplir: Option<droit::fiche::CaseARemplir>,
}

impl AvertissementSitue {
    /// Un constat qu'aucune case ne regle.
    pub fn sans_case(phrase: String) -> AvertissementSitue {
        AvertissementSitue { phrase, detail: String::new(), lire: Vec::new(), remplir: None }
    }

    /// Un avis, avec les textes qui le fondent.
    pub fn de_l_avis(a: &droit::avis::Avis) -> AvertissementSitue {
        AvertissementSitue { detail: a.detail().to_string(), lire: a.liens().to_vec(), ..AvertissementSitue::sans_case(a.texte().to_string()) }
    }

    /// Le meme, parmi ceux d'autres salaries : il nomme le sien.
    pub fn de_qui(self, qui: &str) -> AvertissementSitue {
        AvertissementSitue { phrase: format!("{} : {}", qui, self.phrase), ..self }
    }

    /// Se dit-il a part, dans son encart : il a une case a remplir, ou un texte a lire ?
    pub fn a_part(&self) -> bool {
        self.remplir.is_some() || !self.lire.is_empty()
    }
}

/// UN TABLEAU : l'etat demande, ses colonnes et ses lignes, et le fichier ecrit.
#[derive(Clone, Debug)]
pub struct Tableau {
    pub etat: EtatDExport,
    pub titre: String,
    pub periode: String,
    pub colonnes: Vec<Colonne>,
    pub sections: Vec<Section>,
    pub total: Option<Ligne>,
    /// Ce que le tableau dit : la route le dit une fois, dans le rang du titre de son ecran (`routes::archives::exporter`) ;
    /// le fichier l'ecrit sous lui (`a_dire`).
    pub avertissements: Vec<String>,
    /// Les avertissements qu'une case regle ou qu'un texte fonde (`AvertissementSitue::a_part`), hors d'`avertissements` : la route les rend une fois,
    /// chacun avec sa case (`routes::archives::exporter`) ; le fichier les ecrit apres les autres (`a_dire`).
    pub a_completer: Vec<AvertissementSitue>,
    pub sources: SourcesDeLEtat,
    pub mois: Vec<Mois>,
    pub format: FormatDExport,
    pub fichier: Option<PathBuf>,
    /// Le fichier de virements pour la banque que l'etat des virements ecrit a cote de son PDF
    /// (`virement_sepa::RemiseDeVirements`) ; aucun pour un autre etat, ni quand un compte manque.
    pub fichier_pour_la_banque: Option<PathBuf>,
    /// Ce que l'etat dit sous son titre, apres sa periode (l'etat des virements : le compte debite) ; le PDF l'ecrit dans
    /// son sous-titre, la route dans le rang de son titre.
    pub sous_titre: Option<String>,
    pub sous_totaux: bool,
    pub avec_total: bool,
    pub donnees_personnelles: bool,
    /// Le sens de sa page au PDF, que l'etat choisit en se fabriquant (`OrientationDeLaPage`).
    pub orientation: OrientationDeLaPage,
}

/// LE SENS DE LA PAGE A4 D'UN ETAT AU PDF : en paysage, celui de tous les etats ; en portrait, celui que l'etat des
/// virements choisit (Leandre, 02/12/2026, pour lui seul).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OrientationDeLaPage {
    Portrait,
    Paysage,
}

impl OrientationDeLaPage {
    /// (largeur, hauteur) de la page A4, en points.
    fn dimensions(self) -> (pdf::Mesure, pdf::Mesure) {
        match self {
            OrientationDeLaPage::Portrait => (PAGE_HAUTEUR, PAGE_LARGEUR),
            OrientationDeLaPage::Paysage => (PAGE_LARGEUR, PAGE_HAUTEUR),
        }
    }
}

/// Le nom seul d'un fichier ecrit (`null` s'il n'est pas ecrit) ; un chemin sans nom ne s'ecrit pas.
pub fn nom_du_fichier<S: Serializer>(f: &Option<PathBuf>, s: S) -> Result<S::Ok, S::Error> {
    match f {
        Some(p) => s.serialize_str(socle::fichiers::NomDeFichier::du(p).map_err(|e| serde::ser::Error::custom(e.phrase))?.texte()),
        None => s.serialize_none(),
    }
}

/// D'OU VIENNENT LES CHIFFRES D'UN ETAT, ET LES TEXTES QUI LES FONDENT. La provenance est un fait de la compagnie
/// (`droit::detail!` : elle ne nomme aucun texte) ; un texte vient par `Selon`, avec ses mots et son adresse. Le fichier
/// les ecrit sous le tableau (`ecrites`) ; l'ecran les range dans son depliant « Sources » (`montrees`, `liens`).
#[derive(Clone, Debug, Default)]
pub struct SourcesDeLEtat {
    provenances: Vec<Detail>,
    textes: Vec<Selon>,
}

impl SourcesDeLEtat {
    /// D'ou viennent ses chiffres.
    pub fn de(provenance: Detail) -> SourcesDeLEtat {
        SourcesDeLEtat { provenances: vec![provenance], textes: Vec::new() }
    }

    /// Une autre provenance, a la suite.
    pub fn et_de(mut self, provenance: Detail) -> SourcesDeLEtat {
        self.provenances.push(provenance);
        self
    }

    /// Un texte qui le fonde ; le meme passage ne s'y ecrit qu'une fois.
    pub fn selon(mut self, texte: impl Into<Selon>) -> SourcesDeLEtat {
        let texte = texte.into();
        if !self.textes.contains(&texte) {
            self.textes.push(texte);
        }
        self
    }

    /// Elles telles que le fichier les ecrit, une par ligne : un texte avec ses mots, son nom et l'adresse ou il se lit.
    pub fn ecrites(&self) -> Vec<String> {
        self.provenances.iter().map(Detail::to_string).chain(self.textes.iter().flat_map(Selon::ecrits)).collect()
    }

    /// Elles telles que l'ecran les montre, les liens a cote (`liens`).
    pub fn montrees(&self) -> Vec<String> {
        self.provenances.iter().map(Detail::to_string).chain(self.textes.iter().flat_map(|s| s.mots().lines().map(str::to_string).collect::<Vec<_>>())).collect()
    }

    /// Les textes, chacun ouvert sur son passage.
    pub fn liens(&self) -> Vec<TexteALire> {
        self.textes.iter().flat_map(Selon::liens).collect()
    }
}

impl Tableau {
    /// Ce que le fichier du tableau dit sous lui : ses avertissements, puis ceux qu'une case regle.
    fn a_dire(&self) -> impl Iterator<Item = &str> {
        self.avertissements.iter().map(String::as_str).chain(self.a_completer.iter().map(|a| a.phrase.as_str()))
    }

    pub fn nouveau(etat: EtatDExport, titre: impl Into<String>, periode: impl Into<String>) -> Tableau {
        Tableau {
            etat,
            titre: titre.into(),
            periode: periode.into(),
            colonnes: Vec::new(),
            sections: Vec::new(),
            total: None,
            avertissements: Vec::new(),
            a_completer: Vec::new(),
            sources: SourcesDeLEtat::default(),
            mois: Vec::new(),
            format: FormatDExport::Csv,
            fichier: None,
            fichier_pour_la_banque: None,
            sous_titre: None,
            sous_totaux: true,
            avec_total: true,
            donnees_personnelles: false,
            orientation: OrientationDeLaPage::Paysage,
        }
    }

    /// Porte-t-il une ligne detaillee (`Ligne::detail`) ? Son CSV et son TSV disent alors la sorte de chaque rangee
    /// (`COLONNE_DE_LA_SORTE`).
    fn detaille(&self) -> bool {
        self.sections.iter().any(Section::detaillee)
    }
}

/// Les lignes en sections, une par clé, les clés triées,
/// les lignes de chaque section triées par `tri` s'il y en a un (tri stable).
pub fn sections_de<K: Ord + Clone>(
    lignes: Vec<Ligne>, cle: impl Fn(&Ligne) -> K, libelle: impl Fn(&K) -> R<String>, tri: Option<&dyn Fn(&Ligne) -> Vec<String>>,
) -> R<Vec<Section>> {
    let mut paquets: BTreeMap<K, Vec<Ligne>> = BTreeMap::new();
    for l in lignes {
        paquets.entry(cle(&l)).or_default().push(l);
    }
    paquets
        .into_iter()
        .map(|(k, mut v)| {
            if let Some(t) = tri {
                v.sort_by_cached_key(|l| t(l));
            }
            Ok(Section { libelle: libelle(&k)?, lignes: v, total: None })
        })
        .collect()
}

/// Le libelle d'une section par mois (la case `mois` de ses lignes, `Ligne::mois`) : « Septembre 2026 ».
pub fn section_du_mois(m: &Option<Mois>) -> R<String> {
    m.map(libelle_mois).ok_or_else(sans_mois)
}

/// Le refus d'une ligne rangee par son mois qui n'en porte pas.
pub fn sans_mois() -> Echec {
    erreur(Classe::Illisible, socle::mots!("Une ligne de l'état n'a pas de mois."))
}

// ------------------------------------------------------------------ totaux

/// La somme de la grandeur `G` de la colonne `cle` sur ce que les `lignes` DECLARENT, ou `None` quand aucune ne la
/// declare.
fn somme_de<G: std::ops::Add<Output = G>>(lignes: &[&Ligne], cle: ColonneDEtat, lue: fn(&Val) -> Option<G>) -> Option<G> {
    lignes.iter().filter_map(|l| l.totalisee(cle, lue)).reduce(|a, b| a + b)
}

/// Le total de la colonne `cle`, qui additionne `total` : la somme de ce qui est DECLARE, ou `None` quand aucune ligne ne
/// l'est.
fn somme(lignes: &[&Ligne], cle: ColonneDEtat, total: Total) -> Option<Val> {
    let montant = |v: &Val| match v {
        Val::Montant(m) => Some(*m),
        _ => None,
    };
    let heures = |v: &Val| match v {
        Val::Heures(h) => Some(*h),
        _ => None,
    };
    match total {
        Total::Montant => somme_de(lignes, cle, montant).map(Val::Montant),
        Total::Heures => somme_de(lignes, cle, heures).map(Val::Heures),
        Total::Assiette(a) if a.en_heures() => somme_de(lignes, cle, heures).map(Val::Heures),
        Total::Assiette(_) => somme_de(lignes, cle, montant).map(Val::Montant),
        Total::Cachets => somme_de(lignes, cle, |v| match v {
            Val::Cachets(c) => Some(*c),
            _ => None,
        })
        .map(Val::Cachets),
        Total::Jours => somme_de(lignes, cle, |v| match v {
            Val::Jours(j) => Some(*j),
            _ => None,
        })
        .map(Val::Jours),
        Total::Compte => somme_de(lignes, cle, |v| match v {
            Val::Compte(n) => Some(*n),
            _ => None,
        })
        .map(Val::Compte),
    }
}

/// La ligne d'un total des `lignes` : la premiere colonne de texte porte le libelle, les colonnes totalisees leur somme,
/// les autres restent vides.
fn ligne_du_total(colonnes: &[Colonne], lignes: &[&Ligne], libelle: &str) -> Ligne {
    let porte = colonnes.iter().find(|c| c.genre == Genre::Texte).map(|c| c.cle);
    let mut d = Ligne::nouvelle();
    for c in colonnes {
        if let Some(total) = c.cle.total() {
            d.poser(c.cle, somme(lignes, c.cle, total));
        }
    }
    if let Some(p) = porte {
        d.poser(p, Some(Val::Txt(libelle.to_string())));
    }
    d
}

/// Pose le sous-total de chaque section (« Total ... ») et le total general (`totaliser_general`).
pub fn totaliser(t: &mut Tableau, libelle_total: &str) {
    for s in t.sections.iter_mut() {
        s.total = if s.libelle.is_empty() || !t.avec_total {
            None
        } else {
            let l: Vec<&Ligne> = s.lignes.iter().collect();
            Some(ligne_du_total(&t.colonnes, &l, &format!("Total {}", s.libelle)))
        };
    }
    totaliser_general(t, libelle_total);
}

/// Pose le total general de toutes les lignes, quand le tableau en a un ; le sous-total d'une section reste celui que
/// l'etat lui a donne (le grand livre : le total de son compte).
pub fn totaliser_general(t: &mut Tableau, libelle_total: &str) {
    t.total = if t.avec_total {
        let toutes: Vec<&Ligne> = t.sections.iter().flat_map(|s| s.lignes.iter()).collect();
        Some(ligne_du_total(&t.colonnes, &toutes, libelle_total))
    } else {
        None
    };
}

/// Le libelle du total general : « TOTAL GÉNÉRAL ».
pub const TOTAL_GENERAL: &str = "TOTAL GÉNÉRAL";

// ------------------------------------------------------------ mise en forme

/// Une cellule en texte francais, virgule decimale ; une case vide ne s'ecrit pas (rien).
pub fn texte(v: Option<&Val>, c: &Colonne) -> String {
    v.map(|v| match (c.a_droite(), v.est_une_grandeur()) {
        // Une grandeur a la francaise, sa virgule decimale.
        (true, true) => v.en_texte_ecrit().replace('.', ","),
        _ => v.en_texte_ecrit(),
    })
    .into_iter()
    .collect()
}

/// La classe HTML d'une rangee (`SorteDeRangee`) : un detail ou un total en a une, une ligne n'en a pas.
fn classe_html(sorte: SorteDeRangee) -> Option<&'static str> {
    match sorte {
        SorteDeRangee::Ligne => None,
        SorteDeRangee::Detail => Some("detail"),
        SorteDeRangee::SousTotal | SorteDeRangee::Partie => Some("total"),
        SorteDeRangee::TotalGeneral => Some("general"),
    }
}

/// (cellules, genre) dans l'ordre d'ecriture : lignes (chacune suivie de son detail), sous-totaux, total.
fn rangees(t: &Tableau) -> Vec<(&Ligne, SorteDeRangee)> {
    let plusieurs = t.sections.len() > 1 && t.sous_totaux;
    let mut out: Vec<(&Ligne, SorteDeRangee)> = Vec::new();
    for s in &t.sections {
        out.extend(s.a_plat());
        if plusieurs {
            if let Some(tot) = &s.total {
                out.push((tot, SorteDeRangee::SousTotal));
            }
        }
    }
    if let Some(tot) = &t.total {
        out.push((tot, SorteDeRangee::TotalGeneral));
    }
    out
}

/// AU PLUS TANT DE COLONNES APRES LA TETE dans un tableau que l'ecran montre : au-dela, il ne tient pas dans sa boite
/// (trois pas entre deux colonnes, la charte de la page) et se montre en plusieurs (`ecran`).
const COLONNES_PAR_TABLEAU: usize = 10;

/// CE QUE L'ECRAN DIT DU TABLEAU `t`, tel qu'il se lit (`socle::ecran::TableauRendu`) : ses colonnes (a droite celles
/// d'un nombre), puis ses rangees dans l'ordre de ses fichiers (`rangees`), chaque section precedee de son libelle
/// quand il y en a plusieurs ; chaque cellule deja dite, comme au fichier. Un tableau large (plus de
/// `COLONNES_PAR_TABLEAU` colonnes apres sa tete, celles qui precedent son premier nombre) se montre en plusieurs, a
/// parts egales, chacun avec la tete : on y lit encore de qui est chaque rangee. Le fichier, lui, garde toutes ses
/// colonnes.
pub fn ecran(t: &Tableau) -> Vec<socle::ecran::TableauRendu> {
    let tete = t.colonnes.iter().take_while(|c| !c.a_droite()).count();
    let reste = t.colonnes.len() - tete;
    let parts = reste.div_ceil(COLONNES_PAR_TABLEAU).max(1);
    let par = reste.div_ceil(parts);
    (0..parts)
        .map(|k| (0..tete).chain(tete + k * par..(tete + (k + 1) * par).min(t.colonnes.len())).collect::<Vec<_>>())
        .map(|g| ecran_des_colonnes(t, &g))
        .collect()
}

/// Le tableau `t` que l'ecran montre, de ses seules colonnes `g` (leurs rangs, dans l'ordre).
fn ecran_des_colonnes(t: &Tableau, g: &[usize]) -> socle::ecran::TableauRendu {
    use socle::ecran::{ColonneRendue, RangeeRendue, TableauRendu};
    let cols: Vec<&Colonne> = g.iter().map(|&i| &t.colonnes[i]).collect();
    let colonnes = cols.iter().map(|c| ColonneRendue { libelle: c.libelle.clone().into(), a_droite: c.a_droite(), discrete: false, parties: &[], visee: false, pastille: false, fichier: false }).collect();
    let rangee = |l: &Ligne, sorte: SorteDeRangee| RangeeRendue::de(sorte, cols.iter().map(|c| Some(cellule_lisible(l, c, sorte)).filter(|s| !s.is_empty())).collect());
    let plusieurs = t.sections.len() > 1;
    let mut out = Vec::new();
    for s in &t.sections {
        if plusieurs && !s.libelle.is_empty() {
            // Le libelle de la section, seul sur sa rangee, appuye comme un sous-total.
            out.push(RangeeRendue::de(SorteDeRangee::SousTotal, std::iter::once(Some(s.libelle.clone())).chain(cols.iter().skip(1).map(|_| None)).collect()));
        }
        out.extend(s.a_plat().into_iter().map(|(l, sorte)| rangee(l, sorte)));
        if plusieurs && t.sous_totaux {
            if let Some(tot) = &s.total {
                out.push(rangee(tot, SorteDeRangee::SousTotal));
            }
        }
    }
    if let Some(tot) = &t.total {
        out.push(rangee(tot, SorteDeRangee::TotalGeneral));
    }
    TableauRendu::de(colonnes, out)
}

/// `(texte, genre)` de chaque cellule d'une ligne, `—` pour un montant de ligne que la source ne dit pas.
fn cellule_lisible(l: &Ligne, c: &Colonne, genre: SorteDeRangee) -> String {
    let v = l.get(c.cle);
    if matches!(v, Some(None)) && c.genre == Genre::Montant && genre.est_une_ligne() {
        "—".to_string()
    } else {
        texte(v.and_then(|x| x.as_ref()), c)
    }
}

/// Le nom de la compagnie, s'il est dit.
pub fn nom_compagnie(ctx: &Contexte) -> Option<&str> {
    ctx.entreprise.nommee()
}

fn entete_texte(t: &Tableau, nom: Option<&str>) -> Vec<String> {
    let mut out = vec![format!("{} — {}", t.titre, t.periode)];
    if let Some(nom) = nom {
        out.insert(0, nom.to_string());
    }
    out
}

fn lire_nom(ctx: Option<&Contexte>) -> Option<&str> {
    ctx.and_then(nom_compagnie)
}

// ---------------------------------------------------------------------- csv

/// L'en-tete de la colonne qui dit, en tete du CSV et du TSV d'un etat qui detaille ses lignes, la sorte de chaque
/// rangee, en mots (« Ligne », « Détail », « Sous-total », « Total général ») : qui additionne une colonne n'y prend que
/// les lignes.
const COLONNE_DE_LA_SORTE: &str = "Rangée";

/// La case de la sorte d'une rangee, en tete, quand le tableau detaille ses lignes (`Tableau::detaille`) ; rien sinon.
fn case_de_la_sorte(t: &Tableau, sorte: SorteDeRangee) -> Option<String> {
    t.detaille().then(|| sorte.libelle().to_string())
}

/// `csv_tableau` : point-virgule, virgule decimale, UTF-8 avec BOM.
pub fn csv_tableau(t: &Tableau, ctx: Option<&Contexte>) -> R<Vec<u8>> {
    let mut s = String::from("\u{feff}");
    let ligne = |s: &mut String, c: &[String]| s.push_str(&socle::csv::ligne(c, ';'));
    for x in entete_texte(t, lire_nom(ctx)) {
        ligne(&mut s, &[x]);
    }
    ligne(&mut s, &[]);
    let entete: Vec<String> = t.detaille().then(|| COLONNE_DE_LA_SORTE.to_string()).into_iter().chain(t.colonnes.iter().map(|c| c.libelle.clone())).collect();
    ligne(&mut s, &entete);
    let mut precedent = SorteDeRangee::Ligne;
    for (d, genre) in rangees(t) {
        if genre == SorteDeRangee::TotalGeneral && precedent == SorteDeRangee::SousTotal {
            ligne(&mut s, &[]);
        }
        ligne(&mut s, &case_de_la_sorte(t, genre).into_iter().chain(t.colonnes.iter().map(|c| texte(d.val(c.cle), c))).collect::<Vec<_>>());
        if genre == SorteDeRangee::SousTotal {
            ligne(&mut s, &[]);
        }
        precedent = genre;
    }
    for a in t.a_dire() {
        ligne(&mut s, &[]);
        ligne(&mut s, &[format!("! {}", a)]);
    }
    let sources = t.sources.ecrites();
    if !sources.is_empty() {
        ligne(&mut s, &[]);
        for src in &sources {
            ligne(&mut s, &[format!("Source : {}", src)]);
        }
    }
    Ok(s.into_bytes())
}

// ---------------------------------------------------------------------- tsv

/// `tsv_tableau` : les donnees seules. Une colonne « Groupe » en tete quand il y a plusieurs sections, puis celle de la
/// sorte de chaque rangee quand l'etat detaille ses lignes (`COLONNE_DE_LA_SORTE`).
pub fn tsv_tableau(t: &Tableau, _ctx: Option<&Contexte>) -> R<Vec<u8>> {
    let groupe = t.sections.len() > 1;
    let mut s = String::new();
    let mut entete: Vec<String> = if groupe { vec!["Groupe".to_string()] } else { Vec::new() };
    entete.extend(t.detaille().then(|| COLONNE_DE_LA_SORTE.to_string()));
    entete.extend(t.colonnes.iter().map(|c| c.libelle.clone()));
    s.push_str(&socle::csv::ligne(&entete, '\t'));
    for sec in &t.sections {
        for (l, sorte) in sec.a_plat() {
            let mut cel: Vec<String> = if groupe { vec![sec.libelle.clone()] } else { Vec::new() };
            cel.extend(case_de_la_sorte(t, sorte));
            cel.extend(t.colonnes.iter().map(|c| texte(l.val(c.cle), c)));
            s.push_str(&socle::csv::ligne(&cel, '\t'));
        }
    }
    Ok(s.into_bytes())
}

// --------------------------------------------------------------------- json

/// CE QUE LE FICHIER JSON D'UN TABLEAU PORTE : le fichier n'y est pas encore nomme quand il s'ecrit (`null`).
#[derive(Serialize)]
struct FichierTableau<'a> {
    etat: EtatDExport,
    titre: &'a str,
    periode: &'a str,
    mois: &'a [Mois],
    colonnes: &'a [Colonne],
    sections: &'a [Section],
    total: Option<&'a Ligne>,
    avertissements: Vec<&'a str>,
    sources: Vec<String>,
    donnees_personnelles: bool,
    format: FormatDExport,
    fichier: Option<&'a socle::fichiers::NomDeFichier>,
}

/// Le tableau en JSON indente d'une espace.
pub fn json_tableau(t: &Tableau, _ctx: Option<&Contexte>) -> R<Vec<u8>> {
    let f = FichierTableau {
        etat: t.etat,
        titre: &t.titre,
        periode: &t.periode,
        mois: &t.mois,
        colonnes: &t.colonnes,
        sections: &t.sections,
        total: t.total.as_ref(),
        avertissements: t.a_dire().collect(),
        sources: t.sources.ecrites(),
        donnees_personnelles: t.donnees_personnelles,
        format: t.format,
        fichier: None,
    };
    Ok(socle::ecriture::json_indente(&f, 1).into_bytes())
}

// --------------------------------------------------------------------- xlsx

/// La case `v` dans la cellule (`ligne`, `col`) : un nombre (une grandeur, un compte, un rang) dans le style `nombre`,
/// un mois ou un texte dans le style `texte` ; une case vide, ou un texte vide, n'ecrit rien.
fn ecrire_cellule(ws: &mut Feuille, ligne: u32, col: u16, v: Option<&Val>, nombre: &Style, texte: &Style) {
    let Some(v) = v else { return };
    chaque_grandeur!(v, g => ws.nombre(ligne, col, g, nombre);
        Val::Compte(n) => ws.entier(ligne, col, n, nombre),
        Val::Rang(r) => ws.entier(ligne, col, r.0, nombre),
        Val::Mois(m) => ws.texte(ligne, col, m.to_string(), texte),
        Val::Txt(ref s) => {
            if !s.is_empty() {
                ws.texte(ligne, col, s.clone(), texte)
            }
        },
    )
}

/// Le nom de la feuille : celui de l'etat (`livre-de-paie`), qui tient dans les 31 caracteres qu'Excel admet et n'en
/// porte aucun qu'il refuse ; le titre entier est la premiere ligne de la feuille.
fn nom_de_feuille(t: &Tableau) -> R<&'static str> {
    let nom = t.etat.as_str();
    if nom.is_empty() || nom.chars().count() > 31 || nom.chars().any(|c| "[]:*?/\\'".contains(c)) {
        return Err(refus(socle::mots!(
            "L'état « {} » ne peut pas nommer une feuille Excel : 31 caractères au plus, sans crochet, deux-points, astérisque, point d'interrogation, barre ni apostrophe. Le renommer dans le moteur.",
            nom
        )));
    }
    Ok(nom)
}

/// `xlsx_tableau`.
pub fn xlsx_tableau(t: &Tableau, ctx: Option<&Contexte>) -> R<Vec<u8>> {
    let mut ws = Feuille::nouvelle(nom_de_feuille(t)?);
    let mut ligne: u32 = 0;
    for x in entete_texte(t, lire_nom(ctx)) {
        ws.texte(ligne, 0, x, &Style::gras(13));
        ligne += 1;
    }
    ligne += 1;
    let entete = Style { gras: true, retour_a_la_ligne: true, vertical: Some(Vertical::Centre), ..Style::CLASSEUR };
    for (i, c) in t.colonnes.iter().enumerate() {
        ws.texte(ligne, i as u16, c.libelle.clone(), &entete);
    }
    let ligne_entete = ligne;
    ligne += 1;
    let nombre_de = |c: &Colonne| -> Option<&'static str> {
        match c.genre {
            Genre::Montant => Some("# ##0.00 \u{20ac}"),
            Genre::Nombre => Some("# ##0.##"),
            Genre::Taux => Some("0.000##"),
            Genre::Texte => None,
        }
    };
    for (d, genre) in rangees(t) {
        let (gras, corps) = match genre {
            SorteDeRangee::TotalGeneral => (true, 12),
            SorteDeRangee::SousTotal | SorteDeRangee::Partie => (true, CORPS_DU_CLASSEUR),
            SorteDeRangee::Ligne | SorteDeRangee::Detail => (false, CORPS_DU_CLASSEUR),
        };
        // Le detail d'une ligne, comme au PDF : en gris, sa premiere case ecrite en retrait (`en_retrait`).
        let detail = genre == SorteDeRangee::Detail;
        let premiere = t.colonnes.iter().position(|c| d.val(c.cle).is_some_and(|v| !matches!(v, Val::Txt(s) if s.is_empty())));
        for (i, c) in t.colonnes.iter().enumerate() {
            let texte = Style { gras, corps, gris: detail, retrait: detail && premiere == Some(i), ..Style::CLASSEUR };
            let nombre = Style { format: nombre_de(c), ..texte.clone() };
            ecrire_cellule(&mut ws, ligne, i as u16, d.val(c.cle), &nombre, &texte);
        }
        ligne += 1;
    }
    let simple = Style::CLASSEUR;
    for a in t.a_dire() {
        ligne += 1;
        ws.texte(ligne, 0, format!("! {}", a), &simple);
        ligne += 1;
    }
    for s in &t.sources.ecrites() {
        ws.texte(ligne, 0, format!("Source : {}", s), &simple);
        ligne += 1;
    }
    for (i, c) in t.colonnes.iter().enumerate() {
        ws.largeur(i as u16, i as u16, if c.a_droite() { 14 } else { 26 });
    }
    ws.figer(ligne_entete + 1);
    ws.octets()
}

// --------------------------------------------------------------- html / pdf

const CSS: &str = "\n* { font-family: Arial, sans-serif; }\nbody { font-size: 7pt; color: #2C3E50; }\nh1 { font-size: 11pt; color: #B22222; margin: 0 0 1pt 0;\n     text-transform: uppercase; letter-spacing: 0.5pt; }\n.sub { font-size: 6.8pt; color: #555; margin: 0 0 6pt 0; }\n.rs { font-size: 8.5pt; font-weight: bold; color: #2C3E50; margin: 0 0 1pt 0; }\ntable { width: 100%; border-collapse: collapse; }\nth { font-size: 6pt; color: #B22222; text-transform: uppercase;\n     letter-spacing: 0.3pt; text-align: left; padding: 0 3pt 2pt 0;\n     border-bottom: 0.7pt solid #B22222; }\ntd { font-size: 7pt; padding: 1.6pt 3pt 1.6pt 0; border-bottom: 0.3pt solid #eee; }\nth.n, td.n { text-align: right; }\ntr.total td { font-weight: bold; border-top: 0.5pt solid #999;\n              border-bottom: 0.5pt solid #999; }\ntr.general td { font-weight: bold; font-size: 8pt; color: #B22222; }\ntr.detail td { color: #777; }\n.note { font-size: 6.3pt; color: #777; margin: 6pt 0 0 0; }\n.source { font-size: 6pt; color: #999; margin: 2pt 0 0 0; }\n";

/// `tableaux._e`.
fn echapper(v: &str) -> String {
    v.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// `html_tableau`.
pub fn html_tableau(t: &Tableau, ctx: Option<&Contexte>) -> R<Vec<u8>> {
    let mut corps = String::new();
    for (d, genre) in rangees(t) {
        let mut cel = String::new();
        for c in &t.colonnes {
            let v = d.get(c.cle);
            let s = if matches!(v, Some(None)) && c.genre == Genre::Montant && genre.est_une_ligne() {
                "&mdash;".to_string()
            } else {
                echapper(&texte(v.and_then(|x| x.as_ref()), c))
            };
            cel.push_str(&format!("<td{}>{}</td>", if c.a_droite() { " class='n'" } else { "" }, s));
        }
        corps.push_str(&format!("<tr{}>{}</tr>", classe_html(genre).iter().map(|classe| format!(" class='{}'", classe)).collect::<String>(), cel));
    }
    let th: String = t.colonnes.iter().map(|c| format!("<th{}>{}</th>", if c.a_droite() { " class='n'" } else { "" }, echapper(&c.libelle))).collect();
    let nom = lire_nom(ctx);
    let tete = format!(
        "{}<h1>{}</h1><p class='sub'>{}{}</p>",
        // Le nom de la compagnie, quand il est dit ; sinon la page n'en a pas la ligne.
        nom.map(|nom| format!("<p class='rs'>{}</p>", echapper(nom))).into_iter().collect::<String>(),
        echapper(&t.titre),
        echapper(&t.periode),
        if t.donnees_personnelles { " &mdash; porte des données personnelles" } else { "" }
    );
    let pied: String = t.a_dire().map(|a| format!("<p class='note'>! {}</p>", echapper(a))).collect::<String>()
        + &t.sources.ecrites().iter().map(|s| format!("<p class='source'>Source : {}</p>", echapper(s))).collect::<String>();
    let page = format!(
        "<!DOCTYPE html><html lang='fr'><head><meta charset='utf-8'><title>{} — {}</title><style>{} body{{font-size:10pt;margin:24px}}td,th{{font-size:9pt}}</style></head><body>{}<table><tr>{}</tr>{}</table>{}</body></html>",
        echapper(&t.titre),
        echapper(&t.periode),
        CSS,
        tete,
        th,
        corps,
        pied
    );
    Ok(page.into_bytes())
}

const PAGE_LARGEUR: pdf::Mesure = mesure!("841.89");
const PAGE_HAUTEUR: pdf::Mesure = mesure!("595.28");
pub(crate) const ROUGE: &str = "#B22222";
pub(crate) const ENCRE: &str = "#2C3E50";

const CHASSE: pdf::Mesure = mesure!("3.9");
const CHASSE_ENTETE: pdf::Mesure = mesure!("4.2");
const MARGE_CELLULE: pdf::Mesure = mesure!("3");
/// La ligne de texte la plus longue, en caracteres, avant qu'elle raccourcisse.
const LIGNE_DE_TEXTE: usize = 40;

/// La largeur d'un mot, en caracteres moyens (`CHASSE`) : une majuscule, un « … », un M sont plus larges que la
/// moyenne, un i ou un point plus etroits (les avances de Liberation Sans, la police des etats, en milliemes : 556 pour
/// un chiffre, 667 a 778 pour une majuscule, 833 pour M et m, 1000 pour « … », 222 a 278 pour i, l, le point). Le mot le
/// plus long d'une colonne s'y mesure ainsi : il ne se coupe jamais en son milieu.
fn largeur_d_un_mot(mot: &str) -> pdf::Mesure {
    mot.chars()
        .map(|c| match c {
            'M' | 'W' | 'm' | '…' => mesure!("1.8"),
            'C' | 'D' | 'G' | 'H' | 'N' | 'O' | 'Q' | 'R' | 'U' | 'w' => mesure!("1.4"),
            'i' | 'j' | 'l' | 'f' | 't' | 'r' | 'I' | '.' | ',' | ':' | ';' | '\'' | '!' | '|' => mesure!("0.6"),
            c if c.is_uppercase() => mesure!("1.25"),
            _ => pdf::Mesure::UN,
        })
        .sum()
}

/// La largeur de chaque colonne, en fraction de la largeur utile. Une longueur s'y compte en caracteres (gonfles d'un
/// dixieme pour un total, de trois pour le total general), le mot le plus long par `largeur_d_un_mot` ; une largeur en
/// points.
pub(crate) fn fractions(entetes: &[(String, bool)], rangees: &[(Vec<String>, SorteDeRangee)], utile: pdf::Mesure) -> Vec<pdf::Mesure> {
    use pdf::Mesure;
    let n = entetes.len();
    let mut plus_long = vec![Mesure::ZERO; n];
    let mut plus_long_mot = vec![Mesure::ZERO; n];
    let mut mot_entete = vec![Mesure::ZERO; n];
    for (i, (libelle, _)) in entetes.iter().enumerate() {
        mot_entete[i] = libelle.split(socle::texte::blanc).map(|m| m.chars().count()).fold(0, usize::max) * Mesure::UN;
    }
    let gonfle = |caracteres: Mesure, genre: SorteDeRangee| {
        let gonflement = match genre {
            SorteDeRangee::SousTotal | SorteDeRangee::Partie => mesure!("1.1"),
            SorteDeRangee::TotalGeneral => mesure!("1.3"),
            SorteDeRangee::Ligne | SorteDeRangee::Detail => Mesure::UN,
        };
        caracteres * gonflement
    };
    for (cellules, genre) in rangees {
        for (i, c) in cellules.iter().take(n).enumerate() {
            plus_long[i] = plus_long[i].max(gonfle(c.chars().count() * Mesure::UN, *genre));
            for m in c.split(socle::texte::blanc).filter(|m| !m.is_empty()) {
                plus_long_mot[i] = plus_long_mot[i].max(gonfle(largeur_d_un_mot(m), *genre));
            }
        }
    }
    let texte: Vec<bool> = entetes.iter().map(|(_, a_droite)| !a_droite).collect();
    let besoins = |ligne: usize| -> Vec<Mesure> {
        (0..n)
            .map(|i| {
                let lg = if texte[i] { plus_long[i].min(ligne * Mesure::UN).max(plus_long_mot[i]) } else { plus_long[i] };
                (lg * CHASSE).max(mot_entete[i] * CHASSE_ENTETE) + 2 * MARGE_CELLULE
            })
            .collect()
    };
    let somme_de = |b: &[Mesure]| b.iter().sum::<Mesure>();
    // La ligne de texte la plus longue, en caracteres : elle raccourcit jusqu'a ce que les colonnes tiennent.
    let mut ligne = LIGNE_DE_TEXTE;
    let mut b = besoins(ligne);
    while somme_de(&b) > utile && ligne > 8 {
        ligne -= 2;
        b = besoins(ligne);
    }
    let total = somme_de(&b);
    b.iter()
        .map(|x| match x.sur(total) {
            Some(f) => f,
            None => unreachable!("chaque colonne a sa marge : le total n'est pas nul"),
        })
        .collect()
}

pub(crate) fn filets(couleur: &str, epaisseur: pdf::Mesure) -> Option<pdf::Filet> {
    Some(pdf::Filet { couleur: couleur.to_string(), epaisseur })
}

/// Un paragraphe d'un seul morceau droit, à gauche ; sans couleur, celle de la police.
pub(crate) fn paragraphe(texte: String, gras: bool, taille: pdf::Mesure, couleur: Option<&str>, majuscules: bool, avant: pdf::Mesure, apres: pdf::Mesure) -> pdf::Bloc {
    pdf::Bloc::Paragraphe(pdf::Paragraphe {
        morceaux: vec![pdf::Morceau { texte, gras, italique: false, couleur: None }],
        taille: Some(taille),
        couleur: couleur.map(str::to_string),
        alignement: pdf::Alignement::Gauche,
        majuscules,
        espace_avant: avant,
        espace_apres: apres,
        retrait: pdf::Mesure::ZERO,
    })
}

/// Une ligne maigre de cellules en texte, sans rien d'autre.
pub(crate) fn ligne_de(cellules: Vec<String>) -> pdf::Ligne {
    pdf::Ligne {
        cellules: cellules.into_iter().map(pdf::Cellule::Texte).collect(),
        gras: false,
        fond: None,
        couleur: None,
        taille: None,
        filet_haut: None,
        filet_bas: None,
    }
}

/// La description (FORMAT.md) d'un etat -- A4 dans le sens que l'etat choisit (`OrientationDeLaPage`), son titre, son
/// tableau, ses notes. `entetes` : (libelle, a droite) ; `rangees` : (cellules en texte, ce qu'est la rangee).
pub(crate) fn description_pdf(
    titre: &str, periode: &str, nom: Option<&str>, sous_titre: &str, pied: &str, entetes: &[(String, bool)], rangees: &[(Vec<String>, SorteDeRangee)], notes: &[String],
    sources: &[String], orientation: OrientationDeLaPage,
) -> pdf::Description {
    let (largeur, hauteur) = orientation.dimensions();
    let fr = fractions(entetes, rangees, largeur - mesure!("68"));
    // Un etat qui detaille ses lignes (les virements et leurs paies) les ecrit en gras, et leur detail en gris.
    let detaille = rangees.iter().any(|(_, genre)| *genre == SorteDeRangee::Detail);
    let colonnes = fr
        .iter()
        .zip(entetes)
        .map(|(f, e)| pdf::ColonneTableau { largeur: *f, alignement: if e.1 { pdf::Alignement::Droite } else { pdf::Alignement::Gauche } })
        .collect();
    let lignes = rangees
        .iter()
        .map(|(cellules, genre)| {
            let mut l = ligne_de(cellules.clone());
            if *genre == SorteDeRangee::Ligne && detaille {
                l.gras = true;
            } else if *genre == SorteDeRangee::Detail {
                l.couleur = Some("#777777".to_string());
            } else if *genre == SorteDeRangee::SousTotal {
                l.gras = true;
                l.filet_haut = filets("#999999", mesure!("0.5"));
                l.filet_bas = filets("#999999", mesure!("0.5"));
            } else if *genre == SorteDeRangee::TotalGeneral {
                l.gras = true;
                l.taille = Some(mesure!("8"));
                l.couleur = Some(ROUGE.to_string());
                l.filet_haut = filets("#999999", mesure!("0.5"));
                l.filet_bas = filets("#999999", mesure!("0.5"));
            }
            l
        })
        .collect();
    let mut entete = ligne_de(entetes.iter().map(|e| e.0.clone()).collect());
    entete.gras = true;
    entete.taille = Some(mesure!("6.3"));
    entete.couleur = Some(ROUGE.to_string());
    entete.filet_bas = filets(ROUGE, mesure!("0.7"));
    let mut blocs: Vec<pdf::Bloc> = Vec::new();
    let zero = pdf::Mesure::ZERO;
    if let Some(nom) = nom {
        blocs.push(paragraphe(nom.to_string(), true, mesure!("8.5"), None, false, zero, mesure!("1")));
    }
    blocs.push(paragraphe(titre.to_string(), true, mesure!("11"), Some(ROUGE), true, zero, mesure!("1")));
    blocs.push(paragraphe(sous_titre.to_string(), false, mesure!("6.8"), Some("#555555"), false, zero, mesure!("6")));
    blocs.push(pdf::Bloc::Tableau(pdf::Tableau {
        colonnes,
        entete: Some(vec![entete]),
        lignes: Some(lignes),
        taille: Some(mesure!("7")),
        couleur: Some(ENCRE.to_string()),
        interligne: None,
        marge_cellule: pdf::MargeCellule { haut: mesure!("1.6"), droite: mesure!("3"), bas: mesure!("1.6"), gauche: mesure!("3") },
        filet_lignes: filets("#EEEEEE", mesure!("0.3")),
        filets_cellules: None,
        espace_avant: zero,
        espace_apres: zero,
    }));
    for a in notes {
        blocs.push(paragraphe(format!("! {}", a), false, mesure!("6.3"), Some("#777777"), false, mesure!("6"), zero));
    }
    for src in sources {
        blocs.push(paragraphe(format!("Source : {}", src), false, mesure!("6"), Some("#999999"), false, mesure!("2"), zero));
    }
    pdf::Description {
        format: fabrique_pdf::FORMAT,
        nombre_de_pages: None,
        page: Some(pdf::Page {
            largeur,
            hauteur,
            marges: pdf::Marges { haut: mesure!("40"), droite: mesure!("34"), bas: mesure!("40"), gauche: mesure!("34") },
        }),
        police: Some(pdf::Police { taille: mesure!("7"), interligne: mesure!("1.25"), couleur: ENCRE.to_string() }),
        style: None,
        logo: None,
        titre: Some(format!("{} — {}", titre, periode)),
        documents: vec![pdf::Document::Blocs(blocs)],
        entete_page: Some(pdf::Repere {
            gauche: Some(format!("{} — {} (suite)", titre, periode)),
            centre: None,
            droite: None,
            taille: Some(mesure!("8.5")),
            couleur: Some(ENCRE.to_string()),
            gras: true,
            distance: mesure!("24"),
            premiere_page: false,
            image: None,
        }),
        pied_page: Some(pdf::Repere {
            gauche: Some(pied.to_string()),
            centre: None,
            droite: Some("page {page} sur {pages}".to_string()),
            taille: Some(mesure!("6.5")),
            couleur: Some("#777777".to_string()),
            gras: false,
            distance: mesure!("20"),
            premiere_page: true,
            image: None,
        }),
    }
}

/// `pdf_fabrique` : les octets du PDF mis en page par la fabrique. Un refus de la fabrique est `Refuse`.
pub fn pdf_fabrique(description: &pdf::Description) -> R<Vec<u8>> {
    fabrique_pdf::fabriquer(description).map_err(|r| crate::fabrique::echec(r).reformuler(|p| format!("PDF impossible : la fabrique de PDF refuse cet état ({}). Aucun PDF n'est fait autrement.", p)))
}

/// Le retrait du detail d'une ligne au PDF : des espaces insecables devant sa premiere case ecrite.
const RETRAIT_DU_DETAIL: &str = "\u{a0}\u{a0}\u{a0}";

/// Les cellules d'une rangee au PDF : celles du detail d'une ligne en retrait (sa premiere case ecrite), les autres
/// telles quelles.
fn en_retrait(mut cellules: Vec<String>, genre: SorteDeRangee) -> Vec<String> {
    if genre == SorteDeRangee::Detail {
        if let Some(c) = cellules.iter_mut().find(|c| !c.is_empty()) {
            c.insert_str(0, RETRAIT_DU_DETAIL);
        }
    }
    cellules
}

/// `pdf_tableau` : A4 dans le sens de l'etat (`Tableau::orientation`), l'en-tete des colonnes a chaque page, un pied
/// numerote.
pub fn pdf_tableau(t: &Tableau, ctx: Option<&Contexte>) -> R<Vec<u8>> {
    // Sous le titre : la periode, ce qui la precise quand l'etat le dit, et s'il porte des donnees personnelles.
    let morceaux: Vec<&str> = std::iter::once(t.periode.as_str())
        .chain(t.sous_titre.as_deref())
        .chain(t.donnees_personnelles.then_some("porte des données personnelles"))
        .collect();
    let sous = morceaux.join(" — ");
    let rangs: Vec<(Vec<String>, SorteDeRangee)> = rangees(t).into_iter().map(|(d, genre)| (t.colonnes.iter().map(|c| cellule_lisible(d, c, genre)).collect(), genre)).collect();
    let rangs: Vec<(Vec<String>, SorteDeRangee)> = rangs.into_iter().map(|(cellules, genre)| (en_retrait(cellules, genre), genre)).collect();
    let entetes: Vec<(String, bool)> = t.colonnes.iter().map(|c| (c.libelle.clone(), c.a_droite())).collect();
    let d = description_pdf(&t.titre, &t.periode, lire_nom(ctx), &sous, &format!("{} — {}", t.titre, t.periode), &entetes, &rangs, &t.a_dire().map(str::to_string).collect::<Vec<_>>(), &t.sources.ecrites(), t.orientation);
    pdf_fabrique(&d)
}

// ------------------------------------------------------------------ l'ecriture

/// Les octets d'un tableau dans son format.
pub fn octets(t: &Tableau, ctx: Option<&Contexte>) -> R<Vec<u8>> {
    match t.format {
        FormatDExport::Csv => csv_tableau(t, ctx),
        FormatDExport::Tsv => tsv_tableau(t, ctx),
        FormatDExport::Xlsx => xlsx_tableau(t, ctx),
        FormatDExport::Pdf => pdf_tableau(t, ctx),
        FormatDExport::Html => html_tableau(t, ctx),
        FormatDExport::Json => json_tableau(t, ctx),
        autre @ (FormatDExport::Fec
        | FormatDExport::Ximport
        | FormatDExport::Oxygene
        | FormatDExport::Sage
        | FormatDExport::Quadra
        | FormatDExport::Ebp
        | FormatDExport::Pennylane) => Err(refus(socle::mots!("Format inconnu pour cet état : « {} ».", autre))),
    }
}

/// Le format demande, s'il est l'un de `formats`. (Le XLSX et le PDF sont toujours
/// disponibles : ni openpyxl ni la fabrique externe ne sont plus en jeu.) Une demande sans format n'en est aucun.
pub fn format_possible(fmt: Option<FormatDExport>, formats: &[FormatDExport]) -> R<FormatDExport> {
    match fmt {
        Some(f) if formats.contains(&f) => Ok(f),
        autre => {
            let ecrit = match autre {
                Some(f) => f.as_str(),
                None => "",
            };
            Err(refus(socle::mots!("Format inconnu pour cet état : « {} ». Les formats possibles sont {}.", ecrit, formats.iter().map(|f| f.as_str()).collect::<Vec<_>>().join(", "))))
        }
    }
}

/// Ecrit le tableau dans `dossier/nom.<ext>` (`tsv` s'ecrit `.txt`) et rend le chemin.
pub fn ecrire(t: &mut Tableau, dossier: &Path, nom: &str, ctx: &Contexte) -> R<PathBuf> {
    std::fs::create_dir_all(dossier).map_err(|e| socle::echec::du_disque(&dossier, &e).reclasser(Classe::Disque))?;
    let ext = if t.format == FormatDExport::Tsv { "txt" } else { t.format.as_str() };
    let chemin = dossier.join(format!("{}.{}", nom, ext));
    let contenu = octets(t, Some(ctx))?;
    std::fs::write(&chemin, contenu).map_err(|e| socle::echec::du_disque(&chemin, &e).reclasser(Classe::Disque))?;
    t.fichier = Some(chemin.clone());
    Ok(chemin)
}

// ------------------------------------------------------------------ petits outils

/// « Décembre 2026 » : le mois d'un etat (sa periode, son titre, ses sections), avec ses accents, la majuscule en tete
/// (`Graphie::TitreAccentue`).
pub fn libelle_mois(m: Mois) -> String {
    m.libelle(socle::mois::Graphie::TitreAccentue)
}

/// AAAA-MM-JJ -> JJ/MM/AAAA ; le reste tel quel.
pub fn jj(iso: &str) -> String {
    let c: Vec<char> = iso.chars().collect();
    if c.len() >= 10 && c[4] == '-' {
        format!("{}/{}/{}", c[8..10].iter().collect::<String>(), c[5..7].iter().collect::<String>(), c[..4].iter().collect::<String>())
    } else {
        iso.to_string()
    }
}

/// LE SALARIE TEL QU'UN ETAT L'IMPRIME, comme l'ecran le nomme (`ChampsSalarie::nomme` : « CHAMPMESLÉ Hortense »).
pub fn qui(fiche: &droit::fiche::FicheSalarie) -> R<String> {
    fiche.nom.exigee(fiche, droit::fiche::CaseSalarie::Nom)?;
    Ok(qui_souple(fiche))
}

/// Le « qui » d'une fiche qui n'a peut-etre pas de nom : vide si elle n'en dit aucun.
pub fn qui_souple(fiche: &droit::fiche::ChampsSalarie) -> String {
    fiche.nomme().into_iter().collect()
}

/// CE QUI RANGE DES NOMS DANS L'ORDRE ALPHABETIQUE : le nom sans ses accents (« ÉTIENNE » entre « DURAND » et « FERRAND »).
pub fn au_rang(nom: &str) -> String {
    socle::texte::ascii_nfkd(nom)
}

