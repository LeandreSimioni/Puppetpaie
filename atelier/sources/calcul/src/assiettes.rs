//! LES ASSIETTES DE CHAQUE RUBRIQUE DE SALAIRE d'une paie : la CSG, les Conges Spectacles, les majorees, la retraite d'un
//! intermittent sur l'annee, et ce que la limite de la prevoyance y reintegre.

use alloc::vec::Vec;
use droit::assiette::Assiette;
use droit::plafond::{AnneeAnterieure, AssiettesPlafonnees, Regularisees};
use socle::echec::R;
use socle::grandeurs::Montant;

use crate::deduction::{part_de_la_retraite, remuneration_de_la_retraite, retraite_abattue, Abattue};
use crate::entrees::Entrees;
use crate::garanties::Garanties;
use crate::plafonds::{plafond_de_l_annee_manque, plafonnees};

/// Les assiettes d'un montant de salaire (§7.4) : celles qui se calculent par rubrique de salaire
/// (`Assiette::par_rubrique`).
pub(crate) struct Assiettes {
    pub brut: Montant,
    pub brut_cs: Montant,
    pub csg: Montant,
    pub x115: Montant,
    pub x110: Montant,
    pub dfs: Option<Montant>,
    /// Les assiettes majorees apres la deduction forfaitaire specifique : la majoration s'applique au brut abattu
    /// (lettre circulaire Acoss 2013-019, annexe 1, R6 ; fiche Audiens « Les Conges Spectacles », 2023 : 334,50 =
    /// 300 x 1,115 ; atelier/reference/sources/majoration-caisses-conges/).
    pub x115_dfs: Option<Montant>,
    pub x110_dfs: Option<Montant>,
    /// La part de la tranche 1 de l'annee d'un intermittent qui revient a ce montant (7.6) : un salarie au mois n'en a pas.
    pub t1_annuelle: Option<Montant>,
}

impl Assiettes {
    /// L'assiette `a` de ce montant de salaire, s'il la porte : une assiette globale n'est pas celle d'une rubrique.
    pub fn de(&self, a: Assiette) -> Option<Montant> {
        match a {
            Assiette::Brut => Some(self.brut),
            Assiette::T1Annuelle => self.t1_annuelle,
            Assiette::BrutCs => Some(self.brut_cs),
            Assiette::BrutX115 => Some(self.x115),
            Assiette::BrutX110 => Some(self.x110),
            Assiette::BrutDfs => self.dfs,
            Assiette::BrutX115Dfs => self.x115_dfs,
            Assiette::BrutX110Dfs => self.x110_dfs,
            Assiette::Csg
            | Assiette::CsgRemplacement
            | Assiette::CsgRemplacementEcretee
            | Assiette::T1Journaliere
            | Assiette::T2Journaliere
            | Assiette::T2PrevoyanceJournaliere
            | Assiette::Apec
            | Assiette::ApecT2Journaliere
            | Assiette::Cet
            | Assiette::T2Annuelle
            | Assiette::CetAnnuelle
            | Assiette::T1Mensuelle
            | Assiette::T1MensuelleX115
            | Assiette::T2Mensuelle
            | Assiette::ApecMensuelle
            | Assiette::CetMensuelle
            | Assiette::T1T2Mensuelle
            | Assiette::T2Conventionnelle
            | Assiette::PssPeriode
            | Assiette::BrutChomage
            | Assiette::BrutPlafonne
            | Assiette::BrutX115Plafonne
            | Assiette::BrutPlafonneDfs
            | Assiette::BrutX115PlafonneDfs
            | Assiette::ForfaitSocial
            | Assiette::ContributionDeRupture
            | Assiette::Zero
            | Assiette::RemunerationPercueHorsEna
            | Assiette::RemunerationHabituelleHorsEna
            | Assiette::HeuresEnPlus
            | Assiette::HeuresEnPlusHeures
            | Assiette::HeuresEnPlusExonere
            | Assiette::ApprentiExonere
            | Assiette::ApprentiNonImposable
            | Assiette::ApprentiSansTaxes
            | Assiette::IjSubrogeesNettes
            | Assiette::IjSubrogeesAssiettePas => None,
        }
    }
}

/// LES RUBRIQUES DE SALAIRE D'UNE PAIE, chacune avec ses assiettes (7.4), et ce que les etapes suivantes y ajoutent.
pub(crate) struct Rubriques {
    /// Le brut soumis de la paie.
    pub brut: Montant,
    /// Celui que l'abattement de la CSG compte.
    pub brut_csg: Montant,
    pub parts: Vec<Assiettes>,
    /// La part du brut que l'abattement de la CSG a abattue, telle qu'elle s'est appliquee.
    pub abattue_appliquee: Montant,
    abattue_csg: Montant,
    base_prevoyance: Montant,
    taux_prevoyance: Option<socle::grandeurs::Taux>,
    autres_garanties: Montant,
}

/// 7.4 : les assiettes, par rubrique de salaire. La CSG abat la part du brut sous quatre plafonds, le plafond de la
/// vieillesse, regularisee sur l'annee comme lui (CSS L. 136-2, I ; BOSS, assiette generale, § 290 :
/// `regularisees.abattue_csg`, `Pile::assiette_csg`). INFERENCE, ecrite comme telle : sous deduction forfaitaire
/// specifique, les frais reintegres (7.5 bis) n'entrent pas dans l'assiette de la CSG. Leur reintegration est celle de
/// l'assiette des cotisations de securite sociale que la deduction abat (arrete du 4 septembre 2025, art. 9, I, al. 4) ;
/// la CSG garde la sienne, ou un remboursement de frais n'est pas un revenu d'activite, et l'Urssaf dit que la
/// deduction « ne s'applique pas au calcul de la CSG et de la CRDS » (`atelier/reference/sources/dfs/LISEZ-MOI.md`,
/// « Ce qui manque », 4) ; aucun texte depose ne dit la reintegration pour elle.
pub(crate) fn rubriques(e: &Entrees, brut: Montant, brut_csg: Montant, abattue_csg: Montant, g: &Garanties) -> Rubriques {
    let (bar, contributions) = (e.bareme, g.contributions);
    let mut rubriques = Rubriques {
        brut,
        brut_csg,
        parts: Vec::new(),
        abattue_appliquee: abattue_csg,
        abattue_csg,
        base_prevoyance: g.base_prevoyance,
        taux_prevoyance: g.taux_prevoyance,
        autres_garanties: g.autres,
    };
    // L'assiette des Conges Spectacles : les rubriques que le catalogue y met, d'un contrat que l'employeur declare a la
    // caisse -- et d'aucun autre (un CDI, un contrat de douze mois ou plus : `caisse_conges::affilie`).
    rubriques.parts = e.soumises().map(|l| rubriques.assiettes(e, l.montant, l.conges_spectacles && e.caisse_des_conges, !l.csg_sans_abattement)).collect();
    // UN MOIS SANS SALAIRE OU LA PART PATRONALE RESTE DUE (une sante maintenue pendant une suspension non indemnisee :
    // `sante_de_la_suspension`, « maintenue »). Les contributions de l'employeur aux garanties collectives entrent dans
    // l'assiette de la CSG (CSS L136-1-1, I, « toutes les sommes [...] dues [...] a l'occasion d'un travail », dont le III, 2°,
    // n'exclut pas les contributions aux garanties collectives : `atelier/reference/sources/suspension-non-remuneree/legi-extrait-code-de-la-
    // securite-sociale-20261015.md`) ; elles se repartissent au prorata du brut de chaque rubrique, et un brut nul ne les
    // repartit nulle part : elles vont entieres a la premiere rubrique soumise, plutot que de sortir de l'assiette. La part
    // patronale de la tranche 1 de la prevoyance aussi : regularisee, la tranche 1 d'un mois sans brut peut etre positive
    // (la somme des plafonds grandit plus que celle des remunerations), et sa cotisation est due. De meme, l'abattement
    // qu'une paie sans brut regularise va entier a cette rubrique. Sans aucune rubrique soumise, rien ne se pose : la part
    // abattue ecrite est celle qui s'est appliquee, nulle (`abattue_appliquee`), et la paie suivante de l'annee rattrape.
    if brut.est_nul() {
        match rubriques.parts.first_mut() {
            Some(premiere) if e.apprenti.is_none() => premiere.csg = (premiere.csg + contributions - bar.abattement_de(abattue_csg)).au_centime(),
            Some(_) | None => rubriques.abattue_appliquee = Montant::ZERO,
        }
    } else if brut_csg.est_nul() && e.apprenti.is_none() {
        // Un mois qui ne verse qu'une indemnite sans abattement : celui qu'il regularise va de meme a sa premiere rubrique.
        if let Some(premiere) = rubriques.parts.first_mut() {
            premiere.csg = (premiere.csg - bar.abattement_de(abattue_csg)).au_centime();
        }
    }
    rubriques
}

impl Rubriques {
    /// Les assiettes de `montant` de salaire, declare a la caisse des Conges Spectacles si `cs`, que la CSG abat si
    /// `s_abat`.
    fn assiettes(&self, e: &Entrees, montant: Montant, cs: bool, s_abat: bool) -> Assiettes {
        let (bar, brut) = (e.bareme, self.brut);
        // La part de la base de la prevoyance qui revient a cette rubrique, au prorata de son montant dans le brut.
        let base_prev = if brut > Montant::ZERO { self.base_prevoyance.prorata(montant, brut) } else { montant };
        let base_prev_t2 = if !self.autres_garanties.est_nul() && brut > Montant::ZERO {
            self.autres_garanties.prorata(montant, brut)
        } else {
            Montant::ZERO
        };
        let garanties = match self.taux_prevoyance {
            Some(taux) => base_prev.fois_taux(taux) + base_prev_t2,
            None => Montant::ZERO,
        };
        let csg = match &e.apprenti {
            Some(a) if a.exoneration.csg_due(brut) => bar.assiette_csg(a.exoneration.au_dela(montant, brut), self.brut_csg, self.abattue_csg) + garanties,
            Some(_) => Montant::ZERO,
            None if s_abat => bar.assiette_csg(montant, self.brut_csg, self.abattue_csg) + garanties,
            None => montant + garanties,
        };
        Assiettes {
            brut: montant,
            brut_cs: if cs { montant } else { Montant::ZERO },
            csg: csg.au_centime(),
            x115: (montant * bar.majoration_conges_115).au_centime(),
            x110: (montant * bar.majoration_conges_110).au_centime(),
            dfs: None,
            x115_dfs: None,
            x110_dfs: None,
            t1_annuelle: None,
        }
    }

    /// Une part sans salaire, que les frais reintegres d'une paie sans ligne de salaire prennent.
    pub fn ajouter_une_part_sans_salaire(&mut self, e: &Entrees) {
        let part = self.assiettes(e, Montant::ZERO, false, true);
        self.parts.push(part);
    }

    /// La somme de ce que `de` lit de chaque part.
    pub fn somme(&self, de: impl Fn(&Assiettes) -> Montant) -> Montant {
        self.parts.iter().fold(Montant::ZERO, |a, b| a + de(b))
    }

    /// La somme de ce que `de` lit des parts qui le portent.
    pub fn somme_dite(&self, de: impl Fn(&Assiettes) -> Option<Montant>) -> Montant {
        self.parts.iter().filter_map(de).fold(Montant::ZERO, |a, x| a + x)
    }
}

/// Ce que la limite de la prevoyance change a une paie (7.5 quater).
pub(crate) struct Reintegree {
    /// Les contributions de l'employeur aux garanties collectives, au centime.
    pub contribue: Montant,
    /// Ce qui en depasse la limite, soumis aux cotisations sans etre verse.
    pub montant: Montant,
    /// La base de calcul des cotisations de securite sociale, sans la deduction forfaitaire specifique : le brut, et ce
    /// qui s'y reintegre de la prevoyance.
    pub cotise: Montant,
    /// Les assiettes plafonnees, sur cette base.
    pub plafonnees: AssiettesPlafonnees,
}

/// 7.5 quater : la limite d'exclusion de la prevoyance (CSS D. 242-1 ; BOSS, protection sociale complementaire,
/// § 170-180, `atelier/reference/sources/boss/boss-protection-sociale-complementaire-20260101.txt` l. 280-285). Les
/// contributions de l'employeur aux garanties collectives (7.3) ne sont exclues de l'assiette des cotisations que dans
/// une limite de l'annee, comptee chez la compagnie, salarie par salarie (`droit::plafond::prevoyance_a_reintegrer`) :
/// la part qui la depasse « doit être intégrée dans l'assiette des cotisations de sécurité sociale et n'est dès lors pas
/// assujettie au forfait social » (§ 110). Elle entre dans la base de calcul des cotisations, jamais dans le brut verse :
/// un montant soumis non verse, comme les frais que la deduction forfaitaire specifique reintegre. L'abattement de la
/// deduction ne le touche pas : ces contributions « ne peuvent donner lieu à l'application de l'abattement au titre des
/// frais professionnels » (§ 50, l. 66 du meme fichier ; INFERENCE, ecrite comme telle : la phrase suit celle de la CSG et
/// de la CRDS, et se lit ici pour la deduction forfaitaire specifique, qu'aucun autre texte depose ne dit pour elles).
/// Le chomage et la retraite complementaire la comptent : leur assiette est celle de la securite sociale (Unedic,
/// reglement general, art. 49 ; circulaire Agirc-Arrco 2018-09-DC, art. 30). La regle est la meme pour toute paie, avec
/// ou sans contribution patronale : la limite monte avec la remuneration de l'annee, et une paie qui la releve rend ce
/// que l'annee avait reintegre de trop (`droit::plafond::prevoyance_a_reintegrer`, § 170 : « Le montant annuel »).
/// Les contributions sont celles de 7.3, au centime, comme chaque paie d'avant les a comptees (`annee::ALaLimite`).
/// Une paie sans contribution ni remuneration ne change ni les contributions de l'annee ni sa limite : elle n'a rien a
/// reintegrer ni a rendre, et ne lit pas l'annee. Toute autre la lit, et refuse si une paie d'avant ne se lit pas, en
/// la nommant (`conges::prevoyance_des_mois_anterieurs`), comme le plafond regularise.
pub(crate) fn reintegrer_la_prevoyance(e: &Entrees, rubriques: &mut Rubriques, abattue: &mut Option<Abattue>, deja: AssiettesPlafonnees, contributions: Montant) -> R<Reintegree> {
    let (bar, brut) = (e.bareme, rubriques.brut);
    let (maj115, maj110) = (bar.majoration_conges_115, bar.majoration_conges_110);
    let brut_abattu = abattue.as_ref().map(|a| a.brut);
    let contribue = contributions.au_centime();
    // Sous la deduction forfaitaire specifique, la remuneration soumise est le brut abattu ; sans elle, le brut.
    let remuneration_soumise = match brut_abattu {
        Some(abattu) => abattu,
        None => brut,
    };
    let prevoyance_reintegree = if contribue.est_nul() && remuneration_soumise.est_nul() {
        Montant::ZERO
    } else {
        let limite = bar.limite_prevoyance.as_ref().ok_or_else(|| plafond_de_l_annee_manque("limite_prevoyance"))?;
        let plafond_annuel = bar.plafond_securite_sociale.as_ref().ok_or_else(|| plafond_de_l_annee_manque("plafond_securite_sociale"))?.annuel;
        let avant = e.prevoyance_d_avant.clone()?;
        droit::plafond::prevoyance_a_reintegrer(limite, plafond_annuel, &avant, contribue, remuneration_soumise)
    };
    let cotise = brut + prevoyance_reintegree;
    if prevoyance_reintegree.est_nul() {
        return Ok(Reintegree { contribue, montant: prevoyance_reintegree, cotise, plafonnees: deja });
    }
    // L'excedent prend sa part, sans conges ni CSG (les contributions sont deja dans l'assiette de la CSG, 7.3) ; ses
    // assiettes abattues sont lui-meme. Ses assiettes majorees de 11,5 % et 10 % : AUCUN TEXTE DEPOSE NE TRANCHE pour
    // un montant soumis que l'employeur ne verse pas. La lettre circulaire Acoss 2013-019 (§ 1.3) dit « une majoration de
    // l'assiette afférente aux contributions VT et FNAL », assiette qui le compte ; le guide Urssaf de la formation
    // (2026, CFP et taxe d'apprentissage, assises sur le revenu d'activite de CSS L. 242-1) dit « les salaires à
    // déclarer sont ceux effectivement payés par l'entreprise, majorés d'un coefficient forfaitaire de 1,1150 »
    // (`atelier/reference/sources/majoration-caisses-conges/`). INFERENCE, ecrite comme telle : l'assiette se majore
    // entiere, excedent compris, comme la circulaire le dit de l'assiette.
    rubriques.parts.push(Assiettes {
        brut: prevoyance_reintegree,
        brut_cs: Montant::ZERO,
        csg: Montant::ZERO,
        x115: (prevoyance_reintegree * maj115).au_centime(),
        x110: (prevoyance_reintegree * maj110).au_centime(),
        dfs: brut_abattu.map(|_| prevoyance_reintegree),
        x115_dfs: brut_abattu.map(|_| (prevoyance_reintegree * maj115).au_centime()),
        x110_dfs: brut_abattu.map(|_| (prevoyance_reintegree * maj110).au_centime()),
        t1_annuelle: None,
    });
    if let Some(a) = abattue {
        a.brut += prevoyance_reintegree;
    }
    // Les tranches se refont sur la base de calcul des cotisations, regularisees comme elle (BOSS, assiette generale,
    // § 1220 ; `droit::plafond::RemunerationsRegularisees`) ; l'abattement de la CSG reste celui du brut (7.4).
    Ok(Reintegree { contribue, montant: prevoyance_reintegree, cotise, plafonnees: plafonnees(e, cotise, rubriques.brut_csg) })
}

/// LA RETRAITE COMPLEMENTAIRE SE COMPTE-T-ELLE SUR L'ANNEE sous ce bareme ? Seule cotise sur l'annee la paie dont le bareme
/// pose la ligne `retraite_t1` sur `t1_annuelle` : un cadre intermittent cotise sur ses tranches journalieres
/// (`par_categorie.cadre`, Audiens), et un permanent sur ses tranches du mois ; ni l'un ni l'autre n'a de tranche de
/// l'annee.
pub fn retraite_sur_l_annee(bar: &droit::forme_bareme::Pile) -> bool {
    bar.rubrique(&droit::forme_bareme::RETRAITE_T1).is_some_and(|r| r.base == Some(Assiette::T1Annuelle))
}

/// 7.5 ter : la retraite complementaire d'un intermittent, sur le plafond de l'annee chez la compagnie
/// (`droit::plafond::tranches_sous_le_plafond_annuel` : Audiens, « ce sont les plafonds annuels qui doivent etre
/// retenus » pour un non-cadre ; circulaire Agirc-Arrco 2018-09-DC, annexe A, art. 1, pour tout intermittent), sur la
/// remuneration que la retraite compte (`remuneration_de_la_retraite`). Rubrique par rubrique : quand toute la
/// remuneration de la paie est en tranche 1, la tranche de chaque rubrique est sa part, et la retraite d'un non-cadre se
/// calcule comme sur son brut ; sinon, au prorata ; une paie sans remuneration pose sa tranche (regularisee) sur sa
/// premiere rubrique. La tranche appliquee est la somme de celles des rubriques.
/// `None` : elle ne se compte pas sur l'annee (`retraite_sur_l_annee`).
pub(crate) fn retraite(e: &Entrees, rubriques: &mut Rubriques, cotise: Montant, deduction: Option<&Abattue>) -> R<Option<Regularisees>> {
    let Some(avant): Option<&AnneeAnterieure> = e.retraite_d_avant.as_ref() else { return Ok(None) };
    let dfs = deduction.map(|a| &a.deduction);
    let remuneration = remuneration_de_la_retraite(cotise, deduction.map(|a| a.brut), dfs)?;
    let t = droit::plafond::tranches_sous_le_plafond_annuel(remuneration, &e.bareme.tranches_du_plafond, avant);
    let abattue = retraite_abattue(dfs);
    for (i, r) in rubriques.parts.iter_mut().enumerate() {
        let part = part_de_la_retraite(abattue, r.dfs, r.brut)?;
        r.t1_annuelle = Some(if t.t1 == remuneration {
            part
        } else if remuneration.est_nul() {
            if i == 0 { t.t1 } else { Montant::ZERO }
        } else {
            t.t1.prorata(part, remuneration)
        });
    }
    Ok(Some(Regularisees { t1: rubriques.somme_dite(|r| r.t1_annuelle), ..t }))
}

/// L'assiette des Conges Spectacles dans la limite du plafond journalier que l'accord de la convention ecrit pour
/// l'emploi, quand la compagnie dit qu'il la lie (`clauses::plafond_conges_spectacles` ; C. trav. D. 7121-37),
/// multiplie par les jours travailles de la paie. Chaque rubrique en garde sa part, au prorata, la derniere prenant
/// l'arrondi : la ligne de la caisse, le 066 de la DSN et le certificat lisent cette seule base.
pub(crate) fn limiter_les_conges(e: &Entrees, rubriques: &mut Rubriques) {
    let Some(p) = e.plafond_des_conges else { return };
    let plafond = (e.jours * p).au_centime();
    let total = rubriques.somme(|b| b.brut_cs);
    if total <= plafond {
        return;
    }
    let mut reste = plafond;
    let derniere = rubriques.parts.iter().rposition(|b| !b.brut_cs.est_nul());
    for (i, b) in rubriques.parts.iter_mut().enumerate() {
        if b.brut_cs.est_nul() {
            continue;
        }
        b.brut_cs = if Some(i) == derniere { reste } else { plafond.prorata(b.brut_cs, total).au_centime() };
        reste -= b.brut_cs;
    }
}
