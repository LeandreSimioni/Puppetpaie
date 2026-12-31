//! LES OPERATIONS QU'UNE PHRASE DIT : les mots qui la nomment, et ce que le calcul fait alors.

use super::{notion, FaconDeFaire};
use crate::avis::{Avis, PhraseCourte, Selon};
use crate::grammaire::arrondis::MotDesArrondis;
use crate::grammaire::{Lecteur, Lu, MotDeLaPaie, Regle};
use crate::source::Fondement;
use socle::arrondi::{Arrondi, Unite, Vers};
use socle::date::Jour;
use socle::echec::R;
use socle::forme::AuMoinsUn;
use socle::grandeurs::{Coefficient, Grandeur, Heures, HeuresSupplementaires, Montant, NonNul, Par, SorteDHeures};
use std::collections::BTreeSet;

/// Une operation ne se fabrique que d'une phrase qui dit ses mots.
pub(super) trait Operation: Sized {
    fn mots() -> Vec<Lu>;
    fn dite_par(source: Fondement) -> Self;
}

macro_rules! operations {
    ($($(#[$m:meta])* pub struct $nom:ident: [$($mot:expr),*];)*) => {
        $($(#[$m])*
        #[derive(Debug, Clone)]
        pub struct $nom {
            pub source: Fondement,
        }

        impl Operation for $nom {
            fn mots() -> Vec<Lu> {
                vec![$($mot),*]
            }

            fn dite_par(source: Fondement) -> $nom {
                $nom { source }
            }
        })*
    };
}

operations! {
    /// Une somme rapportee a des heures.
    pub struct Rapportee: [Lu::Regle(Regle::RapporteA), notion("heure")];
    /// Le produit d'une remuneration et d'un coefficient.
    pub struct Produit: [Lu::Regle(Regle::DesArrondis(MotDesArrondis::ProduitDe)), notion("coefficient")];
    /// Une majoration, sur les heures faites au-dela.
    pub struct SurLesHeuresFaites: [Lu::Regle(Regle::Effectue), Lu::Regle(Regle::AuDelaDe), notion("heure")];
    /// Une assiette, multipliee par son coefficient majore.
    pub struct AssietteMajoree: [notion("majoration_de_l_assiette")];
    /// Ce que la limite du mois laisse encore.
    pub struct DansLaLimite: [Lu::Regle(Regle::DansLaLimiteDe), Lu::Mot(MotDeLaPaie::Plafond), notion("mensuel")];
    /// Plusieurs contrats du meme metier, comptes une fois.
    pub struct UnSeul: [notion("plusieurs_contrats"), notion("meme_metier"), notion("un_seul_emploi")];
    /// Le taux officiel d'un jour.
    pub struct AuTauxDuJour: [notion("taux_officiel"), notion("jour"), notion("mission")];
    /// Recu le jour du paiement.
    pub struct RecuAuPaiement: [notion("reception"), notion("jour"), notion("paiement")];
    /// Ce qui n'est plus a jour vaut encore, et se dit.
    pub struct ContinueDeValoir: [notion("continuer_de_valoir"), notion("avertissement")];
    /// La derniere tranche vaut pour tout ce qui suit.
    pub struct PourLesSuivantes: [notion("les_suivantes")];
    /// Etre dans la liste officielle.
    pub struct DansLaListe: [notion("liste_officielle"), notion("emplois_du_spectacle")];
    /// Le pays auquel un territoire est rattache.
    pub struct AuPaysDeRattachement: [notion("pays_de_rattachement")];
    /// Ce qu'une deliberation institue, et rien sans elle.
    pub struct ParDeliberation: [notion("deliberation")];
    /// Une somme negative s'ecrit zero ; ce qui manque est un credit.
    pub struct NulSiNegatif: [notion("auquel_cas"), notion("montant_nul")];
    /// Entre la loi et la convention, ce qui est le plus favorable au salarie.
    pub struct LePlusFavorable: [notion("loi"), notion("accord_collectif"), notion("plus_favorable")];
    /// Porte a l'entier du dessus.
    pub struct AuSuperieur: [Lu::Regle(Regle::DesArrondis(MotDesArrondis::A(Unite::Entier))), notion("immediatement_superieur")];
}

impl LePlusFavorable {
    /// Ce que la convention donne de plus que la loi, si elle donne plus.
    pub fn de_la_convention<T: PartialOrd>(&self, loi: T, convention: T) -> Option<T> {
        (convention > loi).then_some(convention)
    }
}

impl Rapportee {
    pub fn aux(&self, somme: Montant, heures: NonNul<Heures>) -> Par<Montant, Heures> {
        somme.par(heures)
    }
}

impl Produit {
    pub fn de(&self, revenus: Montant, coefficient: Coefficient) -> Montant {
        (revenus * coefficient).au_centime()
    }
}

impl SurLesHeuresFaites {
    pub fn majoration(&self, heures: HeuresSupplementaires, prix: Par<Montant, Heures>, taux: Coefficient) -> Montant {
        (heures.en_heures() * prix) * taux
    }
}

impl AssietteMajoree {
    pub fn de(&self, assiette: Montant, majore: Coefficient) -> Montant {
        (assiette * majore).au_centime()
    }
}

impl DansLaLimite {
    pub fn reste(&self, limite: Montant, deja: Montant) -> Montant {
        Montant::ZERO.max(limite - deja)
    }
}

impl UnSeul {
    pub fn compte<M: Ord>(&self, metiers: impl IntoIterator<Item = M>) -> usize {
        metiers.into_iter().collect::<BTreeSet<M>>().len()
    }
}

impl AuTauxDuJour {
    /// Celui des taux, dates du plus ancien au plus recent, qui est en vigueur le jour de la mission.
    pub(crate) fn de<T>(&self, taux: impl DoubleEndedIterator<Item = (Jour, T)>, mission: Jour) -> Option<T> {
        crate::missions::en_vigueur(taux, mission)
    }
}

impl RecuAuPaiement {
    pub fn recu_le(&self, paye_le: Jour) -> Jour {
        paye_le
    }
}

impl ContinueDeValoir {
    pub fn avertir(&self, phrase: PhraseCourte, selon: impl Into<Selon>) -> Avis {
        Avis::avertir(phrase, selon.into().joint(&self.source))
    }
}

impl PourLesSuivantes {
    pub fn de<'p, T>(&self, tranches: &'p AuMoinsUn<T>) -> &'p T {
        tranches.dernier()
    }
}

impl DansLaListe {
    pub fn y_est<T>(&self, emploi: Option<T>) -> bool {
        emploi.is_some()
    }
}

impl AuPaysDeRattachement {
    pub fn de<'p>(&self, pays: &'p socle::pays::Pays) -> &'p socle::pays::CodePays {
        match &pays.rattachement {
            Some(rattachement) => rattachement,
            None => &pays.code,
        }
    }
}

impl ParDeliberation {
    pub fn taux(&self, institue: Option<crate::mobilite::TauxDeLaCommune>) -> crate::mobilite::TauxDeLaCommune {
        match institue {
            Some(taux) => taux,
            None => crate::mobilite::TauxDeLaCommune::AUCUN,
        }
    }
}

impl NulSiNegatif {
    /// Ce qui s'ecrit, et le credit.
    pub fn ecrit(&self, du: Montant) -> (Montant, Montant) {
        (du.max(Montant::ZERO), (-du).max(Montant::ZERO))
    }
}

impl AuSuperieur {
    pub fn de<G: Grandeur>(&self, g: G) -> G {
        Arrondi::a(Unite::Entier, Vers::LeHaut).de(g)
    }
}

impl Lecteur<'_> {
    /// L'OPERATION QUE CES TEXTES DISENT, s'ils parlent de `sujets` et que ses mots y sont.
    pub(super) fn operation<O: Operation>(&self, textes: &Fondement, sujets: &[Lu], formules: &mut Vec<String>) -> R<O> {
        let FaconDeFaire { source } = self.facon(textes, sujets, formules)?;
        self.dite(textes, sujets, source)
    }

    pub(super) fn dite<O: Operation>(&self, textes: &Fondement, sujets: &[Lu], source: Fondement) -> R<O> {
        match (textes.sources().first(), O::mots().iter().find(|m| !sujets.contains(m))) {
            (_, None) => Ok(O::dite_par(source)),
            (Some(s), Some(tu)) => Err(self.faute(s, &format!("elle ne dit pas « {} », que son calcul demande", self.nom_de(tu)))),
            (None, Some(_)) => Err(socle::fichiers::absent("le texte d'une opération")),
        }
    }
}
