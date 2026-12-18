//! CE QU'UNE PAIE VALIDEE APPORTE A L'ANNEE CIVILE DE SON SALARIE (`ApportALAnnee`) : chaque cumul de l'annee que lit la
//! paie d'un mois suivant (la deduction forfaitaire specifique, les trajets, les kilometres, les heures supplementaires,
//! l'exonere des heures en plus, la masse du plafond et celle de la retraite d'un intermittent), compte une fois, quand
//! la paie se calcule pour s'ecrire (`etats::calculer_les_rangs`), et ecrit avec sa page (`paie_ecrite::PaieEcrite::annee`).
//! Le fichier des paies d'un mois en tient la copie, `apports/AAAA-MM.json` (`paies::FichierDesApports`), que la seule
//! ecriture des paies (`paies::ecrire`) refait avec lui : un cumul de l'annee lit ces petits fichiers, sans relire une
//! paie (`conges::cumul_de_l_annee` et les autres, par `variables::VariablesDUnePaie::apports`).

use serde::{Deserialize, Serialize};

use socle::date::{Jour, PeriodeOuverte};
use socle::echec::R;
use socle::grandeurs::{Heures, Montant, Unites};

use crate::calcul::Paie;

/// CE QU'UNE PAIE VALIDEE APPORTE A L'ANNEE : ce que chaque cumul de l'annee lit d'elle, tel qu'elle l'a paye ou
/// applique. La periode qu'elle paie (`periode`) dit ce qui est deja paye ici (`etats::IdentiteDePaie::payee_par`) : une
/// paie reprise d'un ancien logiciel qu'elle paie aussi n'est pas lue.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ApportALAnnee {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) periode: Option<PeriodeOuverte>,
    /// La deduction forfaitaire specifique retenue (`conges::dfs_des_mois_anterieurs`).
    #[serde(with = "socle::grandeurs::ecrit::nombre")]
    pub(crate) deduction_forfaitaire: Montant,
    /// La part du forfait mobilites durables restee hors assiette, et la prise en charge obligatoire de l'abonnement
    /// (`conges::transports_des_mois_anterieurs`).
    #[serde(with = "socle::grandeurs::ecrit::nombre")]
    pub(crate) forfait_mobilites: Montant,
    #[serde(with = "socle::grandeurs::ecrit::nombre")]
    pub(crate) abonnement: Montant,
    /// Les kilometres payes en indemnite kilometrique, ligne par ligne, chacun au jour dont la fiche dit le vehicule
    /// (`conges::kilometres_des_mois_anterieurs`).
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub(crate) kilometres: Vec<KilometresPayes>,
    /// Les heures supplementaires payees (`conges::heures_supplementaires_des_mois_anterieurs`).
    #[serde(with = "socle::grandeurs::ecrit::nombre")]
    pub(crate) heures_supplementaires: Heures,
    /// Le montant net des heures en plus exonere d'impot (`conges::exonere_des_mois_anterieurs`).
    #[serde(with = "socle::grandeurs::ecrit::nombre")]
    pub(crate) heures_en_plus_exonerees: Montant,
    /// Ce qu'elle ajoute a la masse du plafond de l'annee, partie de rien (`calcul::ajouter_a_l_annee`) : rien pour la
    /// paie d'un artiste.
    pub(crate) plafond: droit::plafond::AnneeAnterieure,
    /// Ce qu'elle ajoute a l'annee de la retraite complementaire, partie de rien (`calcul::ajouter_a_la_retraite_de_l_annee`) ;
    /// seule celle d'un contrat d'intermittent (pas paye au mois) l'a.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) retraite: Option<droit::plafond::AnneeAnterieure>,
}

/// DES KILOMETRES PAYES EN INDEMNITE KILOMETRIQUE, et le jour dont la fiche du salarie dit le vehicule : le premier jour de
/// leur ligne, sinon le dernier du mois (comme `crate::kilometres_au_bareme`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KilometresPayes {
    pub(crate) jour: Jour,
    #[serde(with = "socle::grandeurs::ecrit::nombre")]
    pub(crate) kilometres: Unites,
}

/// CE QUE LE SALARIE A RECU UN MOIS D'AVANT, TEL QUE LES CUMULS DE L'ANNEE LE LISENT (`etats::apports_du_mois`), sans
/// relire une paie : ce qui lui a ete verse (`versees` : l'apport de chaque paie validee, puis chaque paie reprise d'un
/// ancien logiciel qu'aucune d'elles ne paie aussi) ; ce qui fait masse pour le plafond (`regularisees` : chaque paie
/// validee qui se regularise, puis chaque versement de rappels) ; ce qui fait l'annee de la retraite d'un intermittent
/// (`intermittentes` : ses paies et versements de contrats d'intermittent) ; ce que chaque paie validee a ecrit pour la
/// limite de la prevoyance (`prevoyance`, lu sur sa page : `EcritALaLimite`). Chaque lecture garde son refus a elle.
#[derive(Debug)]
pub struct ApportsDUnMois {
    pub(crate) versees: R<Vec<VerseeDansLAnnee>>,
    pub(crate) regularisees: R<Vec<droit::plafond::AnneeAnterieure>>,
    pub(crate) intermittentes: R<Vec<droit::plafond::AnneeAnterieure>>,
    pub(crate) prevoyance: R<Vec<EcritALaLimite>>,
}

/// CE QU'UNE PAIE A ECRIT, TEL QUE LA LIMITE D'EXCLUSION DE LA PREVOYANCE LE LIT (CSS D. 242-1 ; BOSS, protection sociale
/// complementaire, § 170-180 ; `droit::plafond::CumulDeLaPrevoyance`) : ses lignes de cotisation qui ont une part
/// patronale (`lignes`, dont la paie qui la lit ne compte que celles de ses garanties collectives :
/// `calcul::contributions_aux_garanties`), sa remuneration soumise a cotisations de securite sociale sans ce qu'elle a
/// reintegre (`remuneration`), et ce qu'elle a reintegre (`reintegree`). Il se lit sur ce que la paie a ecrit, telle
/// qu'elle l'ecrivait, sans la relire ni la recalculer : une paie ecrite avant que le calcul compte la limite n'a rien
/// reintegre (`FormeDePaie::prevoyance_reintegree`). Une paie decoupee, periode par periode ; ses rappels de salaire de la
/// meme annee, chacun pour sa difference, comme dans la masse du plafond (`calcul::ajouter_a_l_annee`).
#[derive(Debug, Clone)]
pub struct EcritALaLimite {
    lignes: Vec<crate::calcul::LigneCotisation>,
    remuneration: Montant,
    reintegree: Montant,
}

impl EcritALaLimite {
    /// Rien d'ecrit.
    const RIEN: EcritALaLimite = EcritALaLimite { lignes: Vec::new(), remuneration: Montant::ZERO, reintegree: Montant::ZERO };

    /// CE QU'ECRIT UNE PAIE D'UN SEUL TENANT, ou une periode, ou un rappel : ses `lignes`, son `brut` et ses `bases`, sa
    /// deduction forfaitaire specifique (`sous_dfs`) et ce qu'elle a reintegre (`reintegree`). Sa remuneration est sa base
    /// de calcul des cotisations de securite sociale (BOSS, protection sociale complementaire, § 80 : « La rémunération
    /// du salarié prise en compte correspond à l'assiette des cotisations de sécurité sociale » ; le brut abattu sous
    /// deduction forfaitaire specifique), sans ce qu'elle a reintegre (§ 100 : « la part des contributions de l'employeur
    /// [...] qui excède les limites de l'exclusion d'assiette » n'est pas prise en compte).
    fn d_une_part(
        lignes: &[crate::calcul::LigneCotisation], brut: Montant, bases: &std::collections::BTreeMap<droit::assiette::Assiette, crate::calcul::BaseDeCotisation>,
        sous_dfs: bool, reintegree: Montant,
    ) -> R<EcritALaLimite> {
        let remuneration = match sous_dfs {
            true => {
                let a = droit::assiette::Assiette::BrutDfs;
                bases.get(&a).ok_or_else(|| socle::echec::paie_illisible(a.nom()))?.en_euros(a)? - reintegree
            }
            false => brut,
        };
        Ok(EcritALaLimite { lignes: lignes.iter().filter(|l| !l.montant_pat.est_nul()).cloned().collect(), remuneration, reintegree })
    }

    /// `autre` en plus.
    fn joindre(&mut self, autre: EcritALaLimite) {
        self.lignes.extend(autre.lignes);
        self.remuneration += autre.remuneration;
        self.reintegree += autre.reintegree;
    }

    /// CE QU'A ECRIT LA PAGE `f` D'UNE PAIE VALIDEE DE L'ANNEE `annee`.
    pub(crate) fn de_la_page<A>(f: &crate::paie_ecrite::FormeDePaie<A>, annee: socle::mois::Annee) -> R<EcritALaLimite> {
        let mut e = EcritALaLimite::RIEN;
        for r in f.rappels.iter().filter(|r| r.mois_rappele.annee() == annee) {
            e.joindre(EcritALaLimite::du_rappel(r)?);
        }
        if f.periodes.is_empty() {
            e.joindre(EcritALaLimite::d_une_part(&f.lignes, f.brut, &f.bases, f.deduction_forfaitaire.is_some(), f.prevoyance_reintegree())?);
        }
        for p in &f.periodes {
            e.joindre(EcritALaLimite::de_la_page(p, annee)?);
        }
        Ok(e)
    }

    /// CE QU'A CALCULE LA PAIE `p`, d'un contrat precedent du meme mois.
    pub(crate) fn de_la_paie(p: &Paie) -> R<EcritALaLimite> {
        let annee = p.engagement.mois.annee();
        let mut e = EcritALaLimite::RIEN;
        for r in p.rappels.iter().filter(|r| r.mois_rappele.annee() == annee) {
            e.joindre(EcritALaLimite::du_rappel(r)?);
        }
        if p.periodes.is_empty() {
            e.joindre(EcritALaLimite::d_une_part(&p.lignes, p.brut, &p.bases, p.deduction_forfaitaire.is_some(), p.prevoyance_reintegree)?);
        }
        for part in &p.periodes {
            e.joindre(EcritALaLimite::de_la_paie(part)?);
        }
        Ok(e)
    }

    /// Ce qu'ecrit un rappel de salaire : sa difference.
    fn du_rappel(r: &crate::rappel::RappelCotise) -> R<EcritALaLimite> {
        let reintegree = match r.prevoyance_reintegree {
            Some(m) => m,
            None => Montant::ZERO,
        };
        EcritALaLimite::d_une_part(&r.lignes, r.brut, &r.bases, r.deduction_forfaitaire.is_some(), reintegree)
    }

    /// CE QU'IL COMPTE POUR LA LIMITE d'une paie dont les garanties collectives sont `garanties`
    /// (`calcul::garanties_collectives`).
    pub(crate) fn dans_le_cumul(&self, garanties: &[droit::forme_bareme::IdDeCotisation]) -> droit::plafond::CumulDeLaPrevoyance {
        droit::plafond::CumulDeLaPrevoyance {
            contributions: crate::calcul::contributions_aux_garanties(&self.lignes, garanties),
            remunerations: self.remuneration,
            reintegree: self.reintegree,
        }
    }
}

/// UNE PAIE VERSEE UN MOIS D'AVANT, TELLE QU'UN CUMUL DE L'ANNEE LA LIT : l'apport d'une paie validee ici, ou une paie
/// reprise d'un ancien logiciel telle que ses pieces la disent (`importe::PaieReprise`).
#[derive(Debug, Clone)]
pub enum VerseeDansLAnnee {
    Validee(Box<ApportALAnnee>),
    Reprise(crate::importe::PaieReprise),
}

impl VerseeDansLAnnee {
    /// La cle de la reprise des cumuls de l'annee (`droit::fiche::RepriseDesCumuls`), que seule une paie reprise donne.
    pub(crate) fn reprise_des_cumuls(&self) -> Option<droit::fiche::RepriseDesCumuls> {
        match self {
            VerseeDansLAnnee::Validee(_) => None,
            VerseeDansLAnnee::Reprise(r) => Some(r.paie.reprise_des_cumuls()),
        }
    }
}

impl ApportALAnnee {
    /// CE QUE LA PAIE `p` APPORTE A L'ANNEE, `intermittent` : son contrat n'est pas paye au mois. `regles` : celles des
    /// rubriques de la compagnie. Ce que la paie ne dit pas (ses kilometres, une assiette) est un defaut du logiciel, qui
    /// remonte.
    pub(crate) fn de_la_paie(p: &Paie, intermittent: bool, regles: &droit::catalogue::Regles) -> R<ApportALAnnee> {
        let mois = p.engagement.mois;
        let de = |code: &droit::catalogue::RegleDeRubrique| -> Montant { p.remuneration.iter().filter(|l| regles.de(&l.code) == *code).map(|l| l.montant).sum() };
        let mut kilometres = Vec::new();
        for l in p.engagement.lignes.iter().filter(|l| regles.de(l.rubrique()) == crate::INDEMNITE_KILOMETRIQUE) {
            let km = match l.frais().and_then(|f| f.quantite) {
                Some(crate::ligne::QuantiteDeLigne::Unites(u)) => u,
                _ => {
                    return Err(socle::echec::erreur(
                        socle::echec::Classe::DefautDuLogiciel,
                        format!(
                            "Indemnité kilométrique de {} : la paie de {} ne dit pas les kilomètres qu'elle a payés : le signaler au développeur.",
                            p.engagement.qui(),
                            mois.libelle(socle::mois::Graphie::Accentuee)
                        ),
                    ))
                }
            };
            let jour = match l.dates().first() {
                Some(d) => d.jour(),
                None => mois.dernier_jour(),
            };
            kilometres.push(KilometresPayes { jour, kilometres: km });
        }
        use droit::assiette::Assiette::HeuresEnPlusExonere;
        let exonere = p.bases.get(&HeuresEnPlusExonere).map(|x| x.en_euros(HeuresEnPlusExonere)).transpose()?;
        let mut plafond = droit::plafond::AnneeAnterieure::debut();
        crate::calcul::ajouter_a_l_annee(&mut plafond, p)?;
        let retraite = match intermittent {
            true => {
                let mut r = droit::plafond::AnneeAnterieure::debut();
                crate::calcul::ajouter_a_la_retraite_de_l_annee(&mut r, p)?;
                Some(r)
            }
            false => None,
        };
        Ok(ApportALAnnee {
            periode: crate::etats::IdentiteDePaie::d_une_paie(p).periode,
            deduction_forfaitaire: p.deduction_forfaitaire.iter().fold(Montant::ZERO, |a, d| a + d.montant),
            forfait_mobilites: de(&crate::FORFAIT_MOBILITES),
            abonnement: de(&crate::ABONNEMENT_TRANSPORT),
            kilometres,
            heures_supplementaires: crate::heures_en_plus::supplementaires_payees(&p.remuneration, regles)?,
            heures_en_plus_exonerees: exonere.into_iter().fold(Montant::ZERO, |a, x| a + x),
            plafond,
            retraite,
        })
    }
}
