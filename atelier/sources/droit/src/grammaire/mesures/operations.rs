//! LES OPERATIONS QU'UNE PHRASE DIT : les mots qui la nomment, et ce que le calcul fait alors.

use super::{notion, FaconDeFaire, NIE};
use crate::avis::{Avis, PhraseCourte, Selon};
use crate::grammaire::arrondis::MotDesArrondis;
use crate::grammaire::seuils::Effet;
use crate::grammaire::{Lecteur, Lu, MotDeLaPaie, Regle};
use crate::source::Fondement;
use socle::conditions::{AuLieuHabituel, CaisseDesConges};
use socle::arrondi::{Arrondi, Unite, Vers};
use socle::date::{Anciennete, Duree, EnMois, Jour};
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
    /// De deux formules, la plus avantageuse pour le salarie.
    pub struct LaPlusAvantageuse: [notion("plus_favorable"), Lu::Regle(Regle::Vaut)];
    /// Au prorata des mois complets.
    pub struct ParMoisComplets: [Lu::Regle(Regle::AuProrata), notion("mois_complets")];
    /// Une prime annuelle, a due proportion des mois qu'on prend.
    pub struct PrimeAuProrata: [notion("prime"), Lu::Regle(Regle::Annuel), Lu::Regle(Regle::DansLaLimiteDe), Lu::Regle(Regle::AuProrata)];
    /// Une indemnite qui n'est jamais sous celle du licenciement.
    pub struct AuMoinsCelleDuLicenciement: [NIE, notion("pouvoir"), Lu::Regle(Regle::InferieurA), notion("indemnite")];
    /// Sans CSG, jusqu'a ce que la loi ou la convention doit.
    pub struct JusquAuDu: [notion("exclu_du_calcul"), Lu::Regle(Regle::DansLaLimiteDe), notion("accord_collectif"), notion("loi")];
    /// Exoneree jusqu'au plafond d'une annee.
    pub struct JusquAuPlafond: [Lu::Regle(Regle::DansLaLimiteDe), Lu::Regle(Regle::Annuel), Lu::Mot(MotDeLaPaie::Plafond), notion("rupture"), notion("contrat_de_travail")];
    /// Imposee au-dela du plafond seulement.
    pub struct ImposeeAuDelaDuPlafond: [Lu::Regle(Regle::AuDelaDe), Lu::Mot(MotDeLaPaie::Plafond), notion("imposable")];
    /// Une loi qui ne dit pas quand elle vaut : le lendemain de sa publication.
    pub struct LendemainDeLaPublication: [notion("loi"), notion("entree_en_vigueur"), notion("defaut"), notion("lendemain"), notion("publication")];
    /// Une indemnite qui s'impose comme un salaire, hors de ce que la suite en exonere.
    pub struct ImposeeCommeUnSalaire: [notion("indemnite"), notion("rupture"), notion("imposable")];
    /// Une indemnite imposable qui ne cotise pas, dans la limite dite.
    pub struct ExonereeDeCotisations: [notion("pension_de_retraite"), Lu::Regle(Regle::YCompris), notion("imposable"), notion("montants_prevus")];
    /// Jamais moins que ce que le salarie aurait gagne en travaillant.
    pub struct AuMoinsLeMaintien: [NIE, notion("pouvoir"), Lu::Regle(Regle::InferieurA), Lu::Mot(MotDeLaPaie::Remuneration), notion("continuer_a_travailler")];
    /// Une indemnite, deux fois celle de la loi.
    pub struct LeDouble: [notion("indemnite"), notion("double")];
    /// Un lieu habituel : jamais celui d'un deplacement.
    pub struct LieuHabituel: [notion("lieu_habituel"), Lu::Regle(Regle::Effet(Effet::Assujetti)), notion("siege_social")];
    /// Une fin de contrat se signale, sauf quand une seule DSN le porte en entier.
    pub struct FinSignalee: [notion("une_seule_dsn"), notion("mensuel"), Lu::Regle(Regle::DansLesAutresCas), notion("signalement")];
    /// Un contrat du spectacle, dont les DSN precedentes disent l'historique.
    pub struct HistoriqueReconstitue: [notion("organisme_de_l_assurance_chomage"), notion("pouvoir"), notion("cinema_spectacle"), notion("historique"), notion("attestation_employeur")];
    /// Une somme comprise dans le montant global.
    pub struct Comprise: [notion("montant_global"), Lu::Regle(Regle::YCompris)];
    /// Une somme, reduite de la CSG qui se deduit de l'impot.
    pub struct ReduiteDeLaCsgDeductible: [Lu::Regle(Regle::ReduitDe), notion("csg"), notion("deductible")];
    /// La CSG et la CRDS des heures en plus exonerees, dont rien ne se deduit.
    pub struct CsgDesHeuresExonerees: [notion("csg"), notion("crds"), notion("heures_en_plus"), Lu::Regle(Regle::Effet(Effet::Exonere)), Lu::Regle(Regle::Non), notion("deductible")];
    /// Porte a l'entier du dessus.
    pub struct AuSuperieur: [Lu::Regle(Regle::DesArrondis(MotDesArrondis::A(Unite::Entier))), notion("immediatement_superieur")];
}

impl LePlusFavorable {
    /// Ce que la convention donne de plus que la loi, si elle donne plus.
    pub fn de_la_convention<T: PartialOrd>(&self, loi: T, convention: T) -> Option<T> {
        (convention > loi).then_some(convention)
    }
}

impl LaPlusAvantageuse {
    pub fn de(&self, une: Montant, autre: Montant) -> Montant {
        une.max(autre)
    }
}

impl ReduiteDeLaCsgDeductible {
    pub fn de(&self, brut: Montant, csg_deductible: Montant) -> Montant {
        brut - csg_deductible
    }
}

impl CsgDesHeuresExonerees {
    /// Leur assiette, pour la part de leur net que l'exoneration retient.
    pub fn assiette(&self, des_heures: Montant, exonere: Montant, net: NonNul<Montant>) -> Montant {
        (exonere.par(net) * des_heures).au_centime()
    }
}

impl ParMoisComplets {
    pub fn de(&self, anciennete: Anciennete) -> Anciennete {
        anciennete.mois_complets()
    }
}

impl PrimeAuProrata {
    pub fn de(&self, primes: Montant, mois: Duree<EnMois>) -> Montant {
        mois.part_de_l_annee(primes)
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

impl LeDouble {
    pub fn de(&self, montant: Montant) -> Montant {
        montant + montant
    }
}

impl LieuHabituel {
    /// Le lieu ecrit au contrat, quand il peut etre celui d'un deplacement.
    pub fn d_un_deplacement(&self, habituel: AuLieuHabituel, ecrit: Option<String>) -> Option<String> {
        ecrit.filter(|_| !habituel.vraie())
    }
}

impl FinSignalee {
    /// La DSN du mois dit la fin d'un contrat.
    pub fn dans_celle_du_mois(&self, signalee: bool) -> bool {
        !signalee
    }
}

impl HistoriqueReconstitue {
    /// Ce que la DSN sait d'un contrat commence un mois d'avant ; `a_la_caisse` : il est declare a la caisse des Conges Spectacles.
    pub fn connu(&self, a_la_caisse: CaisseDesConges) -> crate::natures::ConnuDeLaDsn {
        match a_la_caisse.vraie() {
            true => crate::natures::ConnuDeLaDsn::Reconstitue,
            false => crate::natures::ConnuDeLaDsn::DejaDeclare,
        }
    }
}

impl Comprise {
    pub fn dans(&self, global: Montant, somme: Montant) -> Montant {
        global + somme
    }
}

impl AuMoinsLeMaintien {
    pub fn de(&self, dixieme: Montant, maintien: Montant) -> crate::conges::IndemniteDesJours {
        let maintien = maintien.au_centime();
        crate::conges::IndemniteDesJours { dixieme, maintien, retenu: maintien.max(dixieme), regle: if dixieme > maintien { "dixieme" } else { "maintien" } }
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
