//! LES FACONS DE FAIRE QUE LES TEXTES DISENT : comment se compte un mois coupe, une heure en plus, un conge qui finit.

use super::loi::{LORSQUE, REMUNERATION};
use super::operations::*;
use super::{notion, Rapport, NIE, ValeurDatee};
use crate::grammaire::arrondis::MotDesArrondis;
use crate::grammaire::frais::MotDesFrais;
use crate::grammaire::seuils::{Effet, MotDesSeuils};
use crate::grammaire::taxe_sur_les_salaires::MotDeLaTaxe;
use crate::grammaire::{ColonneDeTaux, Lecteur, Lu, MotDeLaPaie, Pour, Regle};
use crate::mots::TextesDesManieres;
use crate::source::Fondement;
use socle::arrondi::Unite;
use socle::date::{DelaiEnJoursOuvrables, Duree, EnJours};
use socle::echec::R;
use socle::grandeurs::{Cachets, Heures, HeuresSupplementaires, JoursOuvrables, NonNul, Taux};
use socle::valeur_de_texte::{Borne, CompteDe, Fois};

/// UNE PHRASE SANS NOMBRE, lue entiere.
#[derive(Debug, Clone)]
pub struct FaconDeFaire {
    pub source: Fondement,
}

mesures! {
    pub struct ArtisteALaSemaine {
        pub engagement: Borne<Duree<EnJours>>,
        pub semaine_courte: NonNul<Cachets>,
        pub semaine_longue: NonNul<Cachets>,
    }
    pub struct LigneDeConges {
        pub compte: CompteDe<JoursOuvrables>,
    }
    pub struct LigneDHeuresSupplementaires {
        pub compte: CompteDe<HeuresSupplementaires>,
    }
}

#[derive(Debug, Clone)]
pub struct Manieres {
    pub reduction_d_un_mois_coupe: Produit,
    pub heures_majorees: SurLesHeuresFaites,
    pub prix_d_une_heure: Rapportee,
    pub au_dela_du_dernier_palier: PourLesSuivantes,
    pub plafond_du_mois_d_un_intermittent: ValeurDatee<DansLaLimite>,
    pub deduction_de_la_prevoyance_reintegree: Comprise,
    pub majoration_de_la_prevoyance_reintegree: AssietteMajoree,
    pub conges_a_l_entier: AuSuperieur,
    pub commune_sans_taux: ParDeliberation,
    pub nationalite_d_un_territoire: AuPaysDeRattachement,
    pub lieu_d_un_permanent: LieuHabituel,
    pub fin_d_un_contrat_a_cheval: FinSignalee,
    pub historique_d_un_contrat: HistoriqueReconstitue,
    pub credit_d_un_organisme: NulSiNegatif,
    pub jours_de_conge: LigneDeConges,
    pub heures_supplementaires: LigneDHeuresSupplementaires,
    pub artiste_a_la_semaine_3097: ArtisteALaSemaine,
}

pub(super) const SI: Lu = Lu::Regle(Regle::Si);
const SAUF: Lu = Lu::Regle(Regle::Sauf);
const HEURE_SUPPLEMENTAIRE: Lu = Lu::DesSeuils(MotDesSeuils::HeureSupplementaire);
const PLAFOND: Lu = Lu::Mot(MotDeLaPaie::Plafond);
const CELLE_CI: Lu = Lu::Regle(Regle::CelleCi);

impl<'a> Lecteur<'a> {
    /// Ce que dit un texte date.
    fn de_sa_date<V>(&self, valeur: V, textes: &Fondement) -> R<ValeurDatee<V>> {
        let a_compter_du = textes.sources().iter().find_map(|s| s.date).map(|d| d.jour()).ok_or_else(|| socle::fichiers::absent("la date d'un texte"))?;
        Ok(ValeurDatee { a_compter_du, valeur, source: textes.clone() })
    }

    pub(super) fn facon(&self, textes: &Fondement, sujets: &[Lu], formules: &mut Vec<String>) -> R<FaconDeFaire> {
        self.selon(textes, sujets, formules, |_| Ok(())).map(|()| FaconDeFaire { source: textes.clone() })
    }

    /// Ce que la phrase affirme, ou qu'elle nie.
    pub(super) fn affirme(&self, textes: &Fondement, sujets: &[Lu], formules: &mut Vec<String>) -> R<bool> {
        self.selon(textes, sujets, formules, |x| Ok(!x.nie))
    }

    fn artiste_a_la_semaine(&self, textes: &Fondement, formules: &mut Vec<String>) -> R<ArtisteALaSemaine> {
        let n = notion;
        let sujets = [Lu::Cas(crate::grammaire::Cas::Artiste, true), n("engage"), n("producteur"), n("engagement"), REMUNERATION, n("hebdomadaire"), n("cachets_journaliers"), SI];
        self.selon(textes, &sujets, formules, |x| {
            let engagement = Borne::au_moins(x.posee(Rapport::AuMoins)?);
            let mut semaine = || -> R<NonNul<Cachets>> {
                let (cachets, jours): (Fois, Duree<EnJours>) = (x.posee(Rapport::Vaut)?, x.posee(Rapport::Vaut)?);
                cachets.cachets(jours).ok_or_else(|| x.faute("une semaine n'y a pas un cachet par jour"))
            };
            Ok(ArtisteALaSemaine { engagement, semaine_courte: semaine()?, semaine_longue: semaine()?, source: textes.clone() })
        })
    }

    pub(in crate::grammaire) fn manieres(&self, t: &TextesDesManieres, heures: Option<&super::HeuresEnPlusDeLaLoi>, formules: &mut Vec<String>) -> R<Manieres> {
        let n = notion;
        let (pouvoir, conge, continue_a_travailler, prime, frais) = (n("pouvoir"), n("conge"), n("continuer_a_travailler"), n("prime"), Lu::DesFrais(MotDesFrais::FraisProfessionnels));
        let (contrat, legale, equivalente, heure, defaut) = (n("contrat_de_travail"), n("duree_legale"), n("duree_equivalente"), n("heure"), n("defaut"));
        self.selon(&self.mots.majorations_a_deduire.source, &[n("amplitude"), n("heure"), Lu::Regle(Regle::Effectue), n("majore"), n("majorations"), n("deduction"), HEURE_SUPPLEMENTAIRE, n("hebdomadaire")], formules, |x| {
            let _bornes: [Heures; 2] = [x.posee(Rapport::AuDela)?, x.posee(Rapport::AuDela)?];
            let _majoration: Taux = x.posee(Rapport::Vaut)?;
            Ok(())
        })?;
        self.selon(&t.conge_d_un_mois_coupe, &[n("indemnite"), NIE, pouvoir.clone(), Lu::Regle(Regle::InferieurA), REMUNERATION, conge.clone(), SI, continue_a_travailler.clone()], formules, |_| Ok(()))?;
        self.selon(
            &t.indemnites_d_un_mois_coupe,
            &[n("deduction"), n("indemnite_complementaire"), n("allocation"), n("regimes_de_prevoyance"), Lu::Regle(Regle::Seulement), n("dans_ce_dernier_cas"), n("prestation")],
            formules,
            |_| Ok(()),
        )?;
        self.selon(
            &t.net_d_un_arret,
            &[CELLE_CI, n("apres"), n("carence"), n("continu"), n("arret_de_travail"), Lu::Regle(Regle::AHauteurDe), REMUNERATION, n("net"), SI, continue_a_travailler],
            formules,
            |x| {
                let _carence: Duree<EnJours> = x.posee(Rapport::Vaut)?;
                let _part: Taux = x.posee(Rapport::Vaut)?;
                x.posee::<Duree<EnJours>>(Rapport::Vaut).map(drop)
            },
        )?;
        Ok(Manieres {
            reduction_d_un_mois_coupe: self.operation(&t.reduction_d_un_mois_coupe, &[n("reduction"), n("annee_civile"), n("chaque_salarie"), n("chaque_contrat"), Lu::Regle(Regle::DesArrondis(MotDesArrondis::ProduitDe)), REMUNERATION, n("coefficient")], formules)?,
            heures_majorees: self.operation(&t.heures_majorees, &[REMUNERATION, heure.clone(), Lu::Regle(Regle::Effectue), Lu::Regle(Regle::AuDelaDe), legale.clone(), equivalente.clone(), contrat.clone()], formules)?,
            prix_d_une_heure: self.operation(
                &t.prix_d_une_heure,
                &[
                    REMUNERATION, n("horaire"), n("soumis_a_prelevements"), SAUF, prime.clone(), NIE, NIE, n("contrepartie"), n("temps_de_travail"), n("presence_effective"), n("anciennete"), n("assiduite"), n("exclu_du_calcul"),
                    Lu::Regle(Regle::RapporteA), heure, HEURE_SUPPLEMENTAIRE, Lu::Regle(Regle::Ni),
                ],
                formules,
            )?,
            au_dela_du_dernier_palier: {
                let (textes, sujets) = (&t.au_dela_du_dernier_palier, [pouvoir.clone(), Lu::Regle(Regle::DansLaLimiteDe), n("accord_collectif"), defaut.clone(), n("heures_complementaires"), n("duree_du_travail"), contrat.clone(), n("les_suivantes")]);
                self.selon(textes, &sujets, formules, |x| {
                    let (premiere, jusqu_a, au_dela) = (x.posee(Rapport::Vaut)?, x.posee(Rapport::AuPlus)?, x.posee(Rapport::Vaut)?);
                    let de_la_loi = heures.map(|h| (h.paliers_complementaires.premier(), h.paliers_complementaires.dernier()));
                    match de_la_loi.is_none_or(|(un, autre)| un.majoration == premiere && un.jusqu_au == jusqu_a && autre.majoration == au_dela) {
                        true => Ok(()),
                        false => Err(x.faute("elle ne dit pas les paliers de la loi")),
                    }
                })?;
                self.dite(textes, &sujets, textes.clone())?
            },
            plafond_du_mois_d_un_intermittent: self.de_sa_date(self.operation(
                &t.plafond_du_mois_d_un_intermittent,
                &[Lu::Regle(Regle::Colonne(ColonneDeTaux::Prevoyance)), Lu::Pour(Pour::Intermittent), Lu::Pour(Pour::Cadre), Lu::Regle(Regle::Non), PLAFOND, n("quotidienne"), Lu::Regle(Regle::DansLaLimiteDe), n("mensuel")],
                formules,
            )?, &t.plafond_du_mois_d_un_intermittent)?,
            deduction_de_la_prevoyance_reintegree: self.operation(
                &t.deduction_de_la_prevoyance_reintegree,
                &[
                    n("montant_global"), REMUNERATION, prime, n("gratification"), n("acquis"), Lu::Regle(Regle::YCompris), n("remboursement"), frais, SAUF, n("professions"), n("deduction_forfaitaire_specifique"), Lu::Regle(Regle::InferieurA), n("realite"), n("avantage"),
                    n("contrepartie"), n("contraintes_professionnelles"),
                ],
                formules,
            )?,
            majoration_de_la_prevoyance_reintegree: self.operation(&t.majoration_de_la_prevoyance_reintegree, &[n("declaration"), Lu::Regle(Regle::Effectue), n("majoration_de_l_assiette"), n("versement_transport"), n("fnal")], formules)?,
            conges_a_l_entier: {
                self.facon(
                    &t.conges_a_la_fin,
                    &[contrat.clone(), n("duree_determinee"), n("avoir_droit"), n("indemnite_compensatrice_de_conges"), n("travail_effectif"), Lu::Regle(Regle::QuelQueSoit), LORSQUE, conge.clone(), NIE, n("prendre_ses_conges")],
                    formules,
                )?;
                self.operation(&t.arrondi_des_conges, &[LORSQUE, n("jours_ouvrables"), NIE, Lu::Regle(Regle::DesArrondis(MotDesArrondis::A(Unite::Entier))), conge.clone(), n("immediatement_superieur")], formules)?
            },
            commune_sans_taux: self.operation(&t.commune_sans_taux, &[n("versement_mobilite"), n("deliberation"), n("conseil_municipal"), n("organe_competent"), n("etablissement_public"), n("un_des_services_de_mobilite")], formules)?,
            nationalite_d_un_territoire: self.operation(&t.nationalite_d_un_territoire, &[n("code_geographique"), n("pays_de_rattachement")], formules)?,
            lieu_d_un_permanent: self.operation(&t.lieu_d_un_permanent, &[n("lieu_habituel"), Lu::Regle(Regle::Effet(Effet::Assujetti)), contrat.clone(), defaut, n("siege_social")], formules)?,
            fin_d_un_contrat_a_cheval: self.operation(&t.fin_d_un_contrat_a_cheval, &[contrat, n("une_seule_dsn"), n("mensuel"), Lu::Regle(Regle::DansLesAutresCas), n("procedure_de_droit_commun"), n("signalement")], formules)?,
            historique_d_un_contrat: self.operation(
                &t.historique_d_un_contrat,
                &[n("reception"), n("dsn"), n("mensuel"), n("cddu_derogatoire"), n("cinema_spectacle"), n("organisme_de_l_assurance_chomage"), pouvoir.clone(), n("avant"), n("historique"), n("attestation_employeur")],
                formules,
            )?,
            credit_d_un_organisme: self.operation(&t.credit_d_un_organisme, &[Lu::Regle(Regle::DeLaTaxe(MotDeLaTaxe::CeMontant)), Lu::Regle(Regle::ColonneQuiNomme), n("correspondre"), Lu::Regle(Regle::Colonne(ColonneDeTaux::Total)), n("declaration"), n("bloc_de_la_dsn"), n("bloc_de_versement"), n("rattacher"), n("auquel_cas"), n("montant_nul"), n("renseignement"), SAUF, SI, n("negatif")], formules)?,
            jours_de_conge: {
                let _limite: DelaiEnJoursOuvrables = self.selon(&t.jours_de_conge, &[conge, n("exigible"), pouvoir], formules, |x| x.posee(Rapport::AuPlus))?;
                LigneDeConges { compte: CompteDe::dit(), source: t.jours_de_conge.clone() }
            },
            heures_supplementaires: LigneDHeuresSupplementaires {
                compte: CompteDe::dit(),
                source: self
                    .facon(&t.heures_supplementaires, &[n("heure"), Lu::Regle(Regle::AuDelaDe), legale, n("hebdomadaire"), equivalente, HEURE_SUPPLEMENTAIRE, Lu::Regle(Regle::Effet(Effet::OuvreDroit)), n("majoration_salariale"), n("repos_compensateur")], formules)?
                    .source,
            },
            artiste_a_la_semaine_3097: self.artiste_a_la_semaine(&t.artiste_a_la_semaine_3097, formules)?,
        })
    }
}
