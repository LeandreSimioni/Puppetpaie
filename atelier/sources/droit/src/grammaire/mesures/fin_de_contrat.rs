//! LES INDEMNITES D'UNE FIN DE CONTRAT : ce que la loi en doit, et ce qu'elles paient.

use super::{notion, Dite, LaPlusAvantageuse, ParFin, Rapport, ValeurLue, LORSQUE, NIE, REMUNERATION, SI};
use crate::avis::Selon;
use crate::grammaire::seuils::{Effet, MotDesSeuils};
use crate::grammaire::{Lecteur, Lu, MotDeLaPaie, Regle};
use crate::mois_de_salaire::{PartDUnMois, Palier, ParAnnee};
use crate::natures::MotifDeRupture;
use crate::permanents::{DepartALaRetraite, Licenciement, MiseALaRetraite, Regles, RuptureConventionnelle, TextesDUneLoi, TextesDuRegime, TextesDuRegimeAuPlafond};
use crate::source::{Fondement, Source};
use crate::type_de_prime::TypeDePrime;
use socle::anciennetes::Anciennetes;
use socle::date::{Anciennete, Duree, EnMois, Jour};
use socle::echec::R;
use socle::grandeurs::{Heures, MoisDeSalaire, Montant, PlafondDeLaSecuriteSociale, Taux};
use socle::valeur_de_texte::{Borne, Fois, FractionDeTexte};

mesures! {
    pub struct DroitALIndemnite {
        pub anciennete: Borne<Duree<EnMois>>,
    }
    /// LE SALAIRE DE REFERENCE : la moyenne des derniers mois, ou une part des plus proches.
    pub struct MoisDeReference {
        pub formule: LaPlusAvantageuse,
        pub derniers_mois: Duree<EnMois>,
        pub part: FractionDeTexte,
        pub mois_proches: Duree<EnMois>,
    }
    /// Un code du bloc 52, et les motifs de rupture qu'il admet.
    pub struct CodeDIndemnite {
        pub code: TypeDePrime,
        pub libelle: String,
        pub motifs: Vec<MotifDeRupture>,
    }
    /// CE QUE L'IMPOT EXONERE D'UNE INDEMNITE.
    pub struct LimitesDeLImpot {
        pub annees_de_brut: Fois,
        pub part_de_l_indemnite: Taux,
        pub plafonds: Fois,
    }
    pub struct LimiteEnPlafonds {
        pub plafonds: Fois,
    }
    pub struct SeuilEnPlafonds {
        pub plafonds: Borne<Fois>,
    }
    /// Des ce jour, compris.
    pub struct ACompterDu {
        pub jour: Jour,
    }
    /// CE QUE LA CSG LAISSE SANS L'ANCIENNETE ; `heures` : la limite d'un salarie paye a l'heure.
    pub struct PartQueLaCsgLaisse {
        pub part: FractionDeTexte,
        pub heures: Heures,
    }
    /// UNE INDEMNITE AU PRORATA, sous cette anciennete.
    pub struct PlancherAuProrata {
        pub sous: Borne<Duree<EnMois>>,
    }
}

/// Le texte de cette fin ne donne pas l'indemnite d'un licenciement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SansIndemnite;

#[derive(Debug, Clone)]
pub struct IndemniteDeLicenciement {
    pub droit: DroitALIndemnite,
    pub tranches: Vec<ParAnnee>,
    pub annee_incomplete: super::ParMoisComplets,
    pub salaire_de_reference: MoisDeReference,
    pub prime_annuelle: super::PrimeAuProrata,
    pub inaptitude_professionnelle: super::LeDouble,
    pub sans_indemnite: ParFin<SansIndemnite>,
}

/// CE QUE PAIE UNE INDEMNITE DE FIN DE CONTRAT.
#[derive(Debug, Clone)]
pub struct Regime {
    pub sans_csg: super::JusquAuDu,
    pub soumise: super::ImposeeCommeUnSalaire,
    pub en_droit_a_la_retraite: super::ExonereeDeCotisations,
    pub impot_du_licenciement: LimitesDeLImpot,
    pub impot_de_la_mise_a_la_retraite: LimitesDeLImpot,
    pub impot_de_la_rupture_conventionnelle: LimitesDeLImpot,
    pub csg_sans_l_anciennete: PartQueLaCsgLaisse,
    pub cotisations: LimiteEnPlafonds,
    pub cotisations_au_premier_euro: SeuilEnPlafonds,
    pub au_plafond: RegimeAuPlafond,
}

/// LE REGIME DES INDEMNITES EXONEREES JUSQU'AU PLAFOND : les cotisations et la CSG selon le jour de la rupture, l'impot selon celui du versement.
#[derive(Debug, Clone)]
pub struct RegimeAuPlafond {
    pub ruptures: ACompterDu,
    pub exoneration: super::JusquAuPlafond,
    pub au_premier_euro: SeuilEnPlafonds,
    pub cotisations: super::FaconDeFaire,
    pub versements: ACompterDu,
    pub impot: super::ImposeeAuDelaDuPlafond,
}

/// L'INDEMNITE D'UNE RUPTURE CONVENTIONNELLE.
#[derive(Debug, Clone)]
pub struct PlancherConventionnel {
    pub minimum: super::AuMoinsCelleDuLicenciement,
    pub avant_une_annee: PlancherAuProrata,
}

/// L'INDEMNITE D'UN DEPART A LA RETRAITE.
#[derive(Debug, Clone)]
pub struct IndemniteDeDepart {
    pub paliers: Vec<Palier>,
    pub salaire_de_reference: MoisDeReference,
}

#[derive(Debug, Clone)]
pub struct FinDeContrat {
    pub licenciement: IndemniteDeLicenciement,
    pub codes: Vec<CodeDIndemnite>,
    pub regime: Regime,
    pub rupture_conventionnelle: PlancherConventionnel,
    pub mise_a_la_retraite: super::AuMoinsCelleDuLicenciement,
    pub depart_a_la_retraite: IndemniteDeDepart,
}

impl DroitALIndemnite {
    pub fn ouvert(&self, anciennete: Anciennete) -> bool {
        self.anciennete.reportee(Anciennete::from).retient(anciennete)
    }
}

impl PlancherAuProrata {
    pub fn vaut(&self, anciennete: Anciennete) -> bool {
        self.sous.reportee(Anciennete::from).retient(anciennete)
    }
}

impl PartQueLaCsgLaisse {
    pub fn de(&self, mensuel: Montant) -> Montant {
        self.part.de(mensuel).au_centime()
    }
}

impl LimitesDeLImpot {
    /// Le plus haut des deux, dans la limite des plafonds.
    pub fn limite(&self, indemnite: Montant, brut_de_l_annee: Montant, plafond_annuel: PlafondDeLaSecuriteSociale) -> Montant {
        let la_plus_haute = indemnite.fois_taux(self.part_de_l_indemnite).au_centime().max(self.annees_de_brut.le_montant(brut_de_l_annee).au_centime());
        la_plus_haute.min(self.plafonds.le_montant(plafond_annuel.montant()))
    }
}

impl ValeurLue for PartDUnMois {
    fn de(lu: &Lu) -> Option<PartDUnMois> {
        if let Lu::PartDeMois(f) = lu { Some(PartDUnMois::Fraction(*f)) } else { None }
    }
}

impl ValeurLue for MoisDeSalaire {
    fn de(lu: &Lu) -> Option<MoisDeSalaire> {
        match lu {
            Lu::PartDeMois(f) => Some((*f).into()),
            _ => <Duree<EnMois> as ValeurLue>::de(lu).map(MoisDeSalaire::from),
        }
    }
}

pub(super) const PLAFOND: Lu = Lu::Mot(MotDeLaPaie::Plafond);
pub(super) const ANNUEL: Lu = Lu::Regle(Regle::Annuel);
pub(super) const VAUT: Lu = Lu::Regle(Regle::Vaut);
const SAUF: Lu = Lu::Regle(Regle::Sauf);
pub(super) const DANS_LA_LIMITE_DE: Lu = Lu::Regle(Regle::DansLaLimiteDe);
pub(super) const OUVRE_DROIT: Lu = Lu::Regle(Regle::Effet(Effet::OuvreDroit));

fn sans_l_indemnite_d_un_licenciement() -> Vec<(Vec<Lu>, SansIndemnite)> {
    let n = notion;
    [
        vec![n("licenciement"), n("avoir_droit"), SAUF, n("faute_grave"), n("indemnite")],
        vec![n("depart"), n("volontaire"), n("avoir_droit"), n("indemnite"), n("depart_a_la_retraite")],
        vec![LORSQUE, n("duree_indeterminee"), n("periode_d_apprentissage")],
        vec![NIE, Lu::Regle(Regle::Pendant), n("periode_d_essai")],
    ]
    .into_iter()
    .map(|mots| (mots, SansIndemnite))
    .collect()
}

/// Les phrases d'un paquet, lues l'une apres l'autre : leurs fautes se disent toutes ensemble.
#[derive(Default)]
pub(super) struct Fautes(Vec<String>);

impl Fautes {
    pub(super) fn note<T>(&mut self, lu: R<T>) -> Option<T> {
        lu.map_err(|e| self.0.push(e.phrase)).ok()
    }

    pub(super) fn sinon<T>(self, tout: Option<T>) -> R<T> {
        tout.filter(|_| self.0.is_empty()).ok_or_else(|| socle::refus!("{}", self.0.join("\n")))
    }
}

impl<'a> Lecteur<'a> {
    pub(super) fn fin_de_contrat(&self, r: &Regles, loi_de_finances: Option<&ACompterDu>, formules: &mut Vec<String>) -> R<FinDeContrat> {
        let mut f = Fautes::default();
        let licenciement = self.indemnite_de_licenciement(&r.indemnite_licenciement, formules);
        let licenciement = f.note(licenciement);
        let codes: Vec<_> = r.indemnites_de_rupture.codes.iter().map(|t| f.note(self.codes_d_indemnite(&t.source, formules))).collect();
        let regime = f.note(self.regime(&r.regime_des_indemnites_de_rupture, loi_de_finances, formules));
        let rupture = f.note(self.plancher_conventionnel(&r.rupture_conventionnelle, formules));
        let mise = f.note(self.plancher_de_la_mise(&r.mise_a_la_retraite, formules));
        let depart = f.note(self.indemnite_de_depart(&r.depart_a_la_retraite, formules));
        let codes: Option<Vec<_>> = codes.into_iter().collect();
        let tout = (|| {
            Some(FinDeContrat {
                licenciement: licenciement?,
                codes: codes?.into_iter().flatten().collect(),
                regime: regime?,
                rupture_conventionnelle: rupture?,
                mise_a_la_retraite: mise?,
                depart_a_la_retraite: depart?,
            })
        })();
        let fin = f.sinon(tout)?;
        let (de_la_loi, du_depart) = (&fin.licenciement.salaire_de_reference, &fin.depart_a_la_retraite.salaire_de_reference);
        if (de_la_loi.derniers_mois, de_la_loi.part, de_la_loi.mois_proches) != (du_depart.derniers_mois, du_depart.part, du_depart.mois_proches) {
            return Err(socle::refus!("Le salaire de référence d'un départ à la retraite n'est plus celui d'un licenciement : le calcul n'en connaît qu'un."));
        }
        Ok(fin)
    }

    fn indemnite_de_licenciement(&self, t: &Licenciement, formules: &mut Vec<String>) -> R<IndemniteDeLicenciement> {
        let n = notion;
        let mut f = Fautes::default();
        let sujets = [n("contrat_de_travail"), n("duree_indeterminee"), n("licenciement"), n("compter"), n("anciennete"), n("continu"), n("avoir_droit"), SAUF, n("faute_grave"), n("indemnite")];
        let droit = f.note(self.selon(&t.droit.source, &sujets, formules, |x| Ok(DroitALIndemnite { anciennete: Borne::au_moins(x.posee(Rapport::AuMoins)?), source: t.droit.source.clone() })));
        let sujets = [n("indemnite"), n("licenciement"), n("pouvoir"), REMUNERATION, n("par_annee_d_anciennete")];
        let tranches: Vec<_> = t
            .tranches
            .iter()
            .map(|t| {
                f.note(self.selon(&t.source, &sujets, formules, |x| {
                    let part_d_un_mois = x.posee(Rapport::AuMoins)?;
                    Ok(ParAnnee { annees: Some(Anciennetes::from(x.borne()?)), part_d_un_mois, plus: None, source: t.source.clone() })
                }))
            })
            .collect();
        let sujets = [LORSQUE, n("annee_incomplete"), n("indemnite"), Lu::Regle(Regle::AuProrata), n("mois_complets")];
        let annee_incomplete = f.note(self.operation(&t.annee_incomplete.source, &sujets, formules));
        let sujets = [REMUNERATION, n("indemnite"), n("licenciement"), n("plus_favorable"), VAUT, n("moyenne"), n("mensuel"), n("avant"), LORSQUE, n("anciennete"), n("mois")];
        let salaire_de_reference = f.note(self.selon(&t.salaire_de_reference.source, &sujets, formules, |x| {
            let derniers_mois: Duree<EnMois> = x.posee(Rapport::Vaut)?;
            if x.posee::<Duree<EnMois>>(Rapport::InferieurA)? != derniers_mois {
                return Err(x.faute("ses deux moyennes ne se suivent pas"));
            }
            self.mois_de_reference(x, &t.salaire_de_reference.source, &sujets, derniers_mois)
        }));
        let sujets = [Lu::Regle(Regle::DansCeCas), n("prime"), n("gratification"), ANNUEL, n("exceptionnel"), Lu::Regle(Regle::NEst), Lu::Regle(Regle::PrisEnCompte), DANS_LA_LIMITE_DE, Lu::Regle(Regle::AuProrata)];
        let prime_annuelle = f.note(self.operation(&t.prime_annuelle.source, &sujets, formules));
        let sujets = [n("rupture"), n("contrat_de_travail"), OUVRE_DROIT, n("indemnite_compensatrice"), VAUT, n("preavis"), n("indemnite_speciale_de_licenciement"), n("indemnite"), n("double"), SAUF, n("accord_collectif"), n("plus_favorable")];
        let inaptitude_professionnelle = f.note(self.operation(&t.inaptitude_professionnelle.source, &sujets, formules));
        let sans_indemnite = f.note(self.effets(&t.motifs_sans_indemnite, &sans_l_indemnite_d_un_licenciement(), formules));
        let tranches: Option<Vec<_>> = tranches.into_iter().collect();
        let tout = (|| Some(IndemniteDeLicenciement { droit: droit?, tranches: tranches?, annee_incomplete: annee_incomplete?, salaire_de_reference: salaire_de_reference?, prime_annuelle: prime_annuelle?, inaptitude_professionnelle: inaptitude_professionnelle?, sans_indemnite: sans_indemnite? }))();
        f.sinon(tout)
    }

    fn mois_de_reference(&self, x: &mut Dite<'_, 'a>, textes: &Fondement, sujets: &[Lu], derniers_mois: Duree<EnMois>) -> R<MoisDeReference> {
        Ok(MoisDeReference { formule: self.dite(textes, sujets, textes.clone())?, derniers_mois, part: x.posee(Rapport::Vaut)?, mois_proches: x.posee(Rapport::Vaut)?, source: textes.clone() })
    }

    /// LES CODES QU'UN CONTROLE DE LA NORME LIE A DES MOTIFS DE RUPTURE : les codes d'abord, les motifs ensuite.
    fn codes_d_indemnite(&self, textes: &Fondement, formules: &mut Vec<String>) -> R<Vec<CodeDIndemnite>> {
        let n = notion;
        let mut lus = Vec::new();
        for s in textes.sources() {
            let dits = self.lire(s)?;
            let est_un_code = |l: &&Lu| matches!(l, Lu::Code(..));
            let motif = dits.iter().position(|l| *l == n("motif_de_rupture")).ok_or_else(|| self.faute(s, "elle ne parle pas d'un motif de rupture"))?;
            let (avant, apres) = dits.split_at(motif);
            let dit = |mots: &[Lu]| mots.iter().all(|m| dits.contains(m));
            if !dit(&[n("interdit"), n("different")]) && !dit(&[Lu::Regle(Regle::NEst), n("autorise"), Lu::Regle(Regle::QueSi)]) {
                return Err(self.faute(s, "elle ne dit pas si le code va avec le motif"));
            }
            let connus = [n("interdit"), n("different"), n("autorise"), n("codes"), n("contrat_de_travail"), n("terme"), n("indemnite"), n("renseignement"), n("motif_de_rupture"), SI];
            let de_trop = |l: &&Lu| !est_un_code(l) && !connus.contains(l) && !matches!(l, Lu::Rubrique(_) | Lu::Regle(Regle::NEst | Regle::QueSi | Regle::Et | Regle::Ou | Regle::ColonneQuiNomme));
            if let Some(l) = dits.iter().find(de_trop) {
                return Err(self.faute(s, &format!("elle parle aussi de « {} »", self.nom_de(l))));
            }
            let inconnu = |s: &Source| self.faute(s, "elle nomme un code que le logiciel ne connaît pas");
            let motifs: Vec<MotifDeRupture> = apres.iter().filter_map(|l| if let Lu::Code(c, _) = l { Some(MotifDeRupture::du_code(c)) } else { None }).collect::<Option<_>>().ok_or_else(|| inconnu(s))?;
            let codes: Vec<(TypeDePrime, String)> = avant.iter().filter_map(|l| if let Lu::Code(c, dit) = l { Some(TypeDePrime::du_code(c).map(|c| (c, dit.clone()))) } else { None }).collect::<Option<_>>().ok_or_else(|| inconnu(s))?;
            if codes.is_empty() || motifs.is_empty() {
                return Err(self.faute(s, "elle ne nomme pas les codes et leurs motifs"));
            }
            for (code, libelle) in codes {
                formules.push(format!("indemnité {} ({}) : motifs {}", code.code(), libelle, motifs.iter().map(|m| m.code()).collect::<Vec<_>>().join(", ")));
                lus.push(CodeDIndemnite { code, libelle, motifs: motifs.clone(), source: Fondement::de(vec![s.clone()].into()) });
            }
        }
        Ok(lus)
    }

    fn limites_de_l_impot(&self, textes: &Fondement, de_l_indemnite: &[Lu], formules: &mut Vec<String>) -> R<LimitesDeLImpot> {
        let n = notion;
        let mut sujets = vec![NIE, REMUNERATION, n("imposable"), VAUT, ANNUEL, n("brut"), n("annee_civile"), n("avant"), n("rupture"), n("contrat_de_travail"), n("indemnite"), SI, Lu::DesSeuils(MotDesSeuils::Seuil), n("plus_eleve"), PLAFOND];
        sujets.extend_from_slice(de_l_indemnite);
        self.selon(textes, &sujets, formules, |x| Ok(LimitesDeLImpot { annees_de_brut: x.posee(Rapport::AuPlus)?, part_de_l_indemnite: x.posee(Rapport::Vaut)?, plafonds: x.posee(Rapport::AuPlus)?, source: textes.clone() }))
    }

    /// Le premier jour ou vaut cette loi, qui ne le dit pas.
    pub(super) fn entree_en_vigueur(&self, t: &TextesDUneLoi, formules: &mut Vec<String>) -> R<ACompterDu> {
        let n = notion;
        let regle = &t.entree_en_vigueur.source;
        let sujets = [n("loi"), LORSQUE, n("publication"), n("journal_officiel"), n("acte_administratif"), n("entree_en_vigueur"), n("defaut"), n("lendemain")];
        self.operation::<super::LendemainDeLaPublication>(regle, &sujets, formules)?;
        let publiee: Jour = self.selon(&t.publication.source, &[], formules, |x| x.posee(Rapport::Vaut))?;
        let source = Fondement::reunis(vec![regle, &t.publication.source]).ok_or_else(|| socle::fichiers::absent("le texte d'une mesure"))?;
        Ok(ACompterDu { jour: publiee.lendemain()?, source })
    }

    fn regime_au_plafond(&self, t: &TextesDuRegimeAuPlafond, loi_de_finances: Option<&ACompterDu>, formules: &mut Vec<String>) -> R<RegimeAuPlafond> {
        let n = notion;
        let mut f = Fautes::default();
        let (rupture, contrat) = (n("rupture"), n("contrat_de_travail"));
        let textes = &t.ruptures.source;
        let ruptures = f.note(self.selon(textes, &[rupture.clone()], formules, |x| Ok(ACompterDu { jour: x.posee(Rapport::Vaut)?, source: textes.clone() })));
        let du_mandat = [n("cessation_forcee"), n("fonctions"), n("mandataires_sociaux")];
        let sujets = [&du_mandat[..], &[DANS_LA_LIMITE_DE, ANNUEL, PLAFOND, Lu::Regle(Regle::YCompris), n("juge"), n("transaction"), n("reparation"), n("prejudice"), Lu::Regle(Regle::Non), n("perte"), REMUNERATION, rupture, contrat, n("cessation"), n("agents_publics")]].concat();
        let exoneration = f.note(self.operation(&t.exoneration.source, &sujets, formules));
        let textes = &t.au_premier_euro.source;
        let autres = Lu::Regle(Regle::DansLesAutresCas);
        let sujets = [&du_mandat[..], &[Lu::Regle(Regle::Effet(Effet::Assujetti)), ANNUEL, PLAFOND, autres.clone()]].concat();
        let au_premier_euro = f.note(self.selon(textes, &sujets, formules, |x| {
            // La limite d'un mandat d'abord, puis celle des autres.
            match x.valeurs.as_slice() {
                [(_, _, apres), _] if apres.contains(&autres) => x.borne::<Fois>()?,
                _ => return Err(x.faute("elle ne sépare plus la fin d'un mandat de la rupture d'un contrat")),
            };
            Ok(SeuilEnPlafonds { plafonds: x.borne()?, source: textes.clone() })
        }));
        let cotisations = f.note(self.facon(&t.cotisations.source, &[n("affiliation"), n("regime_general"), REMUNERATION], formules));
        let impot = f.note(self.operation(&t.impot.source, &[Lu::Regle(Regle::AuDelaDe), PLAFOND, REMUNERATION, n("imposable")], formules));
        let tout = (|| Some(RegimeAuPlafond { ruptures: ruptures?, exoneration: exoneration?, au_premier_euro: au_premier_euro?, cotisations: cotisations?, versements: loi_de_finances?.clone(), impot: impot? }))();
        f.sinon(tout)
    }

    fn regime(&self, t: &TextesDuRegime, loi_de_finances: Option<&ACompterDu>, formules: &mut Vec<String>) -> R<Regime> {
        let n = notion;
        let mut f = Fautes::default();
        let (rupture, contrat, imposable, exclu, convention, loi, defaut) = (n("rupture"), n("contrat_de_travail"), n("imposable"), n("exclu_du_calcul"), n("accord_collectif"), n("loi"), n("defaut"));
        let sujets = [exclu.clone(), Lu::Regle(Regle::QuelQueSoit), n("assujettissement"), n("impot_sur_le_revenu"), rupture.clone(), contrat.clone(), DANS_LA_LIMITE_DE, n("plus_petit_des_montants"), convention.clone(), loi.clone(), SI, n("plus_eleve"), n("absence"), n("motif_de_rupture"), n("indemnite"), n("licenciement")];
        let sans_csg = f.note(self.operation(&t.sans_csg.source, &sujets, formules));
        let soumise = f.note(self.operation(&t.soumise.source, &[n("indemnite"), rupture.clone(), contrat.clone(), REMUNERATION, imposable.clone(), Lu::Regle(Regle::SousReserveQue)], formules));
        let sujets = [n("pouvoir"), n("pension_de_retraite"), Lu::Regle(Regle::YCompris), LORSQUE, Lu::Regle(Regle::CelleCi), imposable.clone(), DANS_LA_LIMITE_DE, n("montants_prevus")];
        let en_droit_a_la_retraite = f.note(self.operation(&t.en_droit_a_la_retraite.source, &sujets, formules));
        let impot_du_licenciement = f.note(self.limites_de_l_impot(&t.impot_du_licenciement.source, &[n("licenciement"), SAUF, n("plan_de_sauvegarde_de_l_emploi")], formules));
        let impot_de_la_mise_a_la_retraite = f.note(self.limites_de_l_impot(&t.impot_de_la_mise_a_la_retraite.source, &[n("mise_a_la_retraite"), convention.clone(), defaut.clone(), loi.clone()], formules));
        let de_la_rupture = [n("statut_du_personnel"), n("chambres_de_commerce"), n("chambres_de_metiers"), n("cessation"), n("commun_accord"), n("rupture_conventionnelle"), LORSQUE, NIE, n("pouvoir"), n("pension_de_retraite"), n("licenciement"), convention, defaut, loi];
        let impot_de_la_rupture_conventionnelle = f.note(self.limites_de_l_impot(&t.impot_de_la_rupture_conventionnelle.source, &de_la_rupture, formules));
        let textes = &t.csg_sans_l_anciennete.source;
        let sujets = [Lu::Regle(Regle::CelleCi), NIE, n("anciennete"), n("duree_indeterminee"), rupture.clone(), n("initiative"), n("absence"), n("faute_grave"), Lu::Regle(Regle::Effet(Effet::Exonere)), n("csg"), n("crds"), REMUNERATION, n("mensuel"), n("remunere"), n("heure"), n("pouvoir"), DANS_LA_LIMITE_DE, n("indemnite"), exclu.clone()];
        let csg_sans_l_anciennete = f.note(self.selon(textes, &sujets, formules, |x| Ok(PartQueLaCsgLaisse { part: x.posee(Rapport::AuPlus)?, heures: x.posee(Rapport::Vaut)?, source: textes.clone() })));
        let textes = &t.cotisations.source;
        let du_mandat = [n("cessation_forcee"), n("fonctions"), n("mandataires_sociaux"), n("dirigeants")];
        let sujets = [&du_mandat[..], &[exclu, ANNUEL, PLAFOND, rupture.clone(), contrat.clone(), NIE, imposable]].concat();
        let cotisations = f.note(self.selon(textes, &sujets, formules, |x| Ok(LimiteEnPlafonds { plafonds: x.posee(Rapport::AuPlus)?, source: textes.clone() })));
        let textes = &t.cotisations_au_premier_euro.source;
        let sujets = [&du_mandat[..], &[Lu::Regle(Regle::Effet(Effet::Assujetti)), ANNUEL, rupture.clone(), contrat.clone(), PLAFOND]].concat();
        let cotisations_au_premier_euro = f.note(self.selon(textes, &sujets, formules, |x| {
            // La limite d'un mandat d'abord, puis celle d'un contrat de travail.
            match x.valeurs.as_slice() {
                [(_, _, apres), _] if apres.ends_with(&[rupture.clone(), contrat.clone()]) => x.borne::<Fois>()?,
                _ => return Err(x.faute("elle ne sépare plus la fin d'un mandat de la rupture d'un contrat")),
            };
            Ok(SeuilEnPlafonds { plafonds: x.borne()?, source: textes.clone() })
        }));
        let au_plafond = f.note(self.regime_au_plafond(&t.au_plafond, loi_de_finances, formules));
        let tout = (|| {
            Some(Regime {
                sans_csg: sans_csg?,
                soumise: soumise?,
                en_droit_a_la_retraite: en_droit_a_la_retraite?,
                impot_du_licenciement: impot_du_licenciement?,
                impot_de_la_mise_a_la_retraite: impot_de_la_mise_a_la_retraite?,
                impot_de_la_rupture_conventionnelle: impot_de_la_rupture_conventionnelle?,
                csg_sans_l_anciennete: csg_sans_l_anciennete?,
                cotisations: cotisations?,
                cotisations_au_premier_euro: cotisations_au_premier_euro?,
                au_plafond: au_plafond?,
            })
        })();
        f.sinon(tout)
    }

    fn plancher_conventionnel(&self, t: &RuptureConventionnelle, formules: &mut Vec<String>) -> R<PlancherConventionnel> {
        let n = notion;
        let mut f = Fautes::default();
        let minimum = f.note(self.operation(&t.indemnite.source, &[n("rupture_conventionnelle"), n("indemnite"), NIE, n("pouvoir"), Lu::Regle(Regle::InferieurA)], formules));
        let textes = &t.avant_une_annee.source;
        let sujets = [n("rupture_conventionnelle"), n("indemnite"), Lu::Regle(Regle::AuProrata), n("mois_de_presence")];
        let avant_une_annee = f.note(self.selon(textes, &sujets, formules, |x| Ok(PlancherAuProrata { sous: x.borne()?, source: textes.clone() })));
        f.sinon((|| Some(PlancherConventionnel { minimum: minimum?, avant_une_annee: avant_une_annee? }))())
    }

    fn plancher_de_la_mise(&self, t: &MiseALaRetraite, formules: &mut Vec<String>) -> R<super::AuMoinsCelleDuLicenciement> {
        let n = notion;
        let sujets = [n("mise_a_la_retraite"), OUVRE_DROIT, n("indemnite"), Lu::Regle(Regle::AuMoinsEgale), n("licenciement")];
        self.facon(&t.indemnite.source, &sujets, formules).map(|x| super::AuMoinsCelleDuLicenciement { source: x.source })
    }

    fn indemnite_de_depart(&self, t: &DepartALaRetraite, formules: &mut Vec<String>) -> R<IndemniteDeDepart> {
        let n = notion;
        let mut f = Fautes::default();
        let sujets = [n("indemnite"), n("depart_a_la_retraite"), REMUNERATION, n("anciennete")];
        let paliers: Vec<_> = t
            .paliers
            .iter()
            .map(|t| {
                f.note(self.selon(&t.source, &sujets, formules, |x| {
                    let mois_de_salaire = x.posee(Rapport::AuMoins)?;
                    Ok(Palier { depuis: Some(Anciennetes::from(x.borne()?)), mois_de_salaire, source: t.source.clone() })
                }))
            })
            .collect();
        let sujets = [REMUNERATION, n("indemnite"), n("depart_a_la_retraite"), n("plus_favorable"), VAUT, n("avant")];
        let salaire_de_reference = f.note(self.selon(&t.salaire_de_reference.source, &sujets, formules, |x| {
            let part: FractionDeTexte = x.posee(Rapport::Vaut)?;
            let derniers_mois: Duree<EnMois> = x.posee(Rapport::Vaut)?;
            if derniers_mois.part_par_mois() != Some(part) {
                return Err(x.faute("sa première part n'est pas la moyenne de ses mois"));
            }
            self.mois_de_reference(x, &t.salaire_de_reference.source, &sujets, derniers_mois)
        }));
        let paliers: Option<Vec<_>> = paliers.into_iter().collect();
        f.sinon((|| Some(IndemniteDeDepart { paliers: paliers?, salaire_de_reference: salaire_de_reference? }))())
    }
}

impl IndemniteDeLicenciement {
    /// Les textes de son montant.
    pub fn selon(&self) -> Selon {
        self.tranches.iter().fold(Selon::from(&self.droit.source), |s, t| s.avec(&t.source)).avec(&self.annee_incomplete.source)
    }
}
