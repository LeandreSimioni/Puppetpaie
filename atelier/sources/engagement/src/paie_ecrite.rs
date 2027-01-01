//! LA PAIE ECRITE : ce que la validation d'un engagement ecrit de sa paie d'un mois (`etats::calculer_les_rangs`), dans le
//! fichier de ce mois (`paies`), et ce que ses envois y posent ensuite (le numero du bulletin, le premier N CE, le
//! bulletin qu'elle rectifie). Une seule forme, lue avec le fichier des paies (`paies`) et ecrite
//! par serde ; une cle inconnue refuse en se nommant.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use socle::date::Jour;
use socle::echec::R;
use socle::mois::Mois;
use socle::grandeurs::{AssietteDeLaCsg, AssietteDuChomage, Brut, Cachets, CotisationsDeLEmployeur, CotisationsDuSalarie, CoutEmployeur, Heures, HeuresDAbsence, HeuresRemunerees, HeuresTravaillees, Montant, NetAvantImpot, NetImposable, NetSocial, NombreDeMois, Par, PlafondDeLaSecuriteSociale, SalaireDeBase, SalaireRetabli, Smic};

use crate::calcul::{BaseDeCotisation, LigneBrut, LigneCotisation};
use crate::{Avis, ContratEcrit, LignePaie};

/// UNE PAIE ECRITE.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PaieEcrite {
    /// La paie, sous sa forme ecrite (`relire::ecrire`).
    pub paie: FormeDePaie<Avis>,
    /// Les fiches du salarie telles que le calcul les a lues.
    pub fiches: crate::relire::FichesDuCalcul,
    /// Ce que la saisie du mois posait pour tous ses engagements.
    pub saisie_du_mois: crate::saisie::CeQueLeMoisDit,
    /// Ce dont le calcul dependait : rien ne se recalcule de soi-meme, la cle se lit dans les paies deja ecrites et ne
    /// dit rien ; elle ne se reecrit pas.
    #[serde(default, skip_serializing, deserialize_with = "socle::forme::non_lue")]
    pub empreinte: socle::forme::NonLue,
    /// Le prelevement a la source (`etats::prelevement`).
    pub pas: Option<droit::pas::Versement>,
    /// Le compteur de conges d'un permanent a la fin du mois, et ce qu'il tient pour le mois suivant.
    pub conges: Option<crate::conges::CompteurConges>,
    pub conges_avant: Option<crate::conges::Avant>,
    /// Ce qu'elle apporte a l'annee civile de son salarie (`annee::ApportALAnnee`), compte quand elle s'est calculee.
    /// Absent : une page ecrite avant qu'il s'ecrive, que la marche d'apres la mise a jour complete
    /// (`etats::apres_une_mise_a_jour`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub annee: Option<crate::annee::ApportALAnnee>,
    /// Le numero du bulletin et le premier N CE, ecrits quand ses documents sont partis (`etats::poser_numeros_des_documents`).
    pub bulletin: Option<crate::numeros::NumeroDeBulletin>,
    pub ce: Option<crate::numeros::NumeroDeCertificat>,
    /// Le numero du bulletin d'une paie partie que celle-ci rectifie.
    pub rectifie: Option<crate::numeros::NumeroDeBulletin>,
    /// Pourquoi la paie s'etait recalculee d'elle-meme, et quand : une paie validee ne se recalcule plus a sa lecture,
    /// la cle se lit dans les paies deja ecrites et ne dit rien ; elle ne se reecrit pas.
    #[serde(default, skip_serializing, deserialize_with = "socle::forme::non_lue")]
    pub recalcul: socle::forme::NonLue,
}

impl PaieEcrite {
    /// SANS PAIE, comme `calcul::Paie::sans_paie` : un engagement sans ligne, qui ne verse aucun rappel. Elle n'a pas de
    /// bulletin.
    pub fn sans_paie(&self) -> bool {
        self.paie.engagement.lignes.is_empty() && self.paie.rappels.is_empty()
    }

    /// LE DERNIER JOUR DU TRAVAIL QUE CETTE PAIE PAIE DANS SON MOIS, lu sur ce que sa validation a ecrit, le meme pour
    /// toute nature : d'un contrat d'usage ou a la tache, le dernier jour joue ou travaille du mois qu'elle dit
    /// (`FormeDEngagement::dates_travail`) ; d'un salarie au mois, le dernier jour de sa periode payee que son horaire
    /// programme, l'horaire etant celui de la fiche que son calcul a lue (`FichesDuCalcul`, celle de chaque periode d'un
    /// mois decoupe), et non celui de la fiche d'aujourd'hui. Un CDDU joue le 01 et le 02/01, avec des repetitions en
    /// mars, a fini son travail de janvier le 02/01. Les documents de paie partent a partir de ce jour : le bulletin se
    /// remet « lors du paiement du salaire » (C. trav., L. 3243-2,
    /// `atelier/reference/sources/code-du-travail/articles-20261202.md`), et le salaire paie un travail fait.
    ///
    /// Un salarie au mois dont l'horaire ne programme aucun jour de sa periode payee : son salaire mensuel est
    /// « indépendant […] du nombre de jours travaillés dans le mois » (L. 3242-1, meme fichier) et se rapporte a sa
    /// periode (le bulletin dit « la période […] auxquels se rapporte le salaire », R. 3243-1, 5°) : le travail qu'il
    /// paie finit avec elle, a son dernier jour. Ce fait ne vaut que pour la mensualisation, dont L. 3242-1 exclut
    /// lui-meme les intermittents et les travailleurs temporaires : la paie d'un contrat d'usage ou a la tache qui ne
    /// date aucun jour du mois ne dit pas quand son travail a fini, et rien ne se devine.
    ///
    /// `None` : elle ne date aucun travail du mois, et ne fait rien attendre, comme une paie de rappels : une paie sans
    /// ligne (un mois du contrat sans paie, ou les seuls rappels d'un mois deja paye, qui paient un travail fait), une
    /// paie d'un contrat fini avant son mois, la paie d'un contrat d'usage ou a la tache qui ne date aucun jour du mois.
    /// Refus : l'horaire que son calcul a lu ne se lit pas, ou ses periodes et leurs fiches ne vont pas ensemble (une
    /// paie illisible) ; sa phrase, que le salarie seul porte.
    pub fn dernier_jour_travaille(&self) -> R<Option<Jour>> {
        let e = &self.paie.engagement;
        if e.sans_paie || crate::contrat_fini_avant(&e.contrat, e.mois) {
            return Ok(None);
        }
        Ok(match e.nature.proprietes()?.au_mois() {
            None => e.dates_travail.iter().filter(|j| j.mois_civil() == e.mois).max().copied(),
            Some(au) => {
                // La periode et la fiche de chaque periode elementaire d'un mois decoupe, sinon celles de la paie : une
                // fiche par periode, sinon la paie ne se relit pas.
                let periodes: Vec<(socle::date::Periode, &droit::fiche::SalarieDuContrat)> = match self.paie.periodes.is_empty() {
                    true => vec![(e.periode, &self.fiches.paie)],
                    false if self.paie.periodes.len() != self.fiches.periodes.len() => {
                        return Err(socle::echec::paie_illisible("fiches"));
                    }
                    false => self.paie.periodes.iter().map(|p| p.engagement.periode).zip(&self.fiches.periodes).collect(),
                };
                let mut dernier = None;
                for (periode, sal) in periodes {
                    let horaire = droit::conges::JoursTravailles::de_la_fiche(&sal.fiche, &au)?;
                    dernier = dernier.max(periode.jours().filter(|j| horaire.travaille(j)).last());
                }
                // Aucun jour de l'horaire dans sa periode : le salaire mensuel se rapporte a sa periode (L. 3242-1 ;
                // R. 3243-1, 5°), et le travail qu'il paie finit avec elle.
                match dernier {
                    Some(jour) => Some(jour),
                    None => Some(e.periode.fin()),
                }
            }
        })
    }

    /// Le compteur de conges sans ses avertissements, pour comparer deux paies sur leurs chiffres.
    pub fn conges_sans_avis(&self) -> Option<crate::conges::CompteurConges> {
        self.conges.clone().map(|c| crate::conges::CompteurConges { avertissements: Vec::new(), ..c })
    }

    /// CE QUE LA DSN LIT DE CETTE PAIE : ses chiffres, et de son engagement ce que la DSN declare
    /// (`FormeDEngagement::ce_que_la_dsn_declare`). L'indemnite d'un conge pris est une ligne payee, qui se compare ; le
    /// compteur, lui, ne se declare pas.
    pub fn ce_que_la_dsn_lit(&self) -> PaieEcrite {
        PaieEcrite { paie: self.paie.ou_l_engagement_est(FormeDEngagement::ce_que_la_dsn_declare), conges: None, ..self.clone() }
    }

    /// CE QUE LE BULLETIN DIT DE CETTE PAIE : ses chiffres, et de son engagement ce que le bulletin imprime
    /// (`FormeDEngagement::ce_que_le_bulletin_imprime`), hors des remunerations de reference de son compteur de conges, que le
    /// bulletin n'imprime pas (`documents::bulletin` : la periode, les jours acquis, pris, reportes et le solde). Un mois
    /// corrige peut ne changer qu'elles dans un mois qui le suit : son bulletin reste juste.
    /// Ni du numero sous lequel la DGFiP a transmis le taux du prelevement (S21.G00.50.008), que seule la DSN porte.
    pub fn ce_que_le_bulletin_dit(&self) -> PaieEcrite {
        let conges = self.conges.clone().map(|c| crate::conges::CompteurConges { remuneration_periode: Montant::ZERO, remuneration_report: Montant::ZERO, ..c });
        let pas = self.pas.clone().map(|v| droit::pas::Versement { identifiant: None, ..v });
        PaieEcrite { paie: self.paie.ou_l_engagement_est(FormeDEngagement::ce_que_le_bulletin_imprime), conges, pas, ..self.clone() }
    }
}

impl<A: Clone> FormeDePaie<A> {
    /// Cette paie, son engagement et celui de chacune de ses periodes reduits a ce que `lu` en garde.
    pub(crate) fn ou_l_engagement_est(&self, lu: fn(&FormeDEngagement) -> FormeDEngagement) -> FormeDePaie<A> {
        FormeDePaie { engagement: lu(&self.engagement), periodes: self.periodes.iter().map(|p| p.ou_l_engagement_est(lu)).collect(), ..self.clone() }
    }
}

/// CE QUE CHAQUE ENVOI LIT D'UN ENGAGEMENT, case par case : ce qui est parti n'est a refaire que si ce qu'il porte change.
/// Chaque case est nommee, sans `..` : une case neuve ne compile pas tant qu'on n'a pas dit qui la lit.
///
/// Des lignes de la carte, la DSN et le bulletin ne lisent que ce que le calcul en a tire, les montants
/// (`FormeDePaie::remuneration`), les heures, les cachets, les jours, qui se comparent ; le bulletin imprime en plus le
/// libelle que la compagnie a saisi (`LignePaie::libelle_saisi`). Une facture que la compagnie garde, une case cochee, le
/// detail d'un jour ne refont rien tant qu'aucun de ces chiffres ne change.
impl FormeDEngagement {
    /// CE QUE LA DSN DECLARE DE CET ENGAGEMENT (`declarations::dsn`) : le nombre de ses jours, pas ses dates.
    pub(crate) fn ce_que_la_dsn_declare(&self) -> FormeDEngagement {
        self.lu_par(true)
    }

    /// CE QUE LE BULLETIN IMPRIME DE CET ENGAGEMENT (`documents::bulletin`), et le certificat d'emploi qui part avec lui
    /// (`documents::conges_spectacles`).
    pub(crate) fn ce_que_le_bulletin_imprime(&self) -> FormeDEngagement {
        self.lu_par(false)
    }

    /// `dsn` : la DSN ; sinon le bulletin et son certificat. Une case que l'envoi ne lit pas y est vide.
    fn lu_par(&self, dsn: bool) -> FormeDEngagement {
        let e = self.clone();
        let bulletin = !dsn;
        FormeDEngagement {
            // Ni l'un ni l'autre : le contrat ecrit les lit, ou le calcul.
            planning: Vec::new(),
            planning_lieux: BTreeMap::new(),
            lieu: String::new(),
            lieux: BTreeMap::new(),
            contrat_ecrit: None,
            // Le bulletin et son certificat seuls.
            lignes: if bulletin { e.lignes.into_iter().filter(|l| l.libelle_saisi().is_some()).collect() } else { Vec::new() },
            dates_travail: if bulletin { e.dates_travail } else { Vec::new() },
            mentions: if bulletin { e.mentions } else { Vec::new() },
            taux_cachet: e.taux_cachet.filter(|_| bulletin),
            // La DSN seule.
            jours_contrat: if dsn { e.jours_contrat } else { socle::grandeurs::Jours::ZERO },
            modalite_temps_travail_saisie: e.modalite_temps_travail_saisie.filter(|_| dsn),
            motif_recours: e.motif_recours.filter(|_| dsn),
            alternance: e.alternance.filter(|_| dsn).map(droit::alternance::Alternance::sans_son_diplome),
            motif_rupture: e.motif_rupture.filter(|_| dsn),
            notification_rupture: e.notification_rupture.filter(|_| dsn),
            preavis: e.preavis.filter(|_| dsn),
            transaction: e.transaction.filter(|_| dsn),
            suspensions: if dsn { e.suspensions } else { Vec::new() },
            mois_du_contrat: if dsn { e.mois_du_contrat } else { Vec::new() },
            // Une quotite en jours est celle du contrat, que la DSN declare ; le bulletin d'un permanent imprime la sienne, en heures.
            quotite: match e.quotite {
                droit::natures::QuotiteDuContrat::Jours(_) if bulletin => droit::natures::QuotiteDuContrat::Jours(socle::grandeurs::Jours::ZERO),
                q => q,
            },
            // Les deux.
            salarie: e.salarie,
            spectacle: e.spectacle,
            contrat: e.contrat,
            numero: e.numero,
            mois: e.mois,
            jours: e.jours,
            date_paiement: e.date_paiement,
            cachets: e.cachets,
            heures: e.heures,
            emploi: e.emploi,
            etablissement: e.etablissement,
            nature: e.nature,
            quotite_contrat: e.quotite_contrat,
            quotite_reference_saisie: e.quotite_reference_saisie,
            periode: e.periode,
            sans_paie: e.sans_paie,
            place: e.place,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(bound(deserialize = "A: Deserialize<'de>"))]
#[serde(deny_unknown_fields)]
pub struct FormeDePaie<A> {
    #[serde(with = "nombre")]
    pub assiette_chomage: AssietteDuChomage,
    pub avertissements: Vec<A>,
    #[serde(with = "nombre")]
    pub base_csg: AssietteDeLaCsg,
    #[serde(with = "bases")]
    pub bases: BTreeMap<droit::assiette::Assiette, BaseDeCotisation>,
    #[serde(with = "nombre")]
    pub brut: Brut,
    #[serde(with = "nombre")]
    pub cout_employeur: CoutEmployeur,
    pub deduction_forfaitaire: Option<crate::calcul::DeductionForfaitaire>,
    pub engagement: FormeDEngagement,
    #[serde(with = "nombre")]
    pub heures: HeuresRemunerees,
    #[serde(with = "nombre")]
    pub heures_absence: HeuresDAbsence,
    #[serde(with = "nombre")]
    pub heures_travaillees: HeuresTravaillees,
    #[serde(deserialize_with = "lignes_relues")]
    pub lignes: Vec<LigneCotisation>,
    #[serde(with = "nombre")]
    pub net_a_payer: NetAvantImpot,
    #[serde(with = "nombre")]
    pub net_imposable: NetImposable,
    #[serde(with = "nombre")]
    pub net_social: NetSocial,
    pub numero_bulletin: Option<crate::numeros::NumeroDeBulletin>,
    pub reduction_generale: Option<droit::reduction::ReductionGenerale>,
    pub remuneration: Vec<LigneBrut>,
    #[serde(with = "nombre")]
    pub salaire_de_base: SalaireDeBase,
    #[serde(with = "nombre")]
    pub salaire_retabli: SalaireRetabli,
    pub salarie: Cle<droit::contexte::IdSalarie>,
    /// Le SMIC horaire de la periode.
    #[serde(with = "nombre")]
    pub smic: Par<Smic, Heures>,
    pub spectacle: Option<Cle<droit::contexte::IdSpectacle>>,
    #[serde(with = "nombre")]
    pub total_pat: CotisationsDeLEmployeur,
    #[serde(with = "nombre")]
    pub total_sal: CotisationsDuSalarie,
    /// Le SMIC de ses heures.
    #[serde(rename = "plafond", with = "nombre")]
    pub smic_des_heures: Smic,
    #[serde(with = "nombre")]
    pub plafond_urssaf: PlafondDeLaSecuriteSociale,
    /// La part du brut que l'abattement de la CSG a abattue (`calcul::Contenu::part_abattue_csg`), toujours ecrite par le
    /// calcul ; absente, la paie a abattu tout son brut soumis. Elle se lit par `part_abattue_csg()`, nulle part ailleurs.
    #[serde(default, with = "nombre::option")]
    pub part_abattue_csg: Option<Montant>,
    /// Ce que la paie a reintegre dans l'assiette des cotisations de ses contributions de l'employeur a la prevoyance et a
    /// la sante (`calcul::Contenu::prevoyance_reintegree`), ecrit seulement quand il n'est pas nul. Il se lit par
    /// `reintegree_ecrite`, nulle part ailleurs.
    #[serde(default, skip_serializing_if = "Option::is_none", with = "nombre::option")]
    pub prevoyance_reintegree: Option<Montant>,
    /// Un mois decoupe : ses periodes elementaires, chacune une paie. Vide pour un mois d'un seul tenant.
    pub periodes: Vec<FormeDePaie<A>>,
    /// Le plafond d'un salarie a temps partiel tel que le calcul l'a applique (`calcul::PlafondTempsPartiel`) : la forme
    /// ecrite seule le porte.
    pub plafond_temps_partiel: Option<crate::calcul::PlafondTempsPartiel>,
    /// Les rappels de salaire verses avec la paie (`calcul::Contenu::rappels`), ecrits seulement quand il y en a : une
    /// paie ecrite sans eux n'en versait pas.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rappels: Vec<crate::rappel::RappelCotise>,
}

impl<A> FormeDePaie<A> {
    /// LA PART DU BRUT QUE L'ABATTEMENT DE LA CSG A ABATTUE DANS CETTE PAIE, telle qu'elle l'ecrit. Une paie qui ne
    /// l'ecrit pas a abattu de 1,75 % chacune de ses rubriques soumises, sans limite : sa part abattue est son brut
    /// soumis (`brut`, la somme de ces rubriques). Ce qui le fonde est dans ses chiffres : sa base de CSG (`base_csg`)
    /// est ce brut abattu, plus la prevoyance patronale (CSS L. 136-1-1, `calcul`, 7.4). Ce n'est pas un repli : c'est
    /// le fait de cette paie, et le seul endroit ou il se dit.
    pub fn part_abattue_csg(&self) -> Montant {
        match self.part_abattue_csg {
            Some(m) => m,
            None => self.brut.montant(),
        }
    }
}

/// CE QU'UNE PAIE, OU UN RAPPEL DE SALAIRE, A REINTEGRE de ses contributions de l'employeur a la prevoyance, tel qu'il
/// l'ecrit (`FormeDePaie::prevoyance_reintegree`, `rappel::RappelCotise::prevoyance_reintegree`). Qui ne l'ecrit pas n'a
/// rien reintegre : le calcul l'ecrit des qu'il n'est pas nul, et une paie ecrite avant qu'il le compte (CSS D. 242-1,
/// `droit::plafond::prevoyance_a_reintegrer`) n'a rien reintegre non plus. Ce n'est pas un repli : c'est le fait de ce
/// qui est ecrit, et le seul endroit ou il se dit.
pub(crate) fn reintegree_ecrite(ecrite: Option<Montant>) -> Montant {
    match ecrite {
        Some(m) => m,
        None => Montant::ZERO,
    }
}

/// Une fiche nommee par sa cle (le salarie, le spectacle d'une paie).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cle<I> {
    pub cle: I,
}

/// Les lignes de cotisation d'une paie ecrite, lues sa base en nombre puis relues (`calcul::LigneCotisation::relue`).
pub(crate) fn lignes_relues<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<LigneCotisation>, D::Error> {
    <Vec<LigneCotisation<socle::forme::Nombre>> as Deserialize>::deserialize(d).map(|l| l.into_iter().map(LigneCotisation::relue).collect())
}

/// UN ENGAGEMENT SOUS SA FORME CANONIQUE (`Engagement::canon`) : ses champs dans l'ordre ou ils s'ecrivent, les nombres
/// en texte normalise, puis ce qui s'en deduit (sa periode, sa quotite, ses mois).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FormeDEngagement {
    pub salarie: droit::contexte::IdSalarie,
    pub spectacle: Option<droit::contexte::IdSpectacle>,
    pub dates_travail: Vec<Jour>,
    pub lignes: Vec<LignePaie>,
    /// Ses mentions (`Engagement::mentions`, ce que le bulletin dit en nombre), ecrites seulement quand il y en a :
    /// une paie ecrite sans elles n'en avait pas.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mentions: Vec<crate::ligne::Mention>,
    pub contrat: socle::date::PeriodeOuverte,
    pub numero: Option<crate::numeros::NumeroContrat>,
    pub mois: Mois,
    pub planning: Vec<Jour>,
    pub planning_lieux: BTreeMap<Jour, String>,
    #[serde(with = "nombre")]
    pub jours: socle::grandeurs::Jours,
    #[serde(with = "nombre")]
    pub jours_contrat: socle::grandeurs::Jours,
    pub date_paiement: Option<Jour>,
    #[serde(with = "nombre::option")]
    pub taux_cachet: Option<Par<Montant, Cachets>>,
    #[serde(with = "nombre")]
    pub cachets: socle::grandeurs::Cachets,
    #[serde(with = "nombre::option")]
    pub heures: Option<Heures>,
    pub lieu: String,
    pub lieux: BTreeMap<Jour, String>,
    pub emploi: droit::emplois::EmploiEngagement,
    pub etablissement: Option<droit::fiche::Nic>,
    pub nature: droit::natures::NatureDeContrat,
    #[serde(with = "nombre::option")]
    pub quotite_contrat: Option<Par<Heures, NombreDeMois>>,
    #[serde(with = "nombre::option")]
    pub quotite_reference_saisie: Option<Par<Heures, NombreDeMois>>,
    pub modalite_temps_travail_saisie: Option<droit::natures::ModaliteDuTempsDeTravail>,
    pub motif_recours: Option<droit::natures::MotifDeRecours>,
    /// L'apprentissage ou la professionnalisation que dit la carte ; ecrit pour lui seul.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alternance: Option<droit::alternance::Alternance>,
    pub motif_rupture: Option<droit::natures::MotifDeRupture>,
    pub notification_rupture: Option<Jour>,
    pub preavis: Option<crate::saisie::Preavis>,
    pub transaction: Option<droit::preavis::TransactionEnCours>,
    pub suspensions: Vec<crate::imprevus::Suspension>,
    pub contrat_ecrit: Option<ContratEcrit>,
    /// Sa periode de paie (`Engagement::periode_payee`).
    pub periode: socle::date::Periode,
    /// Sa quotite (`Engagement::quotite`), dans son unite.
    pub quotite: droit::natures::QuotiteDuContrat,
    pub sans_paie: bool,
    pub place: crate::PlaceDuMois,
    pub mois_du_contrat: Vec<Mois>,
}

/// Une grandeur en texte normalise (`socle::num::nombre`), relue d'un nombre ou d'un texte.
use socle::grandeurs::ecrit::nombre;

/// Les assiettes d'une paie, chacune en nombre (`socle::num::nombre`) ; relue, sa valeur est ce que l'assiette compte
/// (`BaseDeCotisation::de_l_assiette`).
pub(crate) mod bases {
    use crate::calcul::BaseDeCotisation;
    use droit::assiette::Assiette;
    use std::collections::BTreeMap;

    pub fn serialize<S: serde::Serializer>(t: &BTreeMap<Assiette, BaseDeCotisation>, s: S) -> Result<S::Ok, S::Error> {
        s.collect_map(t.iter().map(|(a, b)| (a, b.en_nombre())))
    }

    pub fn deserialize<'de, D: serde::Deserializer<'de>>(d: D) -> Result<BTreeMap<Assiette, BaseDeCotisation>, D::Error> {
        <BTreeMap<Assiette, socle::forme::Nombre> as serde::Deserialize>::deserialize(d).map(|t| t.into_iter().map(|(a, n)| (a, BaseDeCotisation::de_l_assiette(a, n))).collect())
    }
}

