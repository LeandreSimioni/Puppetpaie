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
use socle::grandeurs::{Brut, ImpotPreleve, Kilometres, Montant, NetImposable};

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
    pub(crate) heures_supplementaires: socle::grandeurs::HeuresSupplementaires,
    /// Le montant net des heures en plus exonere d'impot (`conges::exonere_des_mois_anterieurs`).
    #[serde(with = "socle::grandeurs::ecrit::nombre")]
    pub(crate) heures_en_plus_exonerees: Montant,
    /// Ce qu'elle dit a l'impot, rappels compris. Absent : un apport ecrit avant qu'il le porte, dont la page se lit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) impose: Option<Impose>,
    /// Le salaire d'un apprenti qu'elle n'a pas impose (`conges::non_imposable_des_mois_anterieurs`) ; seule la sienne l'a.
    #[serde(default, skip_serializing_if = "Option::is_none", with = "socle::grandeurs::ecrit::nombre::option")]
    pub(crate) apprenti_non_imposable: Option<Montant>,
    /// Ce qu'elle ajoute a la masse du plafond de l'annee, partie de rien (`calcul::ajouter_a_l_annee`) : rien pour la
    /// paie d'un artiste.
    pub(crate) plafond: droit::plafond::AnneeAnterieure,
    /// Ce qu'elle ajoute a l'annee de la retraite complementaire, partie de rien (`calcul::ajouter_a_la_retraite_de_l_annee`) ;
    /// seule celle d'un contrat d'intermittent (pas paye au mois) l'a.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) retraite: Option<droit::plafond::AnneeAnterieure>,
    /// Ce qu'elle compte pour la limite d'exclusion de la prevoyance (`droit::plafond::CumulDeLaPrevoyance` : ses
    /// contributions aux garanties collectives, sa remuneration, ce qu'elle a reintegre), ses periodes et ses rappels de
    /// l'annee compris (`EcritALaLimite::dans_le_cumul`), compte quand elle se valide. Absent : un apport ecrit avant qu'il
    /// le porte, dont la page se lit une fois quand l'annee en a besoin (`etats::lire_les_apports`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) prevoyance: Option<droit::plafond::CumulDeLaPrevoyance>,
}

/// LE NET IMPOSABLE D'UNE PAIE ET L'IMPOT QU'ELLE RETIENT ; vide : elle ne le dit pas.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Impose {
    #[serde(default, skip_serializing_if = "Option::is_none", with = "socle::grandeurs::ecrit::nombre::option")]
    pub net_imposable: Option<NetImposable>,
    #[serde(default, skip_serializing_if = "Option::is_none", with = "socle::grandeurs::ecrit::nombre::option")]
    pub impot: Option<ImpotPreleve>,
}

impl Impose {
    pub(crate) const RIEN: Impose = Impose { net_imposable: Some(NetImposable::ZERO), impot: Some(ImpotPreleve::ZERO) };
    pub(crate) const NON_DIT: Impose = Impose { net_imposable: None, impot: None };

    pub(crate) fn plus(self, autre: Impose) -> Impose {
        fn somme<N: std::ops::Add<Output = N>>(a: Option<N>, b: Option<N>) -> Option<N> {
            Some(a? + b?)
        }
        Impose { net_imposable: somme(self.net_imposable, autre.net_imposable), impot: somme(self.impot, autre.impot) }
    }

    pub(crate) fn d_une_paie(net_imposable: NetImposable, rappels: &[crate::rappel::RappelCotise], pas: Option<&droit::pas::Versement>) -> Impose {
        let net_imposable = net_imposable + crate::rappel::RappelCotise::net_imposable_de(rappels);
        let impot = match pas {
            Some(v) => Some(v.impot_retenu()),
            // Un mois sans paie n'a pas de prelevement.
            None => net_imposable.est_nul().then_some(ImpotPreleve::ZERO),
        };
        Impose { net_imposable: Some(net_imposable), impot }
    }

    pub(crate) fn d_une_reprise(r: &crate::importe::PaieReprise) -> Impose {
        Impose { net_imposable: r.paie.nets.net_imposable, impot: r.paie.nets.pas }
    }
}

/// Le net des heures en plus qu'une paie, rappels compris, exonere d'impot.
pub fn heures_exonerees(bases: &std::collections::BTreeMap<droit::assiette::Assiette, crate::calcul::BaseDeCotisation>, rappels: &[crate::rappel::RappelCotise]) -> R<Montant> {
    let a = droit::assiette::Assiette::HeuresEnPlusExonere;
    std::iter::once(bases).chain(rappels.iter().map(|r| &r.bases)).filter_map(|b| b.get(&a)).map(|b| b.en_euros(a)).sum()
}

/// DES KILOMETRES PAYES EN INDEMNITE KILOMETRIQUE, et le jour dont la fiche du salarie dit le vehicule : le premier jour de
/// leur ligne, sinon le dernier du mois (comme `crate::kilometres_au_bareme`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KilometresPayes {
    pub(crate) jour: Jour,
    #[serde(with = "socle::grandeurs::ecrit::nombre")]
    pub(crate) kilometres: Kilometres,
}

#[derive(Debug)]
pub struct ApportsDUnMois {
    pub(crate) versees: R<Vec<VerseeDansLAnnee>>,
    pub(crate) regularisees: R<Vec<droit::plafond::AnneeAnterieure>>,
    pub(crate) intermittentes: R<Vec<droit::plafond::AnneeAnterieure>>,
    pub(crate) prevoyance: R<Vec<R<ALaLimite>>>,
    pub(crate) reprises: R<Vec<crate::importe::PaieReprise>>,
    /// Ce que ses paies, ses versements de rappels et ses paies reprises disent a l'impot.
    pub(crate) imposes: R<Vec<Impose>>,
    /// Le net des heures en plus que chaque versement de rappels exonere d'impot.
    pub(crate) exoneres_des_versements: R<Vec<Montant>>,
}

impl ApportsDUnMois {
    /// Ce que le mois dit a l'impot.
    pub(crate) fn impose(&self) -> R<Impose> {
        Ok(self.imposes.as_ref().map_err(Clone::clone)?.iter().fold(Impose::RIEN, |a, x| a.plus(*x)))
    }
}

/// CE QU'UNE PAIE VALIDEE D'UN MOIS D'AVANT COMPTE POUR LA LIMITE D'EXCLUSION DE LA PREVOYANCE : ce que son apport porte
/// (`ApportALAnnee::prevoyance`), ou, pour un apport ecrit avant qu'il le porte, ce que sa page a ecrit, lu une fois
/// (`EcritALaLimite::de_la_page`), dont la paie qui la lit compte les garanties collectives.
#[derive(Debug, Clone)]
pub enum ALaLimite {
    Apport(droit::plafond::CumulDeLaPrevoyance),
    Page(EcritALaLimite),
}

impl ALaLimite {
    /// CE QU'ELLE COMPTE pour une paie dont les garanties collectives sont `garanties` (`calcul::garanties_collectives`).
    pub(crate) fn dans_le_cumul(&self, garanties: &[droit::forme_bareme::IdDeCotisation]) -> R<droit::plafond::CumulDeLaPrevoyance> {
        match self {
            ALaLimite::Apport(c) => Ok(*c),
            ALaLimite::Page(e) => e.dans_le_cumul(garanties),
        }
    }
}

/// CE QU'UNE PAIE A ECRIT, TEL QUE LA LIMITE D'EXCLUSION DE LA PREVOYANCE LE LIT (CSS D. 242-1 ; BOSS, protection sociale
/// complementaire, § 170-180 ; `droit::plafond::CumulDeLaPrevoyance`) : les lignes de cotisation de chacune de ses parts
/// (`parts` : la paie d'un seul tenant, ou chaque periode d'une paie decoupee, et chaque rappel de salaire de la meme
/// annee, pour sa difference, comme dans la masse du plafond, `calcul::ajouter_a_l_annee`), dont la limite compte les
/// contributions aux garanties collectives, part par part (`calcul::contributions_aux_garanties`, au centime comme la
/// paie les a comptees) ; sa remuneration soumise a cotisations de securite sociale sans ce qu'elle a reintegre
/// (`remuneration`), et ce qu'elle a reintegre (`reintegree`). C'est ainsi que se compte l'apport d'une paie qui se
/// valide (`ApportALAnnee::prevoyance`), une paie d'un contrat precedent du meme mois, et la page d'un apport ecrit avant
/// qu'il porte la limite : ce que la paie a ecrit, sans la recalculer.
#[derive(Debug, Clone)]
pub struct EcritALaLimite {
    parts: Vec<Vec<crate::calcul::LigneCotisation>>,
    remuneration: Montant,
    reintegree: Montant,
}

impl EcritALaLimite {
    /// Rien d'ecrit.
    const RIEN: EcritALaLimite = EcritALaLimite { parts: Vec::new(), remuneration: Montant::ZERO, reintegree: Montant::ZERO };

    /// CE QU'ECRIT UNE PAIE D'UN SEUL TENANT, ou une periode, ou un rappel : ses `lignes`, son `brut` et ses `bases`, sa
    /// deduction forfaitaire specifique (`sous_dfs`) et ce qu'elle a reintegre (`reintegree`). Sa remuneration est sa base
    /// de calcul des cotisations de securite sociale (BOSS, protection sociale complementaire, § 80 : « La rémunération
    /// du salarié prise en compte correspond à l'assiette des cotisations de sécurité sociale » ; le brut abattu sous
    /// deduction forfaitaire specifique), sans ce qu'elle a reintegre (§ 100 : « la part des contributions de l'employeur
    /// [...] qui excède les limites de l'exclusion d'assiette » n'est pas prise en compte).
    fn d_une_part(
        lignes: &[crate::calcul::LigneCotisation], brut: Brut, bases: &std::collections::BTreeMap<droit::assiette::Assiette, crate::calcul::BaseDeCotisation>,
        sous_dfs: bool, reintegree: Montant,
    ) -> R<EcritALaLimite> {
        let remuneration = match sous_dfs {
            true => {
                let a = droit::assiette::Assiette::BrutDfs;
                bases.get(&a).ok_or_else(|| socle::echec::paie_illisible(a.nom()))?.en_euros(a)? - reintegree
            }
            false => brut.montant(),
        };
        Ok(EcritALaLimite { parts: vec![lignes.to_vec()], remuneration, reintegree })
    }

    /// `autre` en plus.
    fn joindre(&mut self, autre: EcritALaLimite) {
        self.parts.extend(autre.parts);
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
            e.joindre(EcritALaLimite::d_une_part(&f.lignes, f.brut, &f.bases, f.deduction_forfaitaire.is_some(), crate::paie_ecrite::reintegree_ecrite(f.prevoyance_reintegree))?);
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
        EcritALaLimite::d_une_part(&r.lignes, r.brut, &r.bases, r.deduction_forfaitaire.is_some(), crate::paie_ecrite::reintegree_ecrite(r.prevoyance_reintegree))
    }

    /// CE QU'IL COMPTE POUR LA LIMITE d'une paie dont les garanties collectives sont `garanties`
    /// (`calcul::garanties_collectives`) : les contributions de chaque part, au centime, comme chacune les a comptees.
    pub(crate) fn dans_le_cumul(&self, garanties: &[droit::forme_bareme::IdDeCotisation]) -> R<droit::plafond::CumulDeLaPrevoyance> {
        Ok(droit::plafond::CumulDeLaPrevoyance {
            contributions: self.parts.iter().try_fold(Montant::ZERO, |a, p| crate::calcul::contributions_aux_garanties(p, garanties).map(|c| a + c.au_centime()))?,
            remunerations: self.remuneration,
            reintegree: self.reintegree,
        })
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
    /// remonte. `garanties` : ses garanties collectives (`calcul::garanties_collectives`), qui disent ce qu'elle compte pour
    /// la limite de la prevoyance ; `None` pour une page relue telle qu'elle est ecrite, dont le bareme du jour ne se
    /// reconstruit pas (`etats::donner_leur_apport_aux_pages`) : son apport ne porte pas la limite, et sa page se lit quand
    /// l'annee en a besoin.
    pub(crate) fn de_la_paie(p: &Paie, pas: Option<&droit::pas::Versement>, intermittent: bool, regles: &droit::catalogue::Regles, garanties: Option<&[droit::forme_bareme::IdDeCotisation]>) -> R<ApportALAnnee> {
        let mois = p.engagement.mois;
        let de = |code: &droit::catalogue::RegleDeRubrique| -> Montant { p.remuneration.iter().filter(|l| regles.de(&l.code) == *code).map(|l| l.montant).sum() };
        let mut kilometres = Vec::new();
        for l in p.engagement.lignes.iter().filter(|l| regles.de(l.rubrique()) == crate::INDEMNITE_KILOMETRIQUE) {
            let km = match l.frais().and_then(|f| f.quantite) {
                Some(crate::ligne::QuantiteDeLigne::Unites(u)) => Kilometres::d_une_ligne(u),
                _ => {
                    return Err(socle::echec::erreur(
                        socle::echec::Classe::DefautDuLogiciel,
                        format!(
                            socle::du_logiciel!("Indemnité kilométrique de {} : la paie {} ne dit pas les kilomètres qu'elle a payés."),
                            p.engagement.qui(),
                            socle::texte::de(&mois.libelle(socle::mois::Graphie::Accentuee))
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
        use droit::assiette::Assiette::ApprentiNonImposable;
        let base = |a: droit::assiette::Assiette| p.bases.get(&a).map(|x| x.en_euros(a)).transpose();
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
            heures_en_plus_exonerees: heures_exonerees(&p.bases, &p.rappels)?,
            impose: Some(Impose::d_une_paie(p.net_imposable, &p.rappels, pas)),
            apprenti_non_imposable: base(ApprentiNonImposable)?,
            plafond,
            retraite,
            prevoyance: garanties.map(|g| EcritALaLimite::de_la_paie(p).and_then(|e| e.dans_le_cumul(g))).transpose()?,
        })
    }
}
