//! LES DECISIONS DE L'EDITEUR, lues dans leurs phrases comme un texte de loi.

use super::loi::{LORSQUE, REMUNERATION};
use super::proratas::{AU_PRORATA, Proratisation};
use super::operations::*;
use super::{notion, Rapport, NIE, OUI_OU_NON};
use crate::grammaire::seuils::MotDesSeuils;
use crate::grammaire::{Cas, Lecteur, Lu, Regle};
use crate::mots::TextesDesDecisions;
use crate::source::Fondement;
use socle::date::{Duree, EnMois};
use socle::echec::R;
use socle::grandeurs::{Jours, Montant};
use socle::mois::MoisDeLAnnee;
use socle::valeur_de_texte::{Borne, JourDUneAnnee};

mesures! {
    pub struct DesMois {
        pub mois: Duree<EnMois>,
    }
    pub struct AbsenceDuLieu {
        pub absence: Borne<Duree<EnMois>>,
    }
    pub struct ArtisteEtTechnicien {
        pub se_regularise: bool,
    }
    pub struct AbsenceDansLAnciennete {
        pub compte: bool,
    }
    pub struct AnneeDesHeures {
        pub debut: MoisDeLAnnee,
    }
}

#[derive(Debug, Clone)]
pub struct Decisions {
    pub fiche_archivee: DesMois,
    pub absence_du_lieu: AbsenceDuLieu,
    pub chapitres_d_avance: DesMois,
    pub agenda: DesMois,
    pub article_abroge: DesMois,
    pub artiste_et_technicien: ArtisteEtTechnicien,
    pub annee_des_heures: AnneeDesHeures,
    pub indemnite_a_l_etranger: AuTauxDuJour,
    pub personnel_du_spectacle: DansLaListe,
    pub emplois_du_mois: UnSeul,
    pub taux_lu_dans_une_dsn: RecuAuPaiement,
    pub periode_finie: ContinueDeValoir,
    pub absence_dans_l_anciennete: AbsenceDansLAnciennete,
    pub mois_commence: Proratisation<Jours>,
    pub somme_partagee: Proratisation<Montant>,
}

impl Lecteur<'_> {
    fn des_mois(&self, textes: &Fondement, sujets: &[Lu], rapport: Rapport, formules: &mut Vec<String>) -> R<DesMois> {
        Ok(DesMois { mois: self.selon(textes, sujets, formules, |x| x.posee(rapport))?, source: textes.clone() })
    }

    pub(in crate::grammaire) fn decisions(&self, t: &TextesDesDecisions, formules: &mut Vec<String>) -> R<Decisions> {
        let n = notion;
        let (jour, dsn, paiement) = (n("jour"), n("dsn"), n("paiement"));
        self.facon(&self.mots.primes_hors_du_temps_de_travail.source, &[n("retirer"), n("prime"), NIE, paiement.clone(), n("temps_de_travail")], formules)?;
        Ok(Decisions {
            fiche_archivee: self.des_mois(&t.fiche_archivee, &[n("aucune_piece"), n("fiche"), n("archivage")], Rapport::Vaut, formules)?,
            absence_du_lieu: AbsenceDuLieu { absence: self.selon(&t.absence_du_lieu, &[NIE, n("retour_sur_un_lieu"), n("repart_a_zero")], formules, |x| x.borne())?, source: t.absence_du_lieu.clone() },
            chapitres_d_avance: self.des_mois(&t.chapitres_d_avance, &[n("ecrire"), n("avance")], Rapport::Vaut, formules)?,
            agenda: self.des_mois(&t.agenda, &[n("agenda")], Rapport::AuPlus, formules)?,
            article_abroge: self.des_mois(&t.article_abroge, &[n("montrer"), n("encore")], Rapport::Vaut, formules)?,
            artiste_et_technicien: ArtisteEtTechnicien {
                se_regularise: self.affirme(&t.artiste_et_technicien, &[Lu::DesSeuils(MotDesSeuils::Paie), Lu::Cas(Cas::Artiste, true), OUI_OU_NON, n("regularisation")], formules)?,
                source: t.artiste_et_technicien.clone(),
            },
            annee_des_heures: self.selon(&t.annee_des_heures, &[], formules, |x| {
                let (debut, fin): (JourDUneAnnee, JourDUneAnnee) = (x.posee(Rapport::Vaut)?, x.posee(Rapport::Vaut)?);
                let debut = debut.apres_la_fin(fin).ok_or_else(|| x.faute("ses deux jours ne font pas une année entière"))?;
                Ok(AnneeDesHeures { debut, source: t.annee_des_heures.clone() })
            })?,
            indemnite_a_l_etranger: self.operation(&t.indemnite_a_l_etranger, &[n("conversion"), n("taux_officiel"), jour.clone(), n("mission")], formules)?,
            personnel_du_spectacle: self.operation(&t.personnel_du_spectacle, &[n("liste_officielle"), n("emplois_du_spectacle"), n("codes"), dsn.clone()], formules)?,
            emplois_du_mois: self.operation(&t.emplois_du_mois, &[n("plusieurs_contrats"), n("meme_metier"), n("un_seul_emploi")], formules)?,
            taux_lu_dans_une_dsn: self.operation(&t.taux_lu_dans_une_dsn, &[n("impot"), n("lire"), n("dernier"), dsn, n("autre_logiciel"), n("reception"), jour.clone(), REMUNERATION, paiement.clone()], formules)?,
            periode_finie: self.operation(&t.periode_finie, &[n("absence"), n("nouvelle_valeur"), n("dernier"), n("connu"), n("continuer_de_valoir"), n("avertissement"), n("peremption")], formules)?,
            absence_dans_l_anciennete: AbsenceDansLAnciennete {
                compte: self.affirme(&t.absence_dans_l_anciennete, &[Lu::Regle(Regle::Sauf), LORSQUE, n("loi"), n("accord_collectif"), n("conge_sans_solde"), OUI_OU_NON, n("compter"), n("anciennete")], formules)?,
                source: t.absence_dans_l_anciennete.clone(),
            },
            somme_partagee: self.proratisation(&t.somme_partagee, &[n("couvrir"), n("plusieurs_absences"), n("mois"), n("plusieurs_morceaux"), n("absence"), n("se_partager"), AU_PRORATA, REMUNERATION, n("retirer")], formules)?,
            mois_commence: self.proratisation(&t.mois_commence, &[n("mois_commence"), n("conge"), AU_PRORATA, jour], formules)?,
        })
    }
}
