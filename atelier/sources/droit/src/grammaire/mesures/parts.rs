//! LES PARTS ET LES DUREES QU'UNE SEULE PHRASE FIXE.

use super::manieres::SI;
use super::loi::{LORSQUE, REMUNERATION};
use super::{notion, Fautes, Rapport, NIE};
use crate::grammaire::seuils::{Effet, TAXE_D_APPRENTISSAGE};
use crate::grammaire::{ColonneDeTaux, Lecteur, Lu, MotCalcule, Pour, Regle};
use crate::mots::TextesDesParts;
use crate::source::Fondement;
use socle::date::Jour;
use socle::echec::R;
use socle::grandeurs::{Heures, Taux};
use socle::valeur_de_texte::{Fois, FractionDeTexte};

mesures! {
    /// LES HEURES D'UN JOUR, quand aucun horaire n'est prouve.
    pub struct JourSansHoraire {
        pub heures: Heures,
    }
    /// LA PART DE L'EMPLOYEUR A LA COUVERTURE SANTE, au moins.
    pub struct PartDeLaSante {
        pub part: FractionDeTexte,
    }
    /// CE QUE L'EMPLOYEUR VERSE POUR LA PREVOYANCE D'UN CADRE, au moins, sur la tranche 1.
    pub struct PrevoyanceDesCadres {
        pub taux: Taux,
    }
    /// LA PART DU SALAIRE PERDU QUE LES CONGES SPECTACLES COMPTENT, pendant un arret non professionnel.
    pub struct SalairePerduAuxConges {
        pub part: Fois,
    }
    /// LE TAUX DE LA TAXE D'APPRENTISSAGE EN ALSACE-MOSELLE.
    pub struct ApprentissageEnAlsaceMoselle {
        pub taux: Taux,
    }
}

#[derive(Debug, Clone)]
pub struct Parts {
    pub jour_sans_horaire: JourSansHoraire,
    pub sante: PartDeLaSante,
    pub apprentissage_en_alsace_moselle: ApprentissageEnAlsaceMoselle,
    pub prevoyance_des_cadres: PrevoyanceDesCadres,
    pub salaire_perdu: SalairePerduAuxConges,
}

impl Lecteur<'_> {
    pub(super) fn parts(&self, t: &TextesDesParts, formules: &mut Vec<String>) -> R<Parts> {
        let n = notion;
        let mut f = Fautes::default();
        let jour = [n("heure"), Lu::Regle(Regle::ParJour), Lu::Regle(Regle::Sauf), SI, n("pouvoir"), n("prouve"), n("horaire"), n("different")];
        let sante = [n("garanties"), n("collectif"), n("adhesion"), Lu::Regle(Regle::Effet(Effet::Obligatoire)), n("remboursement"), n("frais"), n("maladie"), n("maternite"), n("accident")];
        let alsace = [n("departement"), n("alsace_moselle"), Lu::Regle(Regle::QuelQueSoit), n("lieu"), n("siege_social")];
        let jour_sans_horaire = f.note(self.selon(&t.jour_sans_horaire, &jour, formules, |x| Ok(JourSansHoraire { heures: x.posee(Rapport::Vaut)?, source: t.jour_sans_horaire.clone() })));
        let sante = f.note(self.selon(&t.sante, &sante, formules, |x| Ok(PartDeLaSante { part: x.posee(Rapport::AuMoins)?, source: t.sante.clone() })));
        let sans_solde = f.note(self.facon(&t.sans_solde_en_alsace_moselle, &[Lu::Calcule(MotCalcule::Cotisation(TAXE_D_APPRENTISSAGE)), NIE, n("departement")], formules));
        let apprentissage_en_alsace_moselle = f.note(self.selon(&t.apprentissage_en_alsace_moselle, &alsace, formules, |x| x.posee(Rapport::Vaut)));
        let cadres = [Lu::Regle(Regle::CelleCi), NIE, LORSQUE, n("garanties"), n("deces"), Lu::Pour(Pour::Cadre), Lu::Regle(Regle::Colonne(ColonneDeTaux::Prevoyance)), n("obligation"), Lu::Calcule(MotCalcule::Tranche1), REMUNERATION, n("avantage"), n("affecte"), n("priorite")];
        let prevoyance_des_cadres = f.note(self.selon(&t.prevoyance_des_cadres, &cadres, formules, |x| {
            let _jour_de_l_accord: Jour = x.posee(Rapport::Vaut)?;
            Ok(PrevoyanceDesCadres { taux: x.posee(Rapport::Vaut)?, source: t.prevoyance_des_cadres.clone() })
        }));
        let perdu = [Lu::Regle(Regle::Effet(Effet::Assujetti)), n("arret_de_travail"), Lu::Regle(Regle::Divise), n("contrat_de_travail"), n("mois"), REMUNERATION];
        let salaire_perdu = f.note(self.selon(&t.salaire_perdu, &perdu, formules, |x| Ok(SalairePerduAuxConges { part: x.posee(Rapport::Vaut)?, source: t.salaire_perdu.clone() })));
        f.sinon((|| Some(Parts { jour_sans_horaire: jour_sans_horaire?, sante: sante?, apprentissage_en_alsace_moselle: ApprentissageEnAlsaceMoselle { taux: apprentissage_en_alsace_moselle?, source: Fondement::reunis(vec![&t.apprentissage_en_alsace_moselle, &sans_solde?.source])? }, prevoyance_des_cadres: prevoyance_des_cadres?, salaire_perdu: salaire_perdu? }))())
    }
}
