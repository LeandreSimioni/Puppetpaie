//! Les minima conventionnels confrontes a une paie (la table et ses grilles : `droit::minima`) : des avertissements.
//! `avertissements` lit la grille de la convention ; `sous_le_smic` lit la loi.
//!
//! Chaque minimum prend, quand la paie ne dit pas tout, l'hypothese la plus basse : un avertissement qui crie a tort ne
//! se lit plus. Sauf l'echelon et l'anciennete, que seule la compagnie connait (l'echelon de la CCNEAC, l'anciennete
//! que demandent la grille administrative de la 3090 et les conditions `anciennete` des grilles) : sans la case de la
//! fiche, le calcul refuse en la nommant.

use std::collections::{BTreeMap, BTreeSet};

use droit::clauses::IDCC_CCNEAC;
use droit::fiche::AnnexeConvention;
use droit::minima::CleDeGrille;
use droit::fiche::{Idcc, IDCC_2642, IDCC_3090, IDCC_3097};
use droit::fiche::{CasePieceSalarie, Lue, Statut};

use crate::calcul::{LigneBrut, Paie};
use droit::catalogue::{rubrique, CodeDeRubrique, Unite};
use droit::contexte::Contexte;
use socle::date::{repr_texte, Duree, EnJours, Jour};
use droit::emplois;
use crate::{Avis, Engagement};
use droit::minima::{grille_au, palier, plancher, plus_bas, signataire, table, Conditions, Convention, Grille, Minimum, Par, Plancher, SpectacleDuContrat, Table};
use socle::texte::{euros, virgule};
use socle::grandeurs::{Cachets, Coefficient, Heures, HeuresParUnite, Jours, MontantUnitaire, NonNul, Services, Taux};
use socle::echec::{refus, Echec, R};
use crate::ligne::QuantiteDeLigne;
/// L'IDCC d'un contrat (`droit::minima::idcc_du_contrat`) : celui de la compagnie, sauf pour l'emission de television du
/// spectacle `sp` (un contrat paye au mois n'en a pas).
pub fn idcc_du_contrat(idcc: &droit::fiche::Idcc, sp: Option<&droit::fiche::Spectacle>, sal: &droit::fiche::ChampsSalarie) -> R<droit::fiche::Idcc> {
    let Some(sp) = sp.filter(|s| s.emission_tv_1734.dite() == Some(&true)) else { return Ok(idcc.clone()) };
    droit::minima::idcc_du_contrat(idcc, &SpectacleDuContrat { emission_tv_1734: true, cle: &sp.cle }, sal)
}

/// Les rubriques que les minima savent comparer (`rubriques-base.json`).
use droit::catalogue::{HEURE, REPETITION};
const JOURNEE: CodeDeRubrique = CodeDeRubrique::du_moteur("journee");
const SEMAINE: CodeDeRubrique = CodeDeRubrique::du_moteur("semaine");

/// Un cachet de representation, celui que les grilles de cachets comparent et que leurs paliers comptent.
fn cachet(c: &CodeDeRubrique) -> bool {
    *c == droit::catalogue::CACHET
}

/// LES CACHETS QUE DISENT LES LIGNES `lignes` de la rubrique `voulue` (`cachet` : les representations, que comptent les
/// paliers des grilles ; `cachet_repetition` : les journees de repetition), sur les cartes d'un salarie dans le mois
/// (`compte_du_salarie`).
fn cachets_de<'a>(lignes: impl IntoIterator<Item = &'a crate::LignePaie>, voulue: impl Fn(&CodeDeRubrique) -> bool) -> Cachets {
    lignes
        .into_iter()
        .filter(|l| voulue(l.rubrique()))
        .filter_map(|l| match l.quantite(Unite::Cachet) {
            Some(QuantiteDeLigne::Cachets(c)) => Some(c),
            _ => None,
        })
        .sum()
}

/// CE QUE LE SALARIE `salarie` COMPTE DANS LE MOIS `vue` (`droit::minima::CompteDuMois`), pour une carte du spectacle
/// `spectacle` : ses representations, sur toutes ses cartes du mois (« Nombre de représentations par mois », CCN 3090,
/// avenant du 21/07/2025), et ses journees de repetition, sur celles du meme spectacle seules. La repetition est « une
/// séance de travail pendant laquelle les artistes musiciens participent à la mise au point d'un spectacle en vue de sa
/// représentation » (annexe 1, art. 2.13, KALIARTI000028157555 ; annexe 2, KALIARTI000028157630) : ses journees, que
/// comptent les abattements, sont celles d'un spectacle ; le texte ne dit pas sur quelle duree, et le mois en compte le
/// moins, donc le plus petit abattement. Une carte sans spectacle n'a de journees d'aucun spectacle : aucun abattement.
/// L'aide d'une ligne et l'avertissement de minimum comptent l'un comme l'autre.
pub fn compte_du_salarie(vue: &crate::saisie::VueDuMois, salarie: &droit::contexte::IdSalarie, spectacle: Option<&droit::contexte::IdSpectacle>) -> droit::minima::CompteDuMois {
    let cartes = || vue.engagements.iter().filter(|c| c.salarie.as_ref() == Some(salarie));
    droit::minima::CompteDuMois {
        representations: cachets_de(cartes().flat_map(|c| c.lignes()), cachet),
        repetitions: cachets_de(cartes().filter(|c| spectacle.is_some() && c.spectacle.as_ref() == spectacle).flat_map(|c| c.lignes()), |c| *c == droit::catalogue::CACHET_REPETITION),
    }
}
fn repetition(c: &CodeDeRubrique) -> bool {
    *c == REPETITION
}
fn horaire(c: &CodeDeRubrique) -> bool {
    [HEURE, JOURNEE, SEMAINE].contains(c)
}
fn mensuel(c: &CodeDeRubrique) -> bool {
    *c == crate::conges::MOIS_PAYE
}


// ------------------------------------------------------------- les petits outils

/// Le prix d'une unite `montant` (une semaine, la valeur d'une grille) pour chacune de ses heures `heures`, exact ; des
/// heures nulles, lues de la table `cle`, se refusent.
fn par_heure(montant: MontantUnitaire, heures: HeuresParUnite, cle: &str) -> R<MontantUnitaire> {
    montant.par_heure_de_l_unite(heures).ok_or_else(|| manque(cle))
}

/// UN MENSUEL RAMENE A L'HEURE, dans toute convention (le salaire de base d'un mois, la base mensuelle d'un CDDU de la
/// 2642, la valeur d'une grille au mois) : `mensuel` sur les heures du mois `heures`, au centime le plus proche, au pair
/// sur le demi, dans sa forme la plus courte. Aucun texte ne fixe cet arrondi. Des heures nulles, lues de la table `cle`,
/// se refusent.
fn horaire_du_mensuel(mensuel: MontantUnitaire, heures: Heures, cle: &str) -> R<MontantUnitaire> {
    let horaire = mensuel.par_heure(heures).ok_or_else(|| manque(cle))?;
    Ok(socle::grandeurs::courte(socle::grandeurs::au_centieme_au_pair(horaire)))
}

/// Ce que la ligne paie a l'heure, au centime, au pair sur le demi ; `None` : elle ne compte aucune heure.
fn paye_a_l_heure(l: &LigneBrut) -> Option<MontantUnitaire> {
    l.montant.par_heure(l.heures_annexes).map(socle::grandeurs::au_centieme_au_pair)
}

/// Les jours de la semaine de 5 et de 6 jours d'un artiste de la 3097, titre III.
const CINQ_JOURS: NonNul<Jours> = Jours::non_nuls(std::num::NonZeroU32::new(5).expect("cinq n'est pas nul"));
const SIX_JOURS: NonNul<Jours> = Jours::non_nuls(std::num::NonZeroU32::new(6).expect("six n'est pas nul"));



/// La duree du contrat en jours calendaires, bornes comprises.
fn jours_du_contrat(eng: &Engagement) -> Option<Duree<EnJours>> {
    eng.contrat().fermee().map(|c| c.duree())
}

/// Le dernier jour de la periode payee : celui ou l'anciennete se compte (un CDI n'a pas de fin).
fn jour_de_paie(paie: &Paie) -> R<Jour> {
    Ok(paie.engagement.periode_payee()?.fin())
}

fn premier_jour(paie: &Paie) -> Option<Jour> {
    paie.engagement.dates_travail.iter().min().copied()
}

fn permanent(paie: &Paie) -> R<bool> {
    Ok(paie.engagement.nat()?.mensuelle())
}

// ------------------------------------------------------------------ les planchers

/// La premiere partie du texte d'une grille (`texte`, jusqu'a la premiere virgule).
fn premiere_partie(c: &Convention) -> R<String> {
    let texte = c.texte.as_deref().ok_or_else(|| manque("texte"))?;
    Ok(match texte.split_once(',') {
        Some((tete, _)) => tete,
        None => texte,
    }
    .to_string())
}

/// Ce qui manque a la table livree, nomme par sa cle.
#[track_caller]
fn manque(cle: &str) -> Echec {
    socle::echec::livree(&droit::minima::BASE, cle)
}

/// Les heures du mois a temps plein sur lesquelles les grilles mensuelles de la convention `idcc` se ramenent a l'heure
/// (`heures_mensuelles` de la table livree).
fn heures_mensuelles(c: &Convention, idcc: &str) -> R<Heures> {
    c.heures_mensuelles.ok_or_else(|| manque(&format!("{}.heures_mensuelles", idcc)))
}

/// Les donnees d'une ligne et de la paie qu'un plancher lit.
struct Cx<'a> {
    ctx: &'a Contexte,
    t: &'a Table,
    idcc: &'a Idcc,
    /// La grille de la convention qui lie la compagnie au premier jour travaille (`droit::minima::grille_au`), et le
    /// jour depuis lequel elle la lie quand c'est celle d'un accord qui suit la grille de la convention.
    grille: &'a Convention,
    lie_depuis: Option<Jour>,
    /// La cle des cases du metier de la fiche, que la grille trouvee donne.
    par_la_grille: droit::minima::ParLaGrille,
    m: &'a emplois::Metier,
    /// Ce que la table releve de la convention pour ce metier (`metiers`), quand elle en releve : ses minimums se lisent
    /// alors la seulement, dans l'annexe de la fiche Entreprise, ou dans toutes celles qui le nomment quand elle ne dit
    /// pas la sienne (`minimum_releve`), comme l'aide de la ligne les dit.
    releve: Option<&'a droit::minima::MetierDansLaConvention>,
    fiche: &'a droit::fiche::SalarieDuContrat,
    paie: &'a Paie,
    ent: &'a droit::fiche::ChampsEntreprise,
    annexe: Option<AnnexeConvention>,
    /// L'organisation patronale de la compagnie, reconnue par le bareme (`Contexte::organisation_reconnue`) : sa cle.
    organisation: Option<droit::forme_bareme::OrganisationPatronale>,
    /// Les representations du salarie dans le mois, toutes ses cartes comprises (`compte_du_salarie`) : ce qu'un palier
    /// de grille compte.
    nb_cachets: Cachets,
    /// Ses representations du mois et ses journees de repetition du spectacle de la paie dans le mois : ce que comptent
    /// les paliers d'un minimum releve.
    compte: droit::minima::CompteDuMois,
    /// Le mois de la paie : le jour du tarif d'une ligne sans dates (`crate::jour_du_tarif`).
    mois: socle::mois::Mois,
}

impl<'a> Cx<'a> {
    /// LES CASES DE LA FICHE DU SALARIE qu'une condition de grille lit (`droit::minima::SiSalarie`) : celles du metier,
    /// par la cle de la grille ; celles de la piece d'un permanent (le forfait en jours) ne se lisent que pour un contrat
    /// paye au mois ; pour un autre, elles ne disent rien.
    fn condition_du_salarie(&self, si: &droit::minima::SiSalarie) -> R<bool> {
        let au = self.paie.engagement.nat()?.au_mois();
        Ok(si.remplie(self.fiche.metier.ouvrir(&self.par_la_grille), au.as_ref().map(|au| self.fiche.permanent.ouvrir(au))))
    }

    /// Les lignes de minima du metier dans la 3090, annexe par annexe (hors catalogue : aucune).
    fn refs(&self) -> &'a BTreeMap<AnnexeConvention, CleDeGrille> {
        static AUCUNE: BTreeMap<AnnexeConvention, CleDeGrille> = BTreeMap::new();
        match self.m.au_catalogue().and_then(|f| f.minima.ccn_3090.as_ref()) {
            Some(lignes) => lignes,
            None => &AUCUNE,
        }
    }

    /// La ligne de minima du metier dans une convention qui n'en a qu'une (1285, 2642, 3097), ou rien.
    fn ligne_de_minima(&self, idcc: &Idcc) -> Option<&'a CleDeGrille> {
        self.m.au_catalogue().and_then(|f| f.minima.ligne(idcc))
    }

    /// Le statut du metier, artiste ou technicien.
    fn statut(&self) -> Statut {
        self.m.statut()
    }

    /// La convention 3090 de la table.
    fn c3090(&self) -> R<&'a Convention> {
        self.t.convention(&IDCC_3090).ok_or_else(|| manque("3090"))
    }

    /// L'annexe `a` de la 3090, que la table doit porter.
    fn annexe_3090(&self, a: &AnnexeConvention) -> R<&'a droit::minima::Annexe> {
        self.c3090()?.annexes.as_ref().and_then(|m| m.get(a)).ok_or_else(|| manque(&format!("3090.annexes.{}", a)))
    }

    /// Les annexes de la 3090 ou ce metier a une ligne, restreintes a celle de
    /// l'entreprise quand elle est connue.
    fn annexes_candidates(&self) -> R<Vec<AnnexeConvention>> {
        let refs = self.refs();
        if let Some(a) = &self.annexe {
            if refs.contains_key(a) {
                return Ok(vec![*a]);
            }
            if self.c3090()?.annexes.as_ref().is_some_and(|m| m.contains_key(a)) {
                return Ok(vec![]);
            }
        }
        Ok(refs.keys().copied().collect())
    }

    /// Les annexes candidates, ou a defaut celle de l'entreprise si la table la connait.
    fn annexes_ou_la_sienne(&self) -> R<Vec<AnnexeConvention>> {
        let c = self.annexes_candidates()?;
        if !c.is_empty() {
            return Ok(c);
        }
        let annexes = &self.c3090()?.annexes;
        Ok(self.annexe.iter().filter(|a| annexes.as_ref().is_some_and(|m| m.contains_key(*a))).copied().collect())
    }

    /// LE MINIMUM QUE LA CONVENTION RELEVE POUR LA LIGNE `l` d'un metier qu'elle releve (`releve`), le meme que l'aide de
    /// la ligne dit (`droit::minima::RubriqueDeLAnnexe::minimum_pour`) : dans l'annexe de la compagnie, ou le plus bas des
    /// annexes qui nomment le metier quand elle ne dit pas la sienne, pour les representations du salarie dans le mois.
    /// Une rubrique que la convention ne prevoit pas pour lui, ou aucun minimum pour ces representations : rien.
    /// Le tarif d'une rubrique sans minimums (le repas, la nuitee) se lit au jour `jour` ; sans jour, il ne se compare
    /// pas. `quoi` cite le texte qui fixe le minimum (`RubriqueDeLAnnexe::texte`).
    fn minimum_releve(&self, releve: &droit::minima::MetierDansLaConvention, l: &LigneBrut, jour: Option<&Jour>) -> R<Option<Minimum>> {
        // Ce que le minimum compare : le prix d'une unite de la ligne. Une ligne sans quantite (au montant) n'a pas
        // d'unite a comparer.
        let par = match l.paiement.quantite() {
            Some(QuantiteDeLigne::Cachets(_)) => Par::Cachet,
            Some(QuantiteDeLigne::Services(_)) => Par::Service,
            Some(QuantiteDeLigne::Heures(_)) => Par::Heure,
            Some(QuantiteDeLigne::Unites(_) | QuantiteDeLigne::Jours(_) | QuantiteDeLigne::Semaines(_)) => Par::Unite,
            Some(QuantiteDeLigne::PartDuMois(_)) | None => return Ok(None),
        };
        let c = self.t.convention(self.idcc).ok_or_else(|| manque(&self.idcc.to_string()))?;
        let mut trouves = Vec::new();
        for a in releve.annexes_de(self.annexe) {
            let Some(r) = a.rubrique(&l.code) else { continue };
            if let Some((montant, quoi)) = minimum_de_la_rubrique(self.ctx, c, r, Some(&self.compte), jour)?? {
                trouves.push((a.annexe, r, montant, quoi));
            }
        }
        let Some((annexe, rubrique, montant, quoi)) = trouves.into_iter().min_by(|x, y| x.2.cmp(&y.2)) else { return Ok(None) };
        Ok(Some(Minimum {
            montant,
            quoi: format!("CCN {}, annexe {}, {} : {} ; {}", self.idcc, annexe, rubrique.nom, quoi, rubrique.texte),
            par,
            service_3090: false,
        }))
    }

    fn plancher_cachet_3090(&self) -> R<Option<Plancher>> {
        let refs = self.refs();
        let mut meilleurs: Vec<(MontantUnitaire, AnnexeConvention, &droit::minima::GrilleDeCachets)> = Vec::new();
        for annexe in self.annexes_candidates()? {
            let ligne = refs.get(&annexe).ok_or_else(|| socle::fichiers::absent(annexe.as_str()))?;
            let grille = self.annexe_3090(&annexe)?.cachets.as_ref().and_then(|c| c.get(ligne)).ok_or_else(|| manque(&format!("3090.annexes.{}.cachets.{}", annexe, ligne)))?;
            if let Some(montant) = palier(&grille.paliers, self.nb_cachets) {
                meilleurs.push((montant, annexe, grille));
            }
        }
        if meilleurs.is_empty() {
            return Ok(None);
        }
        let toutes = meilleurs.len() > 1;
        let mut noms: Vec<String> = meilleurs.iter().map(|x| x.1.to_string()).collect();
        noms.sort();
        let (montant, annexe, grille) = plus_bas(meilleurs, |x| x.0).unwrap();
        let mut quoi = format!("CCN 3090, annexe {}, {}", annexe, grille.libelle);
        if grille.jauge.is_some() {
            quoi += " (plus petite jauge retenue)";
        }
        if self.annexe.is_none() && toutes {
            quoi += &format!(" -- la plus basse des annexes {}, l'entreprise ne disant pas la sienne", noms.join(" et "));
        }
        Ok(plancher(montant, quoi))
    }

    /// Le texte d'ou vient la grille lue, et, pour un accord qui suit la grille de la convention, depuis quand il lie la
    /// compagnie : comme adherente d'une organisation signataire, ou comme toute compagnie de la convention.
    fn texte_de_la_grille(&self) -> R<String> {
        let texte = premiere_partie(self.grille)?;
        let Some(depuis) = self.lie_depuis else { return Ok(texte) };
        let le = depuis.jj_mm_aaaa();
        // L'organisation se dit comme la fiche la nomme ; la cle reconnue ne sert qu'a la comparer aux signataires.
        let adherente = self.organisation.as_ref().filter(|o| signataire(self.grille, Some(o))).and(self.ent.organisation_patronale.dite());
        Ok(match adherente {
            Some(o) => format!("{}, que la compagnie doit depuis le {} comme adhérente de {}", texte, le, o),
            None => format!("{}, dû par toute compagnie depuis le {}", texte, le),
        })
    }

    fn plancher_cachet_1285(&self) -> R<Option<Plancher>> {
        let Some(r) = self.ligne_de_minima(&IDCC_CCNEAC) else {
            return Ok(None);
        };
        let grille = self.grille.cachets.as_ref().and_then(|c| c.get(r)).ok_or_else(|| manque(&format!("1285.cachets.{}", r)))?;
        let Some(montant) = palier(&grille.paliers, self.nb_cachets) else { return Ok(None) };
        Ok(plancher(montant, format!("CCNEAC (1285), {}", grille.libelle)))
    }

    fn plancher_repetition(&self) -> R<Option<Plancher>> {
        if *self.idcc == IDCC_CCNEAC {
            let r = self.grille.repetition.as_ref().ok_or_else(|| manque("1285.repetition"))?;
            if let Some(propre) = self.ligne_de_minima(&IDCC_CCNEAC).and_then(|reference| r.par_categorie.as_ref().and_then(|m| m.get(reference))) {
                return Ok(plancher(propre.service, format!("CCNEAC (1285), {}", propre.libelle)));
            }
            return Ok(plancher(r.service, format!("CCNEAC (1285), {}", r.service_libelle)));
        }
        if *self.idcc != IDCC_3090 {
            return Ok(None);
        }
        // Une heure n'est pas un cachet : seul un taux horaire de repetition se compare.
        let mut candidats = Vec::new();
        for annexe in self.annexes_ou_la_sienne()? {
            if let Some(h) = self.annexe_3090(&annexe)?.repetition.as_ref().and_then(|r| r.heure) {
                candidats.push((h, annexe));
            }
        }
        Ok(plus_bas(candidats, |x| x.0).map(|(montant, annexe)| Plancher {
            montant,
            quoi: format!("CCN 3090, annexe {}, services de répétition (taux horaire)", annexe),
            unite: false,
        }))
    }

    /// L'echelon de la CCNEAC, celui de la fiche (1 a 12) : « Lors de son embauche (ou lorsqu'il est promu dans un nouvel
    /// emploi au sein de l'entreprise) chaque salarié bénéficie d'un échelon qui lui est attribué par l'employeur »
    /// (art. X.4.1, `atelier/reference/sources/kali-1285-titres-ii-iii-x-xi-xii-20260923.md`). Seule la compagnie le
    /// connait : sans lui, le calcul refuse en nommant la case (son type le borne a 1..12, `droit::fiche::EchelonCcneac`).
    fn echelon_ccneac(&self) -> R<(droit::fiche::EchelonCcneac, String)> {
        let Some(e) = self.fiche.metier.ouvrir(&self.par_la_grille).echelon_ccneac.dite() else {
            return Err(socle::echec::cle(
                format!(
                    "La fiche de {} ne dit pas son échelon de la CCNEAC, et le minimum de son emploi en dépend : l'employeur l'attribue, de 1 à 12 (art. X.4.1). Le dire sur sa fiche (« Échelon (CCNEAC) »).",
                    crate::qui_de(self.fiche)?
                ),
                "echelon_ccneac",
            ));
        };
        Ok((*e, format!("échelon {} de la fiche", e)))
    }

    /// Le taux horaire minimum d'un emploi autre qu'artistique de la CCNEAC.
    fn plancher_horaire_1285(&self) -> R<Option<Plancher>> {
        let Some(c1285) = self.m.au_catalogue().and_then(|f| f.classification_1285.as_ref()) else { return Ok(None) };
        let Some(groupe) = c1285.groupe else { return Ok(None) };
        let Some(grille) = self.grille.emplois_autres_qu_artistiques.as_ref() else { return Ok(None) };
        // Le groupe que le catalogue des metiers ecrit en nombre est la cle de sa grille, ecrite en texte.
        let Some(echelons) = grille.groupes.get(&CleDeGrille::lire(&groupe.to_string())?) else { return Ok(None) };
        let (echelon, d_ou) = self.echelon_ccneac()?;
        let mensuel = *echelon
            .ligne(echelons)
            .ok_or_else(|| refus(socle::fichiers::trop_courte(&format!("l'échelon {} du groupe {}", echelon, groupe))))?;
        Ok(plancher(
            horaire_du_mensuel(mensuel, grille.heures_mensuelles, "1285.emplois_autres_qu_artistiques.heures_mensuelles")?,
            format!(
                "CCNEAC (1285), groupe {} ({}), {} : {} pour {}, ramenés à l'heure",
                groupe,
                c1285.emploi_xi3.as_str(),
                d_ou,
                euros(mensuel),
                socle::texte::heures_et_minutes(grille.heures_mensuelles)
            ),
        ))
    }

    /// La fonction d'un metier dans la grille de la 2642 ou de la 3097 : celle de
    /// la fiche quand la grille la connait, sinon celle du catalogue.
    fn fonction(&self, idcc: &Idcc, connue: impl Fn(&CleDeGrille) -> bool) -> R<Option<CleDeGrille>> {
        if let Some(p) = self.fiche.classement_conventionnel.portee().map(str::trim).filter(|p| !p.is_empty()) {
            let propre = CleDeGrille::lire(p)?;
            if connue(&propre) {
                return Ok(Some(propre));
            }
        }
        let Some(f) = self.m.au_catalogue() else { return Ok(None) };
        let du_catalogue = if *idcc == IDCC_2642 {
            f.classification_2642.as_ref().map(|c| &c.fonction)
        } else if *idcc == IDCC_3097 {
            f.classification_3097.as_ref().map(|c| &c.fonction)
        } else {
            None
        };
        Ok(du_catalogue.cloned())
    }

    fn plancher_2642(&self) -> R<Option<Plancher>> {
        let c = self.t.convention(&IDCC_2642).ok_or_else(|| manque("2642"))?;
        let (cddu, permanents) = (c.cddu_semaine_35h.as_ref(), c.permanents_mensuel_35h.as_ref());
        let Some(fonction) = self.fonction(&IDCC_2642, |f| cddu.is_some_and(|m| m.contains_key(f)) || permanents.is_some_and(|m| m.contains_key(f)))? else { return Ok(None) };
        let heures_du_mois = heures_mensuelles(c, "2642")?;
        let cle = "2642.heures_mensuelles";
        if permanent(self.paie)? {
            let Some(&m) = permanents.and_then(|m| m.get(&fonction)) else { return Ok(None) };
            return Ok(plancher(
                horaire_du_mensuel(m, heures_du_mois, cle)?,
                format!(
                    "CCN 2642, {} en CDI ou CDD de droit commun : {} par mois pour 35 h, ramenés à l'heure sur {}",
                    fonction,
                    euros(m),
                    socle::texte::heures(heures_du_mois)
                ),
            ));
        }
        let Some(presents) = cddu.and_then(|m| m.get(&fonction)).map(|f| f.genres()).filter(|p| !p.is_empty()) else {
            return Ok(None);
        };
        let genre = self.paie.spectacle.as_ref().and_then(|s| s.champs.genre_audiovisuel).map(|g| g.as_str());
        let (semaine, dit) = if let Some((g, s)) = presents.iter().find(|(g, _)| genre == Some(*g)) {
            (*s, format!("programme de {}", g))
        } else {
            let (g, s) = plus_bas(presents, |x| x.1).unwrap();
            (s, format!("genre {}, le plus bas des genres de cette fonction -- la fiche du spectacle ne dit pas le sien (`genre_audiovisuel`)", g))
        };
        let jours = jours_du_contrat(&self.paie.engagement);
        // IV.2.1 : la journee de 7 h d'un contrat de 4 jours ou moins vaut la semaine / 4,5 (31,5 h) ; un mois, la
        // semaine x 3,8.
        let (semaine_de_4_jours_et_demi, semaine_de_35_h, semaines_du_mois) = (HeuresParUnite::dixiemes(315), HeuresParUnite::fixes(35), Coefficient::dixiemes(38));
        let (h, regle) = match jours {
            Some(j) if j <= Duree::jours(4) => (par_heure(semaine, semaine_de_4_jours_et_demi, cle)?, "contrat de 4 jours ou moins : la semaine / 4,5 par journée de 7 h".to_string()),
            Some(j) if j >= Duree::jours(89) => {
                // Pas moins de 130 % du SMIC horaire : le mensuel ramene a l'heure, ou 130 % du SMIC, le plus haut.
                let horaire = horaire_du_mensuel(semaine * semaines_du_mois, heures_du_mois, cle)?;
                let smic = self.paie.smic * Coefficient::dixiemes(13);
                (
                    if smic > horaire { smic } else { horaire },
                    format!("contrat de 3 mois ou plus : la semaine x 3,8 par mois de {}, pas moins de 130 % du SMIC", socle::texte::heures(heures_du_mois)),
                )
            }
            None => (horaire_du_mensuel(semaine * semaines_du_mois, heures_du_mois, cle)?, "durée du contrat inconnue : la base mensuelle, la plus basse".to_string()),
            Some(_) => (par_heure(semaine, semaine_de_35_h, cle)?, "la semaine de 35 h".to_string()),
        };
        Ok(plancher(
            h.au_centime_vers_zero(),
            format!(
                "CCN 2642, {} en CDDU, {} : {} la semaine de 35 h ; {} (IV.2.1)",
                fonction,
                dit,
                euros(semaine),
                regle
            ),
        ))
    }

    fn plancher_3097(&self, ligne: &LigneBrut) -> R<Option<Plancher>> {
        let c = self.t.convention(&IDCC_3097).ok_or_else(|| manque("3097"))?;
        let spec = self.paie.spectacle.as_ref();
        let statut = self.statut();
        let c3097 = self.m.au_catalogue().and_then(|f| f.classification_3097.as_ref());
        let a_fonction = c3097.is_some();
        let heures = !ligne.heures_annexes.est_nul();
        if (statut == Statut::Technicien || a_fonction) && (horaire(&ligne.code) || mensuel(&ligne.code)) && heures {
            if permanent(self.paie)? {
                let emploi = c3097.and_then(|c| c.titre_iv.as_ref());
                let pm = c.permanents_mensuel.as_ref().ok_or_else(|| manque("3097.permanents_mensuel"))?;
                let Some((emploi, niveau)) = emploi.and_then(|e| pm.emplois_reperes.get(e).map(|n| (e, n))) else {
                    return Ok(None);
                };
                let mensuel = *pm.niveaux.get(niveau).ok_or_else(|| manque(&format!("3097.permanents_mensuel.niveaux.{}", niveau)))?;
                let heures_du_mois = heures_mensuelles(c, "3097")?;
                return Ok(plancher(
                    horaire_du_mensuel(mensuel, heures_du_mois, "3097.heures_mensuelles")?,
                    format!(
                        "CCN 3097, titre IV, {} ({}) : {} par mois, salaire de base sans les compléments, ramené à l'heure sur {}",
                        emploi,
                        niveau.as_str().replace('_', " "),
                        euros(mensuel),
                        socle::texte::heures(heures_du_mois)
                    ),
                ));
            }
            let techniciens = c.techniciens_semaine_39h.as_ref();
            let Some(fonction) = self.fonction(&IDCC_3097, |f| techniciens.is_some_and(|m| m.contains_key(f)))? else { return Ok(None) };
            let Some(&semaine) = techniciens.and_then(|m| m.get(&fonction)) else { return Ok(None) };
            let mut semaine = semaine;
            let debut = self.paie.engagement.contrat().debut().iso();
            if debut.as_str() < "2026-05-01" {
                if let Some(&a) = c.avant_2026_05.as_ref().and_then(|a| a.montants.get(&fonction)) {
                    semaine = a;
                }
            }
            let mut dit = format!("{} la semaine de 39 h (annexe I du titre II)", euros(semaine));
            if spec.is_some_and(|s| s.champs.derogation_annexe_iii_3097 == Some(true)) {
                let a = c.annexe_iii.as_ref().ok_or_else(|| manque("3097.annexe_iii"))?;
                if semaine > a.socle {
                    semaine = a.socle + (semaine - a.socle).fois_taux(a.part_au_dela);
                }
                dit = format!("film sous dérogation de l'annexe III : {} la semaine de 39 h", euros(semaine.au_centime_vers_zero()));
            }
            let heures = c.heures_payees_de_la_semaine.ok_or_else(|| manque("3097.heures_payees_de_la_semaine"))?;
            let h = par_heure(semaine, heures, "3097.heures_payees_de_la_semaine")?.au_centime_vers_zero();
            return Ok(plancher(h, format!("CCN 3097, {} : {}, soit 40 h au taux de base (35 h + 4 h à 125 %)", fonction, dit)));
        }
        if statut == Statut::Artiste && cachet(&ligne.code) {
            let Some(reference) = self.ligne_de_minima(&IDCC_3097) else {
                return Ok(None);
            };
            use droit::fiche::FormatCinema;
            let fmt = spec.and_then(|s| s.champs.format_cinema);
            let (grille, quoi) = if *reference == droit::minima::ACTEUR {
                let long = fmt == Some(FormatCinema::Long);
                let cl = if long { "long" } else { "court" };
                let sous = if fmt.is_some() {
                    String::new()
                } else {
                    " (le plus bas : la fiche du spectacle ne dit pas le format, `format_cinema`)".into()
                };
                let artistes = c.artistes.as_ref().ok_or_else(|| manque("3097.artistes"))?;
                (if long { &artistes.long } else { &artistes.court }, format!("artiste-interprète, {}-métrage{}", cl, sous))
            } else {
                let complement = c.complement.as_ref().ok_or_else(|| manque("3097.complement"))?;
                let Some(role) = complement.du_role(reference).filter(|_| fmt == Some(FormatCinema::Long)) else {
                    return Ok(None);
                };
                (role, format!("acteur de complément ({}), long-métrage", reference.as_str().replace('_', " ")))
            };
            let (montant, regle) = if self.nb_cachets >= Cachets::fixes(5) {
                let s5 = grille.semaine_5j.par_jour(CINQ_JOURS);
                let s6 = grille.semaine_6j.par_jour(SIX_JOURS);
                ((if s6 < s5 { s6 } else { s5 }).au_centime_vers_zero(), "engagement à la semaine, rapporté au cachet")
            } else {
                (grille.journee, "engagement à la journée")
            };
            return Ok(plancher(montant, format!("CCN 3097, titre III, {}, {}", quoi, regle)));
        }
        Ok(None)
    }

    fn a_grilles(&self) -> bool {
        self.grille.grilles.as_ref().is_some_and(|g| !g.is_empty())
    }

    fn conditions(&self, c: Conditions) -> R<bool> {
        if let Some(cats) = c.categories {
            let ref_ = self.ligne_de_minima(self.idcc);
            if !cats.iter().any(|x| Some(x) == ref_) {
                return Ok(false);
            }
        }
        if let Some(codes) = c.codes {
            if !codes.iter().any(|x| *x == self.m.code) {
                return Ok(false);
            }
        }
        // Les conditions nomment les cases du spectacle, de la fiche entreprise et de celle du salarie.
        // Une case qui ne dit rien ne remplit aucune condition.
        if c.si_spectacle.is_some_and(|si| !si.remplie(self.paie.spectacle.as_ref().map(|s| &s.champs))) {
            return Ok(false);
        }
        if c.si_entreprise.is_some_and(|si| !si.remplie(self.ent)) {
            return Ok(false);
        }
        if let Some(si) = c.si_salarie {
            if !self.condition_du_salarie(si)? {
                return Ok(false);
            }
        }
        // Un contrat dont la duree ne se compte pas n'est pas d'une duree au plus `max`.
        if let Some(max) = c.duree_contrat_max_jours {
            if !jours_du_contrat(&self.paie.engagement).is_some_and(|j| j <= max) {
                return Ok(false);
            }
        }
        // L'anciennete, en dernier : elle ne se demande que si tout le reste vise la ligne. Seule la compagnie sait depuis
        // quand ; sans la case, le calcul refuse en la nommant.
        if let Some(a) = c.anciennete {
            let Some(depuis) = a.champ.dans(self.fiche.metier.ouvrir(&self.par_la_grille)) else {
                return Err(socle::echec::cle(
                    format!(
                        "La fiche de {} ne dit pas la date d'où se compte son ancienneté, et un minimum de la convention en dépend : il change après {} ans. La dire sur sa fiche.",
                        crate::qui_de(self.fiche)?,
                        a.ans.ans_revolus_dits()
                    ),
                    a.champ.cle().nom(),
                ));
            };
            if socle::date::Anciennete::revolue(&depuis, &jour_de_paie(self.paie)?) < a.ans {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// Les grilles de cette convention qui visent cette ligne.
    fn grilles_de(&self, ligne: &LigneBrut, grilles: &'a [Grille]) -> R<Vec<&'a Grille>> {
        let population = self.paie.engagement.nat()?.paie;
        let statut = self.statut();
        let est_cachet = cachet(&ligne.code);
        let heures = !ligne.heures_annexes.est_nul();
        let mut out: Vec<&'a Grille> = Vec::new();
        for gr in grilles {
            // Une grille qui ne dit pas sa population ou son statut les vise tous.
            if !gr.population.is_none_or(|pop| pop == population) {
                continue;
            }
            if !gr.statut.is_none_or(|st| st == statut) {
                continue;
            }
            if est_cachet != (gr.unite == Unite::Cachet) {
                continue;
            }
            if !est_cachet {
                if a_l_heure(gr) {
                    if !(heures && (horaire(&ligne.code) || mensuel(&ligne.code))) {
                        continue;
                    }
                } else if ligne_de_l_unite(gr.unite).as_ref() != Some(&ligne.code) {
                    continue;
                }
            }
            if !self.conditions(gr.conditions())? {
                continue;
            }
            out.push(gr);
        }
        // Une grille en remplace une autre (`remplace`) quand elle s'applique.
        let remplacees: BTreeSet<&str> = out.iter().flat_map(|gr| gr.remplace.iter().flatten().map(String::as_str)).collect();
        Ok(out.into_iter().filter(|gr| !remplacees.contains(gr.nom.as_str())).collect())
    }

    /// Les lignes d'une grille, majorations comprises, et ce qui les a majorees.
    fn valeurs(&self, gr: &Grille) -> R<(Vec<(String, MontantUnitaire)>, Vec<String>)> {
        let mut valeurs: Vec<(String, MontantUnitaire)> = gr.valeurs.clone();
        // Dans un meme groupe, seule la derniere majoration qui s'applique compte.
        // Le groupe d'une majoration : celui qu'elle dit ; sans groupe, elle est seule dans le sien, nommee par son nom.
        #[derive(PartialEq)]
        enum Groupe<'g> {
            Dit(&'g CleDeGrille),
            Seule(&'g str),
        }
        let mut retenues: Vec<(Groupe, &droit::minima::Majoration)> = Vec::new();
        for maj in gr.majorations.iter().flatten() {
            if self.conditions(maj.conditions())? {
                let groupe = match &maj.groupe {
                    Some(g) => Groupe::Dit(g),
                    None => Groupe::Seule(&maj.nom),
                };
                match retenues.iter_mut().find(|r| r.0 == groupe) {
                    Some(r) => r.1 = maj,
                    None => retenues.push((groupe, maj)),
                }
            }
        }
        for (_, maj) in &retenues {
            for (k, plus) in &maj.par_cle {
                if let Some(v) = valeurs.iter_mut().find(|v| &v.0 == k) {
                    v.1 += *plus;
                }
            }
        }
        let mut noms = Vec::new();
        for (_, maj) in &retenues {
            noms.push(maj.nom.clone());
        }
        Ok((valeurs, noms))
    }

    /// Le plancher d'une ligne dans une convention a grilles : le montant du
    /// cachet, un taux horaire (la ligne de grille sur les heures qu'elle
    /// couvre, au centime inferieur), ou le montant d'une unite.
    fn plancher_grilles(&self, ligne: &LigneBrut, grilles: Option<&'a [Grille]>) -> R<Option<Plancher>> {
        let Some(grilles) = grilles else { return Ok(None) };
        let mut grilles = self.grilles_de(ligne, grilles)?;
        if grilles.is_empty() {
            return Ok(None);
        }
        let idcc = self.idcc;
        // Le classement de la fiche, sinon celui que le catalogue donne au metier dans cette convention.
        let classement: Option<String> = match self.fiche.classement_conventionnel.portee().map(str::trim).filter(|c| !c.is_empty()) {
            Some(c) => Some(c.to_string()),
            None => self.m.au_catalogue().and_then(|f| f.classement.as_ref()).and_then(|c| c.get(idcc)).cloned(),
        };
        // Une grille a l'unite prime : elle prix la ligne telle qu'elle est payee.
        let unitaires: Vec<&Grille> = grilles.iter().copied().filter(|gr| gr.unite != Unite::Cachet && !a_l_heure(gr)).collect();
        if !unitaires.is_empty() {
            grilles = unitaires;
        }
        // Un classement connu d'une grille ne se noie pas dans les autres.
        let connues: Vec<&Grille> =
            grilles.iter().copied().filter(|gr| classement.as_ref().is_some_and(|c| gr.valeurs.iter().any(|(k, _)| k == c))).collect();
        let cherchees = if connues.is_empty() { grilles } else { connues };
        let mut trouves: Vec<Plancher> = Vec::new();
        for gr in cherchees {
            let (valeurs, majorees) = self.valeurs(gr)?;
            if valeurs.is_empty() {
                continue;
            }
            let (k, mut dit) = match classement.as_ref().filter(|c| valeurs.iter().any(|v| v.0 == **c)) {
                Some(c) => (c.clone(), c.clone()),
                None => {
                    let k = plus_bas(valeurs.iter().collect(), |v| v.1).unwrap().0.clone();
                    let dit = match &classement {
                        Some(c) => format!("{}, le plus bas de la grille ({} n'y est pas)", k, repr_texte(c)),
                        None => format!("{}, le plus bas de la grille (la fiche ne dit pas le classement, `classement_conventionnel`)", k),
                    };
                    (k, dit)
                }
            };
            if !majorees.is_empty() {
                dit += &format!(" ; {}", majorees.join(", "));
            }
            let mut montant = valeurs.iter().find(|v| v.0 == k).unwrap().1;
            if let Some(ab) = gr.abattement_max.filter(|a| !a.est_nul()) {
                montant = montant.fois_taux(Taux::CENT_POUR_CENT - ab).au_centime_vers_zero();
                let ab_txt = socle::texte::a_virgule(ab);
                let pourquoi = match gr.abattement_motif.as_deref() {
                    Some(m) => m,
                    None => "ensemble",
                };
                dit += &format!(" ; abattu de {} % au plus ({})", ab_txt, pourquoi);
            }
            let nom = &gr.nom;
            let unite = gr.unite;
            if unite == Unite::Cachet {
                trouves.push(Plancher {
                    montant,
                    quoi: format!("CCN {}, {}, {} : {} le cachet", idcc, nom, dit, euros(montant)),
                    unite: false,
                });
            } else if !a_l_heure(gr) {
                let par = match unite {
                    Unite::Mois => "par mois",
                    Unite::Semaine => "la semaine",
                    Unite::Jour => "la journée",
                    autre => return Err(socle::refus!("La grille {} paie à l'unité « {} », que le calcul du minimum ne sait pas lire sans ses heures.", nom, autre)),
                };
                trouves.push(Plancher {
                    montant,
                    quoi: format!("CCN {}, {}, {} : {} {}", idcc, nom, dit, euros(montant), par),
                    unite: true,
                });
            } else {
                // Une grille au mois se ramene a l'heure comme tout mensuel ; une autre unite, sur ses heures.
                let (mut h, heures) = match unite {
                    Unite::Mois => {
                        let heures = gr.heures_du_mois.ok_or_else(|| manque("heures_du_mois"))?;
                        (horaire_du_mensuel(montant, heures, "heures_du_mois")?, virgule(socle::grandeurs::au_centieme_au_pair(heures)))
                    }
                    _ => {
                        let heures = gr.heures_par_unite.ok_or_else(|| manque("heures_par_unite"))?;
                        (par_heure(montant, heures, "heures_par_unite")?.au_centime_vers_zero(), virgule(socle::grandeurs::au_centieme_au_pair(heures)))
                    }
                };
                if let Some(facteur) = gr.facteur.filter(|f| !f.est_nul()) {
                    // Un taux horaire qui ne vaut pas pour toutes les heures : le plus bas taux effectif.
                    h = (h * facteur).au_centime_vers_zero();
                    let motif = match gr.facteur_motif.as_deref().filter(|m| !m.is_empty()) {
                        Some(m) => m,
                        None => "taux effectif le plus bas",
                    };
                    dit += &format!(" ; {}", motif);
                }
                let par = match unite {
                    Unite::Mois => "par mois",
                    Unite::Semaine => "la semaine",
                    Unite::Jour => "la journée",
                    Unite::Heure => "de l'heure",
                    autre => return Err(socle::refus!("La grille {} paie à l'unité « {} », que le calcul du minimum ne ramène pas à l'heure.", nom, autre)),
                };
                trouves.push(Plancher {
                    montant: h,
                    quoi: format!("CCN {}, {}, {} : {} {}, pour {} h, ramené à l'heure", idcc, nom, dit, euros(montant), par, heures),
                    unite: false,
                });
            }
        }
        Ok(plus_bas(trouves, |p| p.montant))
    }

    /// L'echelon de la grille administrative de la 3090 : « Échelon 1 = Salariés présents dans l'entreprise et dans la
    /// fonction depuis moins de 5 ans. Échelon 2 = [...] depuis plus de 5 ans », puis plus de 10, 15 et 20 ans (avenant
    /// du 21/07/2025, clauses communes, KALIARTI000053721751,
    /// `atelier/reference/sources/kali-3090-avenant-2025-administratifs-anciennete-20260929.md`). « Plus de » : les ans
    /// revolus a la veille du dernier jour paye. Seule la compagnie sait depuis quand (`poste_depuis`) : sans elle, le
    /// calcul refuse en nommant la case.
    fn echelon_3090(&self) -> R<(usize, String)> {
        let Some(depuis) = self.fiche.metier.ouvrir(&self.par_la_grille).poste_depuis.dite() else {
            return Err(socle::echec::cle(
                format!(
                    "La fiche de {} ne dit pas depuis quand ce poste est le sien, et le minimum de la grille administrative de la 3090 en dépend : un échelon de plus après 5, 10, 15 et 20 ans dans l'entreprise et la fonction. Le dire sur sa fiche (« Dans ce poste depuis »).",
                    crate::qui_de(self.fiche)?
                ),
                "poste_depuis",
            ));
        };
        let veille = jour_de_paie(self.paie)?.avant(Duree::jours(1))?;
        // Un echelon de plus par periode entiere de cinq ans revolus, au plus le cinquieme ; aucun avant la premiere.
        let periodes = socle::date::Anciennete::revolue(depuis, &veille).au_dela_de(socle::date::Anciennete::ZERO).fois_entieres(socle::date::Anciennete::ans(5))?;
        let e = (periodes + 1).min(5) as usize;
        Ok((e, format!("échelon {}, dans la fonction depuis le {}", e, depuis.jj_mm_aaaa())))
    }

    /// Le taux horaire minimum d'un technicien, par son niveau 3090 ou son
    /// groupe CCNEAC. `mensuel` : la ligne est un salaire mensuel de permanent.
    fn plancher_horaire(&self, mensuel: bool) -> R<Option<Plancher>> {
        if *self.idcc == IDCC_CCNEAC {
            return self.plancher_horaire_1285();
        }
        if *self.idcc != IDCC_3090 {
            return Ok(None);
        }
        let Some(classement) = self.m.classification_3090() else {
            return Ok(None);
        };
        let niveau = classement.niveau.clone();
        let t3090 = self.c3090()?;
        let communes_cl = t3090.clauses_communes.as_ref().ok_or_else(|| manque("3090.clauses_communes"))?;
        if classement.grille == droit::minima::ADMINISTRATIF {
            // Grille mensuelle pour un temps plein, ramenee a l'heure sur 151,67 h.
            let Some(valeurs) = communes_cl.administratifs_mensuel_echelons.du_niveau(&niveau) else { return Ok(None) };
            if valeurs.is_empty() {
                return Err(refus(socle::fichiers::trop_courte(&format!("les échelons du niveau {}", niveau))));
            }
            // Le cadre du groupe 1 n'a qu'une valeur : aucune anciennete a lire.
            let (montant, d_ou) = if valeurs.len() == 1 {
                (valeurs[0], "sans échelon".to_string())
            } else {
                let (echelon, d_ou) = self.echelon_3090()?;
                let montant = *valeurs.get(echelon.min(valeurs.len()) - 1).ok_or_else(|| refus(socle::fichiers::trop_courte(&format!("l'échelon {} du niveau {}", echelon, niveau))))?;
                (montant, d_ou)
            };
            let heures_du_mois = heures_mensuelles(t3090, "3090")?;
            return Ok(plancher(
                horaire_du_mensuel(montant, heures_du_mois, "3090.heures_mensuelles")?,
                format!(
                    "CCN 3090, grille administrative, {}, {} : {} par mois ramenés à l'heure sur {}",
                    niveau.as_str().replace('_', " "),
                    d_ou,
                    euros(montant),
                    socle::texte::heures(heures_du_mois)
                ),
            ));
        }
        let communes = &communes_cl.techniciens;
        let (mut grille, mut ou) = (communes, "clauses communes".to_string());
        if let Some(a) = self.annexe.filter(|a| t3090.annexes.as_ref().is_some_and(|m| m.contains_key(a))) {
            grille = self.annexe_3090(&a)?.techniciens.as_ref().ok_or_else(|| manque(&format!("3090.annexes.{}.techniciens", a)))?;
            ou = format!("annexe {}", a);
            // Un salaire mensuel : le plus bas de la grille des clauses communes et de celle de l'annexe.
            if mensuel {
                if let Some(c) = communes.du_niveau(&niveau) {
                    let en_dessous = grille.du_niveau(&niveau).is_none_or(|x| c < x);
                    if en_dessous {
                        grille = communes;
                        ou = "clauses communes".into();
                    }
                }
            }
        }
        let Some(&montant) = grille.du_niveau(&niveau) else { return Ok(None) };
        let du_mensuel = match mensuel {
            true => format!(" (le mensuel pour {}, ramené à l'heure)", socle::texte::heures(heures_mensuelles(t3090, "3090")?)),
            false => String::new(),
        };
        Ok(plancher(montant, format!("CCN 3090, {}, taux horaire {}{}", ou, niveau.as_str().replace('_', " "), du_mensuel)))
    }

    /// Le plancher d'une ligne, ou rien.
    fn plancher_de(&self, ligne: &LigneBrut) -> R<Option<Plancher>> {
        let statut = self.statut();
        let heures = !ligne.heures_annexes.est_nul();
        let code = &ligne.code;
        if *self.idcc == IDCC_2642 {
            if statut == Statut::Technicien && (horaire(code) || mensuel(code)) && heures {
                if let Some(p) = self.plancher_2642()? {
                    return Ok(Some(p));
                }
            }
            return self.plancher_grilles(ligne, self.grille.grilles_complementaires.as_deref());
        }
        if *self.idcc == IDCC_3097 {
            if let Some(p) = self.plancher_3097(ligne)? {
                return Ok(Some(p));
            }
            return self.plancher_grilles(ligne, self.grille.grilles_complementaires.as_deref());
        }
        if self.a_grilles() {
            return self.plancher_grilles(ligne, self.grille.grilles.as_deref());
        }
        if cachet(code) && statut == Statut::Artiste {
            return if *self.idcc == IDCC_3090 { self.plancher_cachet_3090() } else { self.plancher_cachet_1285() };
        }
        if repetition(code) && statut == Statut::Artiste {
            return self.plancher_repetition();
        }
        if horaire(code) && statut == Statut::Technicien {
            return self.plancher_horaire(false);
        }
        // Le salaire mensuel d'un permanent de la 3090 : sa grille est mensuelle, pour 151,67 h.
        if mensuel(code) && statut == Statut::Technicien && *self.idcc == IDCC_3090 && heures {
            return self.plancher_horaire(true);
        }
        // Les mensuels des artistes de la CCNEAC : par grille, ramenes a l'heure.
        if mensuel(code) && statut == Statut::Artiste && *self.idcc == IDCC_CCNEAC && heures {
            return self.plancher_grilles(ligne, self.grille.grilles_complementaires.as_deref());
        }
        // Un salaire mensuel de la CCNEAC : le minimum de l'echelon pour 151 h 40, ramene a l'heure.
        if mensuel(code) && statut == Statut::Technicien && *self.idcc == IDCC_CCNEAC && heures {
            return self.plancher_horaire_1285();
        }
        Ok(None)
    }

    /// Le minimum d'une ligne « Service de repetition » dans la 3090 :
    /// (montant, d'ou il vient, a l'heure), ou rien. `un_par_jour` : la ligne paie au plus un service par jour, a dates
    /// connues (le service isole).
    fn plancher_service_3090(&self, un_par_jour: bool) -> R<Option<(MontantUnitaire, String, bool)>> {
        let refs = self.refs();
        // (montant, annexe, a l'heure, libelle)
        let mut trouves: Vec<(MontantUnitaire, AnnexeConvention, bool, &str)> = Vec::new();
        for annexe in self.annexes_ou_la_sienne()? {
            let r = self.annexe_3090(&annexe)?.repetition.as_ref();
            let (service_musicien, heure, service_isole) = (r.and_then(|r| r.service_musicien), r.and_then(|r| r.heure), r.and_then(|r| r.service_isole));
            let musicien = chef_d_orchestre_dans(refs, &annexe);
            if let (true, Some(m)) = (musicien, service_musicien) {
                trouves.push((m, annexe, false, "service de répétition d'un musicien"));
            } else if let (false, Some(h)) = (musicien, heure) {
                trouves.push((h, annexe, true, "services de répétition (taux horaire)"));
            } else if let Some(s) = service_isole.filter(|_| un_par_jour) {
                trouves.push((s, annexe, false, "service isolé de répétition"));
            } else {
                return Ok(None); // une annexe candidate sans minimum : on se tait
            }
        }
        if trouves.is_empty() || trouves.iter().any(|x| x.2 != trouves[0].2) {
            return Ok(None);
        }
        let (montant, annexe, heure, lib) = plus_bas(trouves, |x| x.0).unwrap();
        Ok(Some((montant, format!("CCN 3090, annexe {}, {}", annexe, lib), heure)))
    }
}

/// La ligne de minima `refs` de l'annexe `annexe` (la 3090) est-elle celle du chef d'orchestre ? L'avenant du 21/07/2025
/// met le « Service de répétition » de l'annexe 1 sous le tableau des artistes musiciens et de l'orchestre ; le musicien
/// lui-meme est releve (`metiers`), et ne passe pas par ici.
fn chef_d_orchestre_dans(refs: &BTreeMap<AnnexeConvention, CleDeGrille>, annexe: &AnnexeConvention) -> bool {
    refs.get(annexe).is_some_and(|s| s.as_str() == "chef_orchestre")
}

/// Une grille qui se ramene a l'heure : elle dit les heures que sa valeur paie, celles du mois d'une grille au mois,
/// celles de son unite d'une autre.
fn a_l_heure(gr: &Grille) -> bool {
    match gr.unite {
        Unite::Mois => gr.heures_du_mois.is_some_and(|h| !h.est_nul()),
        _ => gr.heures_par_unite.is_some_and(|h| !h.est_nul()),
    }
}

fn ligne_de_l_unite(unite: Unite) -> Option<CodeDeRubrique> {
    match unite {
        Unite::Jour => Some(JOURNEE),
        Unite::Semaine => Some(SEMAINE),
        Unite::Mois => Some(crate::conges::MOIS_PAYE),
        Unite::Cachet | Unite::Heure | Unite::Service | Unite::Forfait | Unite::Pourcentage => None,
    }
}

// ------------------------------------------------------------------ les deux lectures

/// Une lecture, pas un verdict : la phrase renvoie au texte qu'elle nomme pour qu'on verifie. Elle s'affiche : elle le
/// nomme en mots ; l'adresse de la convention (`lien` de la table) va a part (`Avis::convention`). Une ligne payee sous
/// le minimum est peut-etre une erreur : un avertissement, pas une information.
fn a_verifier(t: &Table, idcc: &Idcc, phrase: String) -> Avis {
    Avis {
        info: false,
        texte: format!("{} Nous avons pu passer à côté d'un cas qui change ce minimum : vérifiez-le sur le texte de la convention.", phrase),
        convention: t.convention(idcc).and_then(|c| c.lien.clone()),
    }
}


/// Le contexte d'un plancher pour cette paie (la convention du contrat, le metier de la fiche), passe a `f` ; rien
/// quand la table ne connait pas la convention ou que la fiche ne dit pas de metier connu.
fn avec_cx<T>(ctx: &Contexte, paie: &Paie, f: impl FnOnce(&Cx) -> R<Option<T>>) -> R<Option<T>> {
    // La convention du contrat, comme l'aide de la ligne la lit (`ce_que_fixe_la_convention`) : la meme convention, la
    // meme annexe.
    let mois = jour_de_paie(paie)?.mois_civil();
    let Some((ent, idcc)) = convention_du_contrat(ctx, mois, paie.spectacle.as_ref(), &paie.salarie)? else { return Ok(None) };
    let ent = &ent;
    let tab = table()?;
    let t: &Table = &tab;
    if t.convention(&idcc).is_none() {
        return Ok(None);
    }
    // Un metier que la compagnie a cree n'est pas celui dont il est la copie : il n'a pas de minimum releve, et son code
    // declare (celui de la copie) ne le compare a rien.
    if paie.engagement.metier.as_ref().is_some_and(|m| m.numero_cree().is_some()) {
        return Ok(None);
    }
    let Some(code) = paie.salarie.code_emploi_ft.dite() else { return Ok(None) };
    let Some(m) = emplois::metier(code)? else { return Ok(None) };
    let releve = t.convention(&idcc).and_then(|c| c.metier_releve(&m.code));
    // Les paliers comptent les representations du salarie dans le mois, toutes ses cartes comprises : la paie les porte
    // une fois son mois lu (`charger_donnees`).
    let compte = paie.compte_du_mois.ok_or_else(|| refus("les représentations du mois d'une paie sont lues avant son mois : le signaler au développeur"))?;
    // L'organisation de la fiche, reconnue par le bareme de l'annee du premier jour travaille : sa cle, celle des
    // signataires d'un accord. Sans jour travaille, aucun accord ne lie la compagnie (`grille_au`).
    let jour = premier_jour(paie);
    let organisation = match jour {
        Some(j) => ctx.organisation_reconnue(j.annee(),ent.organisation_patronale.dite())?,
        None => None,
    };
    let Some((grille, lie_depuis, par_la_grille)) = grille_au(t, &idcc, organisation.as_ref(), jour) else { return Ok(None) };
    let cx = Cx {
        ctx,
        t,
        idcc: &idcc,
        grille,
        lie_depuis,
        par_la_grille,
        m: &m,
        releve,
        fiche: &paie.salarie,
        paie,
        ent,
        annexe: ent.annexe_convention.dite().copied(),
        organisation,
        nb_cachets: compte.representations,
        compte,
        mois,
    };
    f(&cx)
}

/// Le minimum d'une ligne de remuneration (`saisie` : la ligne telle que saisie, pour ses dates), ou rien.
fn minimum_dans(cx: &Cx, l: &LigneBrut, saisie: Option<&crate::LignePaie>) -> R<Option<Minimum>> {
    // Un metier que la convention releve ne se compare qu'a ce qu'elle releve, comme son aide le dit.
    if let Some(releve) = cx.releve {
        // Un tarif se lit au jour ou le calcul le pose (`crate::jour_du_tarif`), depuis la ligne saisie : une ligne de
        // paie que rien ne rattache a la sienne (`saisies_de`) n'a pas ce jour, et son tarif ne se compare pas.
        let jour = saisie.map(|s| crate::jour_du_tarif(s.dates(), cx.mois));
        return cx.minimum_releve(releve, l, jour.as_ref());
    }
    let statut = cx.statut();
    // Le service de repetition de la 3090 : un minimum par service ou par heure selon
    // l'annexe, jamais le cachet de la journee.
    if repetition(&l.code) && *cx.idcc == IDCC_3090 && statut == Statut::Artiste {
        let dates: BTreeSet<Jour> = saisie.iter().flat_map(|s| s.dates().iter()).map(|d| d.jour()).collect();
        // Un service de repetition se paie en services (`rubriques-base.json`) : au plus un par date.
        let un_par_jour = match l.paiement.quantite() {
            Some(QuantiteDeLigne::Services(s)) => !dates.is_empty() && s <= Services::comptes(dates.len()),
            _ => false,
        };
        return Ok(cx.plancher_service_3090(un_par_jour)?.map(|(montant, quoi, heure)| Minimum {
            montant,
            quoi,
            par: if heure { Par::Heure } else { Par::Service },
            service_3090: true,
        }));
    }
    let Some(p) = cx.plancher_de(l)? else { return Ok(None) };
    let par = if p.unite {
        Par::Unite
    } else if horaire(&l.code) || mensuel(&l.code) {
        Par::Heure
    } else if cachet(&l.code) {
        Par::Cachet
    } else {
        Par::Service
    };
    Ok(Some(Minimum { montant: p.montant, quoi: p.quoi, par, service_3090: false }))
}

/// Les lignes saisies de cette paie, une par ligne de remuneration ; `Null` quand elles ne se correspondent pas.
pub(crate) fn saisies_de(paie: &Paie) -> Vec<Option<&crate::LignePaie>> {
    let lignes = &paie.remuneration;
    if paie.engagement.lignes.len() == lignes.len() {
        paie.engagement.lignes.iter().map(Some).collect()
    } else {
        vec![None; lignes.len()]
    }
}

/// Le minimum conventionnel de la ligne `i` de la remuneration de cette paie, tel que `avertissements` le compare
/// (les conseils de saisie s'en servent pour ne jamais proposer moins que lui ; `conseils::de_saisie`).
#[cfg(feature = "ecran")]
pub(crate) fn minimum_de_la_ligne(ctx: &Contexte, paie: &Paie, i: usize) -> R<Option<Minimum>> {
    let Some(l) = paie.remuneration.get(i) else { return Ok(None) };
    let saisie = saisies_de(paie)[i];
    avec_cx(ctx, paie, |cx| minimum_dans(cx, l, saisie))
}

/// LE CACHET DE REPETITION de la convention, quand elle en a un pour ce metier : la 3090 fixe un « cachet de
/// repetition pour 1 ou 2 services de repetition dans la meme journee » (annexe 1, 84,00 EUR), un « cachet de base des
/// journees de repetition » (annexe 2, 106,20 EUR), un cachet de repetition « pour un ou deux services de repetitions de
/// quatre heures dans la meme journee » (annexe 4, 94,34 EUR), un « cachet de base par jour » de repetition (annexe 5,
/// 108,03 EUR) -- avenant du 21/07/2025, `atelier/reference/sources/legifrance-3090-avenant-salaires-20250721.md`, lus
/// dans `minima-conventionnels.json` (`annexes.<a>.repetition.cachet`). Rien pour le chef d'orchestre de l'annexe 1 (« Sauf
/// dispositions particulieres prevues pour les artistes musiciens », KALIARTI000053721752) ; rien
/// pour une autre convention (la CCNEAC paie la repetition par service : `kali-1285-x3-remuneration-artistes-20260929.md`).
/// Un metier que la convention releve : le « Cachet de répétition » qu'elle prevoit pour lui (`metiers`), annexe par
/// annexe ; rien quand elle n'en prevoit pas. L'annexe de l'entreprise inconnue : le plus HAUT des cachets possibles,
/// pour qu'un conseil ne propose jamais moins que le minimum de la bonne annexe.
#[cfg(feature = "ecran")]
pub(crate) fn cachet_de_repetition(ctx: &Contexte, paie: &Paie) -> R<Option<Minimum>> {
    avec_cx(ctx, paie, |cx| {
        if *cx.idcc != IDCC_3090 || cx.statut() != Statut::Artiste {
            return Ok(None);
        }
        if let Some(releve) = cx.releve {
            let c = cx.c3090()?;
            let mut le_plus_haut: Option<Minimum> = None;
            for a in releve.annexes_de(cx.annexe) {
                let Some(r) = a.rubrique(&droit::catalogue::CACHET_REPETITION) else { continue };
                let Some((m, montant)) = r.minimum_pour(Some(&cx.compte), c)? else { continue };
                if le_plus_haut.as_ref().is_none_or(|x| montant > x.montant) {
                    le_plus_haut = Some(Minimum { montant, quoi: format!("CCN 3090, annexe {}, {} : {}", a.annexe, r.nom, m.quoi), par: Par::Cachet, service_3090: false });
                }
            }
            return Ok(le_plus_haut);
        }
        let refs = cx.refs();
        let mut trouves: Vec<(MontantUnitaire, AnnexeConvention, String)> = Vec::new();
        for annexe in cx.annexes_ou_la_sienne()? {
            if annexe == AnnexeConvention::A1 && chef_d_orchestre_dans(refs, &annexe) {
                return Ok(None);
            }
            let r = cx.annexe_3090(&annexe)?.repetition.as_ref();
            let Some(c) = r.and_then(|r| r.cachet) else { return Ok(None) };
            trouves.push((c, annexe, r.and_then(|r| r.cachet_libelle.clone()).into_iter().collect()));
        }
        Ok(trouves.into_iter().max_by(|a, b| a.0.cmp(&b.0)).map(|(montant, annexe, libelle)| Minimum {
            montant,
            quoi: format!("CCN 3090, annexe {}, {}", annexe, libelle),
            par: Par::Cachet,
            service_3090: false,
        }))
    })
}

/// Les lignes de cette paie payees sous un minimum conventionnel : une phrase
/// par ligne fautive, qui dit le paye, le minimum, et la grille lue.
pub(crate) fn avertissements(ctx: &Contexte, paie: &Paie) -> R<Vec<Avis>> {
    let avis = avec_cx(ctx, paie, |cx| {
        let t = cx.t;
        let idcc = cx.idcc;
        let qui = crate::qui_de(cx.fiche)?;
        let texte_source = cx.texte_de_la_grille()?;
        let mut avis = Vec::new();
        for (l, saisie) in paie.remuneration.iter().zip(saisies_de(paie)) {
            let Some(p) = minimum_dans(cx, l, saisie)? else { continue };
            // Ce que la ligne paie de ce que le minimum compare : a l'heure, ou le prix de son unite (un cachet, un
            // service, une journee se paient a l'unite). Un repas ou une nuitee dont la part au-dela de la limite s'est
            // detachee (`crate::frais_au_dela`) paie le taux saisi, pas sa part sous la limite.
            let saisi = saisie.and_then(|s| s.marques()).and_then(|m| m.taux_saisi);
            let paye = match p.par {
                Par::Heure => paye_a_l_heure(l),
                Par::Unite | Par::Cachet | Par::Service => saisi.or(l.paiement.taux().par_unite()),
            };
            let Some(paye) = paye else { continue };
            // D'ou vient le minimum : un minimum releve pour le metier cite son texte (`minimum_releve`) ; un autre, le
            // texte de la grille.
            let cite = if cx.releve.is_some() { p.quoi.clone() } else { format!("{} ; {}", p.quoi, texte_source) };
            if p.service_3090 {
                let unite = if p.par == Par::Heure { "l'heure" } else { "le service" };
                if paye < p.montant {
                    avis.push(a_verifier(
                        t,
                        idcc,
                        format!(
                            "{}, {} : {} {}. Notre lecture de la convention donne un minimum conventionnel de {} {} ({}).",
                            qui,
                            l.designation(),
                            euros(paye),
                            unite,
                            euros(p.montant),
                            unite,
                            cite
                        ),
                    ));
                }
                continue;
            }
            let unite = match p.par {
                // Une grille a l'unite : le taux de la ligne contre le montant de la grille.
                Par::Unite => {
                    if l.code == JOURNEE {
                        "la journée"
                    } else if l.code == SEMAINE {
                        "la semaine"
                    } else if l.code == crate::conges::MOIS_PAYE {
                        "le mois"
                    } else {
                        "l'unité"
                    }
                }
                Par::Heure => "l'heure",
                Par::Cachet => "le cachet",
                Par::Service => "le service",
            };
            if paye < p.montant {
                avis.push(a_verifier(
                    t,
                    idcc,
                    format!(
                        "{}, {} : {} {}. Notre lecture de la convention donne un minimum conventionnel de {} ({}).",
                        qui,
                        l.designation(),
                        euros(paye),
                        unite,
                        euros(p.montant),
                        cite
                    ),
                ));
            }
        }
        Ok(Some(avis))
    })?;
    // Sans convention ni metier au catalogue, rien a dire.
    Ok(avis.into_iter().flatten().collect())
}

/// Les lignes de cette paie payees sous le SMIC horaire. Le SMIC est la loi :
/// aucune convention, aucun statut, aucun catalogue de metiers n'entre ici.
/// Les lignes visees portent des heures reellement faites (pas un forfait) ;
/// la comparaison porte sur le total, pas sur un taux reconstitue.
pub(crate) fn sous_le_smic(ctx: &Contexte, paie: &Paie) -> R<Vec<Avis>> {
    let qui = crate::qui_de(&paie.salarie)?;
    let jour = paie.engagement.periode_payee()?.fin();
    let smic = ctx.smic(&jour)?;
    let mut avis = Vec::new();
    for l in &paie.remuneration {
        let heures = l.heures_annexes;
        if heures <= socle::grandeurs::Heures::ZERO {
            continue;
        }
        if rubrique(&ctx.racine, &l.code, &ctx.lue_au)?.heures_forfait.is_some() {
            continue;
        }
        let du = (heures * smic).au_centime();
        let paye = l.montant;
        if paye >= du {
            continue;
        }
        avis.push(Avis {
            info: false,
            convention: None,
            texte: format!(
                "{}, {} : {} pour {} h. Le SMIC est de {} de l'heure au {} : il fallait {}, il manque {}. À corriger avant de déclarer (le SMIC vaut pour tous, art. L. 3231-2).",
                qui,
                l.designation(),
                euros(paye),
                virgule(heures.a_deux_decimales()),
                euros(smic),
                jour.jj_mm_aaaa(),
                euros(du),
                euros(du - paye)
            ),
        });
    }
    Ok(avis)
}

/// LES CASES DE LA FICHE D'UN SALARIE QUE LE MINIMUM DE SON METIER LIT, pour un engagement de metier `code` a `jour` :
/// les memes chemins que `Cx::plancher_de`, lus sans paie. L'echelon de la CCNEAC d'un emploi non artistique classe
/// dans un groupe (`plancher_horaire_1285`, art. X.4.1) ; le poste depuis lequel la grille administrative de la 3090
/// compte ses echelons (`echelon_3090`) ; et chaque case qu'une grille ou une majoration qui vise ce metier nomme
/// (`anciennete`, `si_salarie` : l'artiste stagiaire, l'anciennete du choeur de la CCNEAC, l'experience de la 3241).
/// Ce que la paie seule departage (la population, l'unite de la ligne, les conditions sur le spectacle et
/// l'entreprise) ne retire rien : une case que le calcul peut demander se montre. La fiche du salarie montre ces
/// cases-la, et seulement celles-la (`droit::fiche::Piece::Metier`, `routes::fiches::montres`) ; le calcul ne les lit
/// qu'avec la cle de la grille trouvee (`droit::minima::ParLaGrille`).
pub fn cases_du_metier(ctx: &Contexte, code: &droit::fiche::CodeEmploiFt, jour: &Jour) -> R<BTreeSet<CasePieceSalarie>> {
    let mut lues = BTreeSet::new();
    let ent = ctx.entreprise_au(jour);
    let Some(idcc) = ent.idcc.dite() else { return Ok(lues) };
    let Some(m) = emplois::metier(code)? else { return Ok(lues) };
    let tab = table()?;
    let t: &Table = &tab;
    // L'organisation telle que la fiche l'ecrit (sa cle, `reconnaitre` a l'enregistrement) : montrer les cases d'un metier
    // ne demande aucun bareme ; seul le calcul des minima la reconnait dans celui de l'annee (`avec_cx`).
    let Some((grille, _, _)) = grille_au(t, idcc, ent.organisation_patronale.dite(), Some(*jour)) else { return Ok(lues) };
    let statut = m.statut();
    if *idcc == IDCC_CCNEAC && statut == Statut::Technicien {
        let groupe = m.au_catalogue().and_then(|f| f.classification_1285.as_ref()).and_then(|c| c.groupe).map(|g| CleDeGrille::lire(&g.to_string())).transpose()?;
        if groupe.is_some_and(|g| grille.emplois_autres_qu_artistiques.as_ref().is_some_and(|e| e.groupes.contains_key(&g))) {
            lues.insert(CasePieceSalarie::EchelonCcneac);
        }
    }
    if *idcc == IDCC_3090 && statut == Statut::Technicien {
        let administratif = m.classification_3090().filter(|c| c.grille == droit::minima::ADMINISTRATIF);
        let communes = t.convention(&IDCC_3090).and_then(|c| c.clauses_communes.as_ref());
        if let (Some(c), Some(communes)) = (administratif, communes) {
            if communes.administratifs_mensuel_echelons.du_niveau(&c.niveau).is_some_and(|v| v.len() > 1) {
                lues.insert(CasePieceSalarie::PosteDepuis);
            }
        }
    }
    let ligne = m.au_catalogue().and_then(|f| f.minima.ligne(idcc));
    let vise = |c: &Conditions| {
        c.categories.is_none_or(|cats| cats.iter().any(|x| Some(x) == ligne))
            && c.codes.is_none_or(|codes| codes.iter().any(|x| *x == m.code))
    };
    let nommees = |c: &Conditions, lues: &mut BTreeSet<CasePieceSalarie>| {
        lues.extend(c.anciennete.map(|a| a.champ.cle()));
        lues.extend(c.si_salarie.into_iter().flat_map(|s| s.cases()));
    };
    let grilles = grille.grilles.iter().flatten().chain(grille.grilles_complementaires.iter().flatten());
    for gr in grilles.filter(|gr| gr.statut.is_none_or(|st| st == statut)) {
        let c = gr.conditions();
        if !vise(&c) {
            continue;
        }
        nommees(&c, &mut lues);
        for maj in gr.majorations.iter().flatten() {
            let c = maj.conditions();
            if vise(&c) {
                nommees(&c, &mut lues);
            }
        }
    }
    Ok(lues)
}

// ------------------------------------------------------------ ce que la convention fixe au metier

/// CE QUE LA CONVENTION DE LA COMPAGNIE RELEVE POUR UN METIER, a un jour : sa convention, ce qu'elle releve pour lui,
/// annexe par annexe (`droit::minima::MetierDansLaConvention`), et l'annexe que la fiche Entreprise dit, quand elle la
/// dit (celle qui vient seule dans l'aide, et la seule que l'avertissement lit).
#[derive(Debug, Clone)]
pub struct CeQueFixeAuMetier {
    pub idcc: Idcc,
    /// La table livree, ou la convention dit le montant de chaque minimum (`Convention::montant_du`).
    pub table: std::sync::Arc<Table>,
    pub releve: droit::minima::MetierDansLaConvention,
    pub annexe: Option<AnnexeConvention>,
}

impl CeQueFixeAuMetier {
    /// La convention de la compagnie, dans la table livree.
    pub fn convention(&self) -> R<&Convention> {
        self.table.convention(&self.idcc).ok_or_else(|| manque(&self.idcc.to_string()))
    }
}

/// LA CONVENTION QUI LIE UN CONTRAT DU MOIS `mois` : la fiche Entreprise au premier jour du mois, et la convention de la
/// compagnie, ou celle que le spectacle `spectacle` impose a son salarie `salarie` (`idcc_du_contrat` : une emission de
/// television). Le seul chemin de l'aide d'une ligne et de l'avertissement de minimum. Une compagnie sans convention :
/// rien.
pub fn convention_du_contrat(ctx: &Contexte, mois: socle::mois::Mois, spectacle: Option<&droit::fiche::Spectacle>, salarie: &droit::fiche::ChampsSalarie) -> R<Option<(droit::fiche::ChampsEntreprise, Idcc)>> {
    let ent = ctx.entreprise_au(&mois.premier_jour());
    let Some(idcc_compagnie) = ent.idcc.dite() else { return Ok(None) };
    let idcc = idcc_du_contrat(idcc_compagnie, spectacle, salarie)?;
    Ok(Some((ent, idcc)))
}

/// CE QUE LA CONVENTION RELEVE POUR LE METIER `code`, pour une carte du mois `mois` (`metiers` de la table livree), et
/// l'annexe de la fiche Entreprise : la convention du contrat de son salarie et de son spectacle (`contrat`,
/// `convention_du_contrat`), comme l'avertissement la lit (`avec_cx`) ; une carte sans salarie, la convention de la
/// compagnie. Une lecture : un metier que rien ne releve, ou une compagnie sans convention, rien.
pub fn ce_que_fixe_la_convention(ctx: &Contexte, code: &emplois::CodeEmploi, mois: socle::mois::Mois, contrat: Option<(Option<&droit::fiche::Spectacle>, &droit::fiche::ChampsSalarie)>) -> R<Option<CeQueFixeAuMetier>> {
    let lue = match contrat {
        Some((spectacle, salarie)) => convention_du_contrat(ctx, mois, spectacle, salarie)?,
        None => {
            let ent = ctx.entreprise_au(&mois.premier_jour());
            ent.idcc.dite().cloned().map(|idcc| (ent, idcc))
        }
    };
    let Some((ent, idcc)) = lue else { return Ok(None) };
    let tab = table()?;
    let Some(releve) = tab.convention(&idcc).and_then(|c| c.metier_releve(code)).cloned() else { return Ok(None) };
    Ok(Some(CeQueFixeAuMetier { idcc, table: tab, releve, annexe: ent.annexe_convention.dite().copied() }))
}

/// CE QUE LE TARIF D'UNE RUBRIQUE PAIE, dit par l'aide et l'avertissement (`minimum_de_la_rubrique`).
pub const LE_TARIF: &str = "le tarif de la convention";

/// LE MINIMUM QU'UNE ANNEXE DE LA CONVENTION `c` FIXE A LA RUBRIQUE `r`, pour ce que le salarie compte dans le mois
/// (`compte`), au `jour` : son montant et ce qu'il paie. Le plus bas de ses minimums qui vaut pour ce compte
/// (`droit::minima::RubriqueDeLAnnexe::minimum_pour`, son montant ecrit ou repris de la repetition de l'annexe) ; pour une rubrique sans minimums, le tarif de la convention, lu
/// ou le calcul le lit (`crate::tarif_conventionnel` : le repas, la nuitee). Le meme pour l'aide d'une ligne et pour
/// l'avertissement. Rien : aucun minimum ne vaut, ou le logiciel n'a pas le tarif a ce jour, ou il ne sait pas le jour
/// du tarif (`jour` vide : une ligne de paie que rien ne rattache a sa ligne saisie). `Ok(Err)` : ce que la
/// compagnie a pose empeche de lire le tarif (`crate::tarif_lu`) ; l'aide le dit, l'avertissement le refuse avec le calcul.
pub fn minimum_de_la_rubrique(ctx: &Contexte, c: &Convention, r: &droit::minima::RubriqueDeLAnnexe, compte: Option<&droit::minima::CompteDuMois>, jour: Option<&Jour>) -> R<Result<Option<(MontantUnitaire, String)>, Echec>> {
    if r.minima.is_empty() {
        let Some(jour) = jour else { return Ok(Ok(None)) };
        return Ok(crate::tarif_lu(ctx, &r.rubrique, jour)?.map(|t| t.map(|t| (t, LE_TARIF.to_string()))));
    }
    Ok(Ok(r.minimum_pour(compte, c)?.map(|(m, montant)| (montant, m.quoi.clone()))))
}

/// LES RUBRIQUES QUE LA CONVENTION DE LA COMPAGNIE PREVOIT POUR LE METIER `code` au `jour`, dans son annexe ou, quand
/// elle ne la dit pas, dans toutes celles qui le nomment (`MetierDansLaConvention::rubriques_de`) : celles qu'une carte
/// propose en tete (`proposees`). Aucune pour un metier que rien ne releve.
pub fn rubriques_prevues(ctx: &Contexte, code: &emplois::CodeEmploi, jour: Jour) -> R<Vec<CodeDeRubrique>> {
    Ok(match ce_que_fixe_la_convention(ctx, code, jour.mois_civil(), None)? {
        Some(f) => f.releve.rubriques_de(f.annexe),
        None => Vec::new(),
    })
}
