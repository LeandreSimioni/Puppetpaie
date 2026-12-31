//! LES FACONS DE FAIRE QUE LES TEXTES DISENT : comment se compte un mois coupe, une heure en plus, un conge qui finit.

use super::loi::{LORSQUE, REMUNERATION};
use super::{notion, Dite, Rapport, NIE};
use crate::grammaire::arrondis::MotDesArrondis;
use crate::grammaire::frais::MotDesFrais;
use crate::grammaire::seuils::{Effet, MotDesSeuils};
use crate::grammaire::{ColonneDeTaux, Lecteur, Lu, MotDeLaPaie, Pour, Regle};
use crate::mots::TextesDesManieres;
use crate::source::Fondement;
use socle::arrondi::Unite;
use socle::date::{DelaiEnJoursOuvrables, Duree, EnJours};
use socle::echec::R;
use socle::grandeurs::{Cachets, Heures, HeuresSupplementaires, JoursOuvrables, Montant, NonNul, Taux};
use socle::valeur_de_texte::{Borne, CompteDe, Fois, FractionDeTexte};

/// UNE FACON DE FAIRE QU'UNE PHRASE DIT, sans nombre : le calcul ne se fait qu'avec elle.
#[derive(Debug, Clone)]
pub struct FaconDeFaire {
    pub source: Fondement,
}

impl FaconDeFaire {
    /// Le calcul fait de cette facon.
    pub fn donne<T>(&self, calcul: T) -> T {
        calcul
    }
}

/// CE QUE CHAQUE PERIODE PORTE D'UNE SOMME, selon le salaire qui est le sien.
#[derive(Debug, Clone)]
pub struct SelonLeSalaire {
    pub source: Fondement,
}

impl SelonLeSalaire {
    pub fn part(&self, somme: Montant, en_tout: NonNul<Montant>, sien: Montant) -> Montant {
        somme.par(en_tout) * sien
    }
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
    pub conge_d_un_mois_coupe: SelonLeSalaire,
    pub indemnites_d_un_mois_coupe: SelonLeSalaire,
    pub net_d_un_arret: SelonLeSalaire,
    pub reduction_d_un_mois_coupe: FaconDeFaire,
    pub heures_majorees: FaconDeFaire,
    pub prix_d_une_heure: FaconDeFaire,
    pub longue_journee: FaconDeFaire,
    pub au_dela_du_dernier_palier: FaconDeFaire,
    pub plafond_du_mois_d_un_intermittent: FaconDeFaire,
    pub deduction_de_la_prevoyance_reintegree: FaconDeFaire,
    pub majoration_de_la_prevoyance_reintegree: FaconDeFaire,
    pub conges_a_la_fin: FaconDeFaire,
    pub commune_sans_taux: FaconDeFaire,
    pub nationalite_d_un_territoire: FaconDeFaire,
    pub lieu_d_un_permanent: FaconDeFaire,
    pub fin_d_un_contrat_a_cheval: FaconDeFaire,
    pub credit_d_un_organisme: FaconDeFaire,
    pub jours_de_conge: LigneDeConges,
    pub heures_supplementaires: LigneDHeuresSupplementaires,
    pub artiste_a_la_semaine_3097: ArtisteALaSemaine,
}

const SI: Lu = Lu::Regle(Regle::Si);
const SAUF: Lu = Lu::Regle(Regle::Sauf);
const HEURE_SUPPLEMENTAIRE: Lu = Lu::DesSeuils(MotDesSeuils::HeureSupplementaire);
const PLAFOND: Lu = Lu::Mot(MotDeLaPaie::Plafond);
const CELLE_CI: Lu = Lu::Regle(Regle::CelleCi);

impl<'a> Lecteur<'a> {
    pub(super) fn facon(&self, textes: &Fondement, sujets: &[Lu], formules: &mut Vec<String>) -> R<FaconDeFaire> {
        self.selon(textes, sujets, formules, |_| Ok(())).map(|()| FaconDeFaire { source: textes.clone() })
    }

    fn selon_le_salaire(&self, textes: &Fondement, sujets: &[Lu], formules: &mut Vec<String>, prendre: impl FnOnce(&mut Dite<'_, 'a>) -> R<()>) -> R<SelonLeSalaire> {
        self.selon(textes, sujets, formules, prendre).map(|()| SelonLeSalaire { source: textes.clone() })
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

    pub(in crate::grammaire) fn manieres(&self, t: &TextesDesManieres, formules: &mut Vec<String>) -> R<Manieres> {
        let n = notion;
        let (pouvoir, conge, continue_a_travailler, prime, frais) = (n("pouvoir"), n("conge"), n("continuer_a_travailler"), n("prime"), Lu::DesFrais(MotDesFrais::FraisProfessionnels));
        let (contrat, au_dela, equivalente, heure, defaut) = (n("contrat_de_travail"), n("au_dela_de_la_duree_legale"), n("duree_equivalente"), n("heure"), n("defaut"));
        Ok(Manieres {
            conge_d_un_mois_coupe: self.selon_le_salaire(&t.conge_d_un_mois_coupe, &[n("indemnite"), NIE, pouvoir.clone(), Lu::Regle(Regle::InferieurA), REMUNERATION, conge.clone(), SI, continue_a_travailler.clone()], formules, |_| Ok(()))?,
            indemnites_d_un_mois_coupe: self.selon_le_salaire(
                &t.indemnites_d_un_mois_coupe,
                &[n("deduction"), n("indemnite_complementaire"), n("allocation"), n("regimes_de_prevoyance"), Lu::Regle(Regle::Seulement), n("dans_ce_dernier_cas"), n("prestation")],
                formules,
                |_| Ok(()),
            )?,
            net_d_un_arret: self.selon_le_salaire(
                &t.net_d_un_arret,
                &[CELLE_CI, n("apres"), n("carence"), n("continu"), n("arret_de_travail"), Lu::Regle(Regle::AHauteurDe), REMUNERATION, n("net"), SI, continue_a_travailler],
                formules,
                |x| {
                    let _carence: Duree<EnJours> = x.posee(Rapport::Vaut)?;
                    let _part: Taux = x.posee(Rapport::Vaut)?;
                    x.posee::<Duree<EnJours>>(Rapport::Vaut).map(drop)
                },
            )?,
            reduction_d_un_mois_coupe: self.facon(&t.reduction_d_un_mois_coupe, &[n("reduction"), n("annee_civile"), n("chaque_salarie"), n("chaque_contrat"), Lu::Regle(Regle::DesArrondis(MotDesArrondis::ProduitDe)), REMUNERATION, n("coefficient")], formules)?,
            heures_majorees: self.facon(&t.heures_majorees, &[REMUNERATION, heure.clone(), Lu::Regle(Regle::Effectue), au_dela.clone(), equivalente.clone(), contrat.clone()], formules)?,
            prix_d_une_heure: self.facon(
                &t.prix_d_une_heure,
                &[
                    REMUNERATION, n("horaire"), n("soumis_a_prelevements"), SAUF, prime.clone(), NIE, n("contrepartie"), n("temps_de_travail"), n("presence_effective"), n("anciennete"), n("assiduite"), n("exclu_du_calcul"),
                    Lu::Regle(Regle::RapporteA), heure, HEURE_SUPPLEMENTAIRE, Lu::Regle(Regle::Ni),
                ],
                formules,
            )?,
            longue_journee: self.selon(&t.longue_journee, &[n("amplitude"), n("heure"), Lu::Regle(Regle::Effectue), n("majore"), n("majorations"), n("deduction"), HEURE_SUPPLEMENTAIRE, n("hebdomadaire")], formules, |x| {
                let _bornes: [Heures; 2] = [x.posee(Rapport::AuDela)?, x.posee(Rapport::AuDela)?];
                let _majoration: Taux = x.posee(Rapport::Vaut)?;
                Ok(FaconDeFaire { source: t.longue_journee.clone() })
            })?,
            au_dela_du_dernier_palier: self.selon(&t.au_dela_du_dernier_palier, &[pouvoir.clone(), n("accord_collectif"), defaut.clone(), n("heures_complementaires"), n("duree_du_travail"), contrat.clone(), n("les_suivantes")], formules, |x| {
                let (_premiere, _jusqu_a, _au_dela): (Taux, FractionDeTexte, Taux) = (x.posee(Rapport::Vaut)?, x.posee(Rapport::AuPlus)?, x.posee(Rapport::Vaut)?);
                Ok(FaconDeFaire { source: t.au_dela_du_dernier_palier.clone() })
            })?,
            plafond_du_mois_d_un_intermittent: self.facon(
                &t.plafond_du_mois_d_un_intermittent,
                &[Lu::Regle(Regle::Colonne(ColonneDeTaux::Prevoyance)), Lu::Pour(Pour::Intermittent), Lu::Pour(Pour::Cadre), Lu::Regle(Regle::Non), PLAFOND, n("quotidienne"), n("dans_la_limite_du_plafond_mensuel")],
                formules,
            )?,
            deduction_de_la_prevoyance_reintegree: self.facon(
                &t.deduction_de_la_prevoyance_reintegree,
                &[
                    n("montant_global"), REMUNERATION, prime, n("gratification"), n("acquis"), Lu::Regle(Regle::YCompris), n("remboursement"), frais, SAUF, n("professions"), n("deduction_forfaitaire_specifique"), n("en_dessous_de_la_realite"), n("avantage"),
                    n("contrepartie"), n("contraintes_professionnelles"),
                ],
                formules,
            )?,
            majoration_de_la_prevoyance_reintegree: self.facon(&t.majoration_de_la_prevoyance_reintegree, &[n("declaration"), Lu::Regle(Regle::Effectue), n("majoration_de_l_assiette"), n("versement_transport"), n("fnal")], formules)?,
            conges_a_la_fin: {
                self.facon(&t.arrondi_des_conges, &[LORSQUE, n("jours_ouvrables"), NIE, Lu::Regle(Regle::DesArrondis(MotDesArrondis::A(Unite::Entier))), conge.clone(), n("immediatement_superieur")], formules)?;
                self.facon(
                    &t.conges_a_la_fin,
                    &[contrat.clone(), n("duree_determinee"), n("avoir_droit"), n("indemnite_compensatrice_de_conges"), n("travail_effectif"), Lu::Regle(Regle::QuelQueSoit), LORSQUE, conge.clone(), NIE, n("prendre_ses_conges")],
                    formules,
                )?
            },
            commune_sans_taux: self.facon(&t.commune_sans_taux, &[n("versement_mobilite"), n("deliberation"), n("conseil_municipal"), n("organe_competent"), n("etablissement_public"), n("un_des_services_de_mobilite")], formules)?,
            nationalite_d_un_territoire: self.facon(&t.nationalite_d_un_territoire, &[n("code_geographique"), n("pays_de_rattachement")], formules)?,
            lieu_d_un_permanent: self.facon(&t.lieu_d_un_permanent, &[n("lieu_habituel"), Lu::Regle(Regle::Effet(Effet::Assujetti)), contrat.clone(), defaut, n("siege_social")], formules)?,
            fin_d_un_contrat_a_cheval: self.facon(&t.fin_d_un_contrat_a_cheval, &[contrat, n("une_seule_dsn"), n("mensuel"), Lu::Regle(Regle::DansLesAutresCas), n("procedure_de_droit_commun"), n("signalement")], formules)?,
            credit_d_un_organisme: self.facon(&t.credit_d_un_organisme, &[n("avec_decimale"), n("non_signe"), n("zero_autorise"), n("zeros_toleres")], formules)?,
            jours_de_conge: {
                let _limite: DelaiEnJoursOuvrables = self.selon(&t.jours_de_conge, &[conge, n("exigible"), pouvoir], formules, |x| x.posee(Rapport::AuPlus))?;
                LigneDeConges { compte: CompteDe::dit(), source: t.jours_de_conge.clone() }
            },
            heures_supplementaires: LigneDHeuresSupplementaires {
                compte: CompteDe::dit(),
                source: self
                    .facon(&t.heures_supplementaires, &[n("heure"), au_dela, n("hebdomadaire"), equivalente, HEURE_SUPPLEMENTAIRE, Lu::Regle(Regle::Effet(Effet::OuvreDroit)), n("majoration_salariale"), n("repos_compensateur")], formules)?
                    .source,
            },
            artiste_a_la_semaine_3097: self.artiste_a_la_semaine(&t.artiste_a_la_semaine_3097, formules)?,
        })
    }
}
