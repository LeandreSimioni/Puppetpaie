//! Les minima conventionnels confrontes a une paie (la table et ses grilles : `droit::minima`) : des avertissements.
//! `avertissements` lit la grille de la convention ; `sous_le_smic` lit la loi.
//!
//! Chaque minimum prend, quand la paie ne dit pas tout, l'hypothese la plus basse, et dit jusqu'ou la grille va : un
//! avertissement qui crie a tort ne se lit plus (une case de la fiche qu'un minimum attend, vide, laisse valoir chacun : l'echelon de la CCNEAC). Sauf
//! l'anciennete, que seule la compagnie connait (celle que demandent la grille administrative de la 3090 et les
//! conditions `anciennete` des grilles) : sans la case de la fiche, l'avertissement de la ligne la nomme et la demande ;
//! le minimum, une aide, ne ferme jamais le mois.

use std::collections::{BTreeMap, BTreeSet};

use droit::minima::{CleDeGrille, PartieDeLaConvention};
use droit::fiche::{Idcc, IDCC_2642, IDCC_3090, IDCC_3097};
use droit::fiche::{CasePieceSalarie, GenreAudiovisuel, Lue, Statut};

use crate::calcul::{LigneBrut, Paie};
use droit::catalogue::{RegleDeRubrique, Regles, Unite};
use droit::contexte::Contexte;
use socle::date::{repr_texte, Duree, EnJours, Jour};
use droit::emplois;
use crate::Engagement;
use droit::avis::{Avis, PhraseCourte, Selon};
use droit::{detail, dit};
use droit::minima::{grille_au, plancher, plus_bas, signataire, table, Conditions, Convention, Grille, Minimum, Plancher, SpectacleDuContrat, Table};
use socle::texte::{euros, virgule};
use socle::grandeurs::{Cachets, Heures, Montant, MontantUnitaire, NombreDeMois, NonNul, Par, ParUnite, Semaines, Taux};
use socle::echec::{refus, Echec, R};
use crate::ligne::QuantiteDeLigne;
/// L'IDCC d'un contrat (`droit::minima::idcc_du_contrat`) : celui de la compagnie, sauf pour l'emission de television du
/// spectacle `sp` (un contrat paye au mois n'en a pas), pour le metier de la paie `metier`.
pub fn idcc_du_contrat(idcc: &droit::fiche::Idcc, sp: Option<&droit::fiche::Spectacle>, sal: &droit::fiche::ChampsSalarie, metier: Option<&emplois::Metier>) -> R<droit::fiche::Idcc> {
    let Some(sp) = sp.filter(|s| s.emission_tv_1734.dite() == Some(&true)) else { return Ok(idcc.clone()) };
    droit::minima::idcc_du_contrat(idcc, &SpectacleDuContrat { emission_tv_1734: true, cle: &sp.cle }, sal, metier)
}

/// Les rubriques que les minima savent comparer (`rubriques-base.json`).
use droit::catalogue::HEURE;
const JOURNEE: RegleDeRubrique = RegleDeRubrique::du_moteur("journee");
const SEMAINE: RegleDeRubrique = RegleDeRubrique::du_moteur("semaine");

/// UN CACHET DE REPRESENTATION, celui que les grilles de cachets comparent et que leurs paliers comptent : une rubrique
/// que la livraison range dans `representations` de `rubriques-base.json`, lue par son seul chemin
/// (`droit::catalogue::travail_du_spectacle`).
fn cachet(c: &RegleDeRubrique) -> R<bool> {
    Ok(droit::catalogue::travail_du_spectacle(c)? == Some(droit::catalogue::TravailDuSpectacle::Representation))
}

/// LES REPRESENTATIONS QUE DISENT LES LIGNES `lignes` (les cachets de representation, `cachet`, que comptent les paliers
/// des grilles), sur les cartes d'un salarie dans le mois (`compte_du_salarie`).
fn representations<'a>(regles: &Regles, lignes: impl IntoIterator<Item = &'a crate::LignePaie>) -> R<Cachets> {
    let mut n = Cachets::ZERO;
    for l in lignes {
        if !cachet(&regles.de(l.rubrique()))? {
            continue;
        }
        if let Some(QuantiteDeLigne::Cachets(c)) = l.quantite(Unite::Cachet) {
            n = n + c;
        }
    }
    Ok(n)
}

/// LA CARTE DONT UNE LIGNE SE COMPARE A UN MINIMUM (`compte_du_salarie`) : neuve, sa seule nature ; ecrite, la carte.
pub enum CarteDuCompte<'a> {
    Neuve(droit::natures::NatureDeContrat),
    Ecrite(&'a crate::saisie::Carte),
}

impl CarteDuCompte<'_> {
    /// SA NATURE, et la periode de son contrat (`saisie::Carte::contrat`) : une carte neuve n'en dit pas ; une carte
    /// ecrite qui ne dit pas sa nature, ou dont la fin precede le debut, se refuse.
    pub fn nature_et_contrat(&self) -> R<(std::sync::Arc<droit::natures::Nature>, Option<socle::date::PeriodeOuverte>)> {
        match self {
            CarteDuCompte::Neuve(n) => Ok((n.proprietes()?, None)),
            CarteDuCompte::Ecrite(c) => Ok((c.nature_lue()?, c.contrat()?)),
        }
    }
}

/// CE QUE LE SALARIE `salarie` COMPTE DANS LE MOIS `vue` POUR LA CARTE `en_cours` (`droit::minima::CompteDuMois`) : ses
/// representations (« Nombre de représentations par mois », CCN 3090, avenant du 21/07/2025), sur ses cartes validees du
/// mois et sur la carte elle-meme, comme sa validation les comptera (une carte en saisie ne lit que les cartes validees de
/// son salarie, `charger_donnees`) ; ses autres cartes en saisie ne comptent pas. Et les heures par semaine du contrat de
/// cette carte (`droit::minima::HeuresDuContrat::du_contrat`, la lecture de la DSN et des conges), et la face de paie de
/// sa nature (`droit::natures::Nature::paie`), la population que vise une grille. `en_cours` : la carte
/// dont la ligne se compare, ses lignes ecrites comptant si elle est en saisie (validee, elle est deja parmi les
/// validees) ; une carte neuve n'a rien d'ecrit et ne dit pas ses heures, mais dit sa nature. Un palier dont les bornes comptent
/// autre chose (les heures du contrat) ne lit pas ses representations. L'aide d'une ligne et l'avertissement de
/// minimum comptent l'un comme l'autre, par la meme carte visee.
/// Les regles des rubriques de la compagnie (`regles`) disent quelles lignes sont des cachets de representation.
pub fn compte_du_salarie(
    regles: &droit::catalogue::Regles,
    vue: &crate::saisie::VueDuMois,
    salarie: &droit::contexte::IdSalarie,
    en_cours: CarteDuCompte<'_>,
) -> R<droit::minima::CompteDuMois> {
    let validees = vue.engagements.iter().filter(|c| c.valide.is_some() && c.salarie.as_ref() == Some(salarie));
    let (elle, heures_du_contrat, population) = match en_cours {
        CarteDuCompte::Ecrite(c) => {
            let nature = c.nature_lue()?;
            (c.valide.is_none().then_some(c), droit::minima::HeuresDuContrat::du_contrat(&nature, c.quotite_contrat)?, nature.paie)
        }
        CarteDuCompte::Neuve(n) => (None, droit::minima::HeuresDuContrat::NonDites, n.proprietes()?.paie),
    };
    Ok(droit::minima::CompteDuMois { representations: representations(regles, validees.chain(elle).flat_map(|c| c.lignes()))?, heures_du_contrat, population })
}

/// LE MINIMUM `m` DONT LE PALIER COMPTE LES HEURES D'UN CONTRAT QUI NE LES DIT PAS
/// (`droit::minima::LePlusBas::NeSeComptePas`) : aucun taux ne se choisit, et la ligne dit quoi remplir, a la case
/// qu'elle demande. La meme phrase pour l'aide et l'avertissement.
fn palier_qui_ne_se_compte_pas(m: &droit::minima::MinimumDeLAnnexe) -> Echec {
    socle::echec::cle(
        socle::mots!("Le minimum ({}) dépend des heures par semaine du contrat, que l'engagement ne dit pas : les écrire dans la case « Heures par mois ».", m.dit()),
        "quotite_contrat",
    )
    .reclasser(socle::echec::Classe::CaseExigee)
}
fn horaire(c: &RegleDeRubrique) -> bool {
    [HEURE, JOURNEE, SEMAINE].contains(c)
}
fn mensuel(c: &RegleDeRubrique) -> bool {
    *c == crate::conges::MOIS_PAYE
}


// ------------------------------------------------------------- les petits outils

/// Le prix `prix` pour chacune des heures `heures` d'une de ses unites (la semaine de 35 heures), exact ; des heures nulles,
/// lues de la table `cle`, se refusent.
fn par_heure(prix: ParUnite, heures: Heures, cle: &str) -> R<Par<Montant, Heures>> {
    Ok(prix.pour_ses_heures(NonNul::de(heures).ok_or_else(|| manque(cle))?))
}

/// Ce que la ligne paie a l'heure, au centime, au pair sur le demi ; `None` : elle ne compte aucune heure.
fn paye_a_l_heure(l: &LigneBrut) -> Option<Par<Montant, Heures>> {
    NonNul::de(l.heures_annexes).map(|h| socle::grandeurs::au_centieme_au_pair(l.montant.par(h)))
}

/// La duree du contrat en jours calendaires, bornes comprises.
fn jours_du_contrat(eng: &Engagement) -> Option<Duree<EnJours>> {
    eng.contrat().fermee().map(|c| c.duree())
}

/// Le dernier jour de la periode payee : celui ou l'anciennete se compte (un CDI n'a pas de fin).
fn jour_de_paie(paie: &Paie) -> R<Jour> {
    Ok(paie.engagement.periode_payee()?.fin())
}

/// Le premier jour de la periode payee : celui ou une revalorisation doit avoir pris effet pour la valoir en entier.
fn premier_jour_paye(paie: &Paie) -> R<Jour> {
    Ok(paie.engagement.periode_payee()?.debut())
}

fn permanent(paie: &Paie) -> R<bool> {
    Ok(paie.engagement.nat()?.mensuelle())
}

// ------------------------------------------------------------------ les planchers

/// Ce qui manque a la table livree, nomme par sa cle.
#[track_caller]
fn manque(cle: &str) -> Echec {
    socle::echec::livree(&droit::minima::BASE, cle)
}

/// LE SALARIE D'UNE LIGNE QUI SE COMPARE A UN MINIMUM, tel qu'un minimum le lit (`droit::minima::SalarieLu`, par
/// `conditions`) : la convention du contrat (`idcc`) et son metier, sa fiche (les cases du metier, que la grille
/// trouvee ouvre, `par_la_grille`, et celles d'un permanent quand son contrat est paye au mois, `au_mois`), le
/// spectacle et la fiche Employeur du contrat, la duree du contrat quand elle se compte, et le jour ou son anciennete
/// se compte. Le seul chemin des conditions d'une grille, d'une majoration et d'un abattement pour un salarie :
/// l'avertissement le tire de la paie (`Cx::salarie`), l'aide d'une ligne de la carte (`CeQueFixeAuMetier::salarie`).
pub struct SalarieDuMinimum<'a> {
    idcc: &'a Idcc,
    metier: &'a emplois::Metier,
    fiche: &'a droit::fiche::FicheSalarie,
    par_la_grille: droit::minima::ParLaGrille,
    spectacle: Option<&'a droit::fiche::ChampsSpectacle>,
    ent: &'a droit::fiche::ChampsEntreprise,
    au_mois: Option<droit::natures::AuMois>,
    duree_du_contrat: Option<Duree<EnJours>>,
    jour: Jour,
}

impl SalarieDuMinimum<'_> {
    /// Ce que sa fiche dit de ce qu'un minimum attend d'elle (`droit::minima::SiSalarie::dite`) : ses cases du metier,
    /// et celles d'un permanent pour un contrat paye au mois ; pour un autre, elles ne disent rien. Ce par quoi un
    /// minimum releve peut valoir pour lui (`droit::minima::MinimumDeLAnnexe::peut_valoir`).
    pub fn dite(&self, si: &droit::minima::SiSalarie) -> Option<bool> {
        si.dite(self.fiche.metier.ouvrir(&self.par_la_grille), self.au_mois.as_ref().map(|au| self.fiche.permanent.ouvrir(au)))
    }

    /// LES CONDITIONS `c` (d'une grille, d'une majoration, d'un abattement) VALENT-ELLES POUR LUI ? Une case qui ne dit
    /// rien ne remplit aucune condition ; un contrat dont la duree ne se compte pas n'est pas d'une duree au plus le
    /// maximum. L'anciennete, en dernier : elle ne se demande que si tout le reste vise la ligne ; seule la compagnie sait
    /// depuis quand, et sans la case, il refuse en la nommant (`Classe::CaseExigee`) : la ligne la demande.
    pub fn conditions(&self, c: Conditions) -> R<bool> {
        if let Some(cats) = c.categories {
            let ref_ = self.metier.au_catalogue().and_then(|f| f.minima.ligne(self.idcc));
            if !cats.iter().any(|x| Some(x) == ref_) {
                return Ok(false);
            }
        }
        if let Some(codes) = c.codes {
            if !codes.iter().any(|x| *x == self.metier.code) {
                return Ok(false);
            }
        }
        if c.si_spectacle.is_some_and(|si| !si.remplie(self.spectacle)) {
            return Ok(false);
        }
        if c.si_entreprise.is_some_and(|si| !si.remplie(self.ent)) {
            return Ok(false);
        }
        if c.si_salarie.is_some_and(|si| self.dite(si) != Some(true)) {
            return Ok(false);
        }
        if let Some(borne) = c.duree_du_contrat {
            if !self.duree_du_contrat.is_some_and(|j| borne.retient(j)) {
                return Ok(false);
            }
        }
        if let Some(a) = c.anciennete {
            let Some(depuis) = a.champ.dans(self.fiche.metier.ouvrir(&self.par_la_grille)) else {
                return Err(droit::fiche::CaseARemplir::du_salarie(&self.fiche.id, &crate::qui_de(self.fiche)?.to_string(), a.champ.cle()).refus(
                    socle::echec::Classe::CaseExigee,
                    socle::mots!(
                        "La fiche de {} ne dit pas la date d'où se compte son ancienneté, et un minimum de la convention en dépend : il change après {}. La dire sur sa fiche.",
                        crate::qui_de(self.fiche)?,
                        a.ans.nombre()
                    ),
                ));
            };
            if !a.remplie(&depuis, &self.jour) {
                return Ok(false);
            }
        }
        Ok(true)
    }
}

/// Les donnees d'une ligne et de la paie qu'un plancher lit.
struct Cx<'a> {
    ctx: &'a Contexte,
    t: &'a Table,
    idcc: &'a Idcc,
    /// La grille de la convention qui lie la compagnie pour le mois de la paie (`grille_du_mois`), et le jour depuis
    /// lequel elle la lie quand c'est celle d'un accord qui suit la grille de la convention.
    grille: &'a Convention,
    lie_depuis: Option<Jour>,
    /// La cle des cases du metier de la fiche, que la grille trouvee donne.
    par_la_grille: droit::minima::ParLaGrille,
    m: &'a emplois::Metier,
    /// Ce que la convention fixe a ce metier (`droit::minima::Convention::releve_du_metier` : ses releves, les grilles
    /// par niveau d'un technicien, la grille de son classement), quand elle lui fixe quelque chose : ses minimums se lisent
    /// alors la seulement, dans l'annexe de la fiche Employeur, ou dans toutes celles qui le nomment quand elle ne dit
    /// pas la sienne (`minimum_releve`), comme l'aide de la ligne les dit.
    releve: Option<droit::minima::MetierDansLaConvention>,
    fiche: &'a droit::fiche::SalarieDuContrat,
    paie: &'a Paie,
    ent: &'a droit::fiche::ChampsEntreprise,
    /// La partie de la convention que la fiche Employeur dit (`Convention::partie_de_l_entreprise`).
    annexe: Option<PartieDeLaConvention>,
    /// L'organisation patronale de la compagnie, reconnue par le bareme (`Contexte::organisation_reconnue`) : sa cle.
    organisation: Option<droit::forme_bareme::OrganisationPatronale>,
    /// Les representations du salarie dans le mois, ses cartes validees et celle de la paie (`compte_du_salarie`) : ce qu'un palier
    /// de grille compte.
    nb_cachets: Cachets,
    /// Ses representations du mois et les heures par semaine de son contrat : ce que comptent les paliers d'un minimum
    /// releve (`compte_du_salarie`).
    compte: droit::minima::CompteDuMois,
    /// Le mois de la paie : le jour du tarif d'une ligne sans dates (`crate::jour_du_tarif`).
    mois: socle::mois::Mois,
    /// La regle de chaque ligne (`droit::catalogue::Regles`) : une copie se compare comme son originale.
    regles: Regles,
}

impl<'a> Cx<'a> {
    /// LE SALARIE DE LA PAIE, tel qu'un minimum le lit (`SalarieDuMinimum`) : la nature de son engagement, la duree de
    /// son contrat, et le dernier jour de la periode payee, ou son anciennete se compte.
    fn salarie(&self) -> R<SalarieDuMinimum<'a>> {
        Ok(SalarieDuMinimum {
            idcc: self.idcc,
            metier: self.m,
            fiche: self.fiche,
            par_la_grille: self.par_la_grille,
            spectacle: self.paie.spectacle.as_ref().map(|s| &s.champs),
            ent: self.ent,
            au_mois: self.paie.engagement.nat()?.au_mois(),
            duree_du_contrat: jours_du_contrat(&self.paie.engagement),
            jour: jour_de_paie(self.paie)?,
        })
    }

    /// La ligne de minima du metier dans une convention qui n'en a qu'une (2642, 3097), ou rien.
    fn ligne_de_minima(&self, idcc: &Idcc) -> Option<&'a CleDeGrille> {
        self.m.au_catalogue().and_then(|f| f.minima.ligne(idcc))
    }

    /// Le statut du metier, artiste ou technicien.
    fn statut(&self) -> Statut {
        self.m.statut()
    }

    /// LE MINIMUM QUE LA CONVENTION RELEVE POUR LA LIGNE `l` d'un metier qu'elle releve (`releve`), le meme que l'aide de
    /// la ligne dit (`droit::minima::RubriqueDeLAnnexe::minimum_pour`) : dans l'annexe de la compagnie, ou le plus bas des
    /// annexes qui nomment le metier quand elle ne dit pas la sienne, pour les representations du salarie dans le mois.
    /// Une rubrique que la convention ne prevoit pas pour lui, ou aucun minimum pour ces representations : rien.
    /// Le tarif d'une rubrique sans minimums (le repas, la nuitee) se lit au jour `jour` ; sans jour, il ne se compare
    /// pas. `quoi` cite le texte qui fixe le minimum (`RubriqueDeLAnnexe::texte`). `Ok(Err)` : ce que la compagnie a
    /// pose empeche de lire le tarif (`minimum_de_la_rubrique`) et aucune annexe ne dit de minimum ; l'avertissement de
    /// la ligne le dit.
    fn minimum_releve(&self, releve: &droit::minima::MetierDansLaConvention, l: &LigneBrut, jour: Option<&Jour>) -> R<Result<Option<Minimum>, Echec>> {
        let Some((unite, code, dit_ramenee)) = self.ce_que_compare(l)? else { return Ok(Ok(None)) };
        let code = &code;
        let c = self.t.convention(self.idcc).ok_or_else(|| manque(&self.idcc.to_string()))?;
        let mut trouves = Vec::new();
        // Le salarie, tel qu'une condition de grille le lit (`conditions`) : la categorie dont un abattement depend
        // (l'artiste stagiaire), l'anciennete dont une majoration de la grille reprise depend.
        let salarie = self.salarie()?;
        let est = |c: droit::minima::Conditions| salarie.conditions(c);
        // Ce que la fiche dit de ce qu'un minimum attend d'elle (l'echelon) : une case vide laisse valoir chacun.
        let dite = |si: &droit::minima::SiSalarie| salarie.dite(si);
        // Une annexe dont le tarif ne se lit pas ne fait pas oublier les autres : ce qui s'y lit se garde ; le refus ne
        // se rend que si aucune ne dit rien. Les montants se lisent dans la grille qui lie la compagnie (`grille`).
        let mut illisible = None;
        let catalogue = self.ctx.lu.catalogues()?.au(&self.ctx.lue_au)?;
        for a in releve.annexes_de(self.annexe.as_ref()) {
            for r in a.rubriques_d_une_ligne(code, unite, &catalogue, self.grille)? {
                // Un minimum dont le palier compte les heures d'un contrat qui ne les dit pas : aucun taux ne se choisit, et
                // le plus bas ne se sait pas, ni dans cette annexe ni entre elles ; la ligne dit quoi remplir.
                if let Some(m) = r.palier_qui_ne_se_compte_pas(Some(&self.compte), Some(&dite), self.grille) {
                    return Ok(Err(palier_qui_ne_se_compte_pas(m)));
                }
                match minimum_de_la_rubrique(&LuPour::Compagnie(self.ctx), self.grille, r, Some(&self.compte), Some(&dite), jour, Some(&est))? {
                    Ok(Some(m)) => {
                        // Un minimum a l'heure d'une ligne payee au service se compare a ce qu'elle paie l'heure (`paye_de_la_ligne`).
                        trouves.push((&a.annexe, r, self.grille.au_prix_compare(m.montant, unite)?, m));
                    }
                    Ok(None) => {}
                    Err(e) => {
                        illisible.get_or_insert(e);
                    }
                }
            }
        }
        let Some((annexe, rubrique, montant, lu)) = plus_bas(trouves, |t| t.2) else {
            return Ok(match illisible {
                Some(e) => Err(e),
                None => Ok(None),
            });
        };
        let texte = self.texte_qui_fixe(&lu)?;
        Ok(Ok(Some(Minimum {
            montant,
            // Le minimum est celui que la convention fixe : la convention, sa partie et le texte qui le fixe d'abord.
            quoi: format!("CCN {}, {} ({}), {} : {}{}", self.idcc, c.partie_dite(annexe)?, texte, rubrique.nom, lu.dit, dit_ramenee),
            sources: lu.sources,
        })))
    }

    /// LA GRILLE DE FONCTIONS DU METIER VAUT-ELLE POUR LA LIGNE `l` HORS DE CE QUE SON RELEVE FIXE (`releve`) ? Le releve
    /// d'un metier de la grille administrative de la 3090 qui ne lui fixe aucun minimum pour la rubrique que la ligne
    /// compare (`MetierDansLaConvention::fixe_un_minimum`), dans l'annexe de la compagnie, ou dans l'une des annexes de la
    /// convention quand elle ne dit pas la sienne, lui laisse le minimum de sa grille (`plancher_administratif`) : le
    /// releve du caissier, du controleur, de l'hote d'accueil (annexe 1, titre IV) ne dit que des regles, et leur
    /// salaire minimum est celui de leur niveau de la grille des emplois administratifs et commerciaux.
    fn grille_hors_du_releve(&self, releve: &droit::minima::MetierDansLaConvention, l: &LigneBrut) -> R<bool> {
        // La grille administrative fixe un mensuel, que le minimum ramene a l'heure : elle ne se compare qu'a l'heure.
        let Some((Unite::Heure, code, _)) = self.ce_que_compare(l)? else { return Ok(false) };
        let code = if mensuel(&code) { HEURE } else { code };
        let c = self.t.convention(self.idcc).ok_or_else(|| manque(&self.idcc.to_string()))?;
        Ok(match &self.annexe {
            Some(p) => !releve.fixe_un_minimum(p, &code, self.grille),
            None => c.annexes.iter().flat_map(|a| a.keys()).any(|p| !releve.fixe_un_minimum(p, &code, self.grille)),
        })
    }

    /// CE QUE LE MINIMUM D'UNE LIGNE `l` COMPARE : par quelle unite, la rubrique dont il prend le minimum, et ce que la
    /// phrase ajoute quand la ligne se ramene a l'heure ; rien pour une ligne sans unite a comparer (au montant).
    fn ce_que_compare(&self, l: &LigneBrut) -> R<Option<(Unite, RegleDeRubrique, &'static str)>> {
        // Ce que le minimum compare : le prix d'une unite de la ligne. Une ligne sans quantite (au montant) n'a pas
        // d'unite a comparer.
        // Un salaire paye a une unite de temps (la journee, la semaine, le mois : l'unite de sa rubrique) dont les heures se
        // saisissent, et qui en compte, se compare, ramene a l'heure, au minimum horaire de l'annexe (un mensuel : a son
        // minimum au mois ramene a l'heure quand elle n'en a pas, `rubriques_d_une_ligne`) : un temps partiel paie moins
        // que le mensuel d'un temps plein, pas moins que l'heure (C. trav. L. 3123-5) ; une journee de 4 heures, pas moins
        // que 4 heures.
        let r = self.ctx.lu.catalogues()?.rubrique(&l.code, &self.ctx.lue_au)?;
        let heures_saisies = r.nature == droit::catalogue::NatureDeRubrique::Salaire && r.saisie.contains(&droit::catalogue::CaseSaisie::Heures);
        let ramenee = match r.unite {
            _ if !heures_saisies || l.heures_annexes.est_nul() => None,
            Unite::Jour => Some(" (la journée ramenée à l'heure)"),
            Unite::Semaine => Some(" (la semaine ramenée à l'heure)"),
            Unite::Mois => Some(" (le mensuel ramené à l'heure)"),
            Unite::Cachet | Unite::Heure | Unite::Service | Unite::Forfait | Unite::Pourcentage => None,
        };
        let regle = r.regle();
        let (unite, code, dit_ramenee) = match (l.paiement.quantite(), ramenee) {
            (Some(QuantiteDeLigne::Cachets(_) | QuantiteDeLigne::Services(_) | QuantiteDeLigne::Heures(_)), _) => (r.unite, &regle, ""),
            (Some(QuantiteDeLigne::Unites(_) | QuantiteDeLigne::Jours(_) | QuantiteDeLigne::Semaines(_) | QuantiteDeLigne::PartDuMois(_)), Some(dit)) => (Unite::Heure, if r.unite == Unite::Mois { &crate::conges::MOIS_PAYE } else { &HEURE }, dit),
            (Some(QuantiteDeLigne::Unites(_) | QuantiteDeLigne::Jours(_) | QuantiteDeLigne::Semaines(_)), None) => (r.unite, &regle, ""),
            (Some(QuantiteDeLigne::PartDuMois(_)), None) | (None, _) => return Ok(None),
        };
        Ok(Some((unite, code.clone(), dit_ramenee)))
    }

    /// La partie `p` de la convention du contrat, telle qu'une phrase la nomme (`Convention::partie_dite`).
    fn partie_dite(&self, p: &droit::minima::PartieDeLaConvention) -> R<String> {
        self.t.convention(self.idcc).ok_or_else(|| manque(&self.idcc.to_string()))?.partie_dite(p)
    }

    /// Le texte d'ou vient la grille lue, et, pour un accord qui suit la grille de la convention, depuis quand il lie la
    /// compagnie : comme adherente d'une organisation signataire, ou comme toute compagnie de la convention.
    fn texte_de_la_grille(&self) -> R<String> {
        let texte = self.grille.fixee_par.nom.to_string();
        let Some(depuis) = self.lie_depuis else { return Ok(texte) };
        let le = depuis.jj_mm_aaaa();
        // L'organisation se dit comme la fiche la nomme ; la cle reconnue ne sert qu'a la comparer aux signataires.
        let adherente = self.organisation.as_ref().filter(|o| signataire(self.grille, Some(o))).and(self.ent.organisation_patronale.dite());
        Ok(match adherente {
            Some(o) => format!("{}, que la compagnie doit depuis le {} comme adhérente de {}", texte, le, o),
            None => format!("{}, dû par toute compagnie depuis le {}", texte, le),
        })
    }

    /// Le texte qui fixe le minimum `m` : le sien, quand la convention le fixe elle-meme, ou celui de la grille qui lie la
    /// compagnie au jour de la paie.
    fn texte_qui_fixe(&self, m: &MinimumDUneRubrique) -> R<String> {
        match &m.fixe_par {
            Some(t) => Ok(t.to_string()),
            None => self.texte_de_la_grille(),
        }
    }

    /// Les textes d'un minimum : ses passages `sources` quand il en a a lui, celui de la grille entiere sinon.
    fn selon(&self, sources: &[droit::source::Source]) -> R<Selon> {
        match sources.split_first() {
            Some((premiere, autres)) => Ok(autres.iter().fold(Selon::from(premiere), |s, x| s.avec(x))),
            None => Ok(Selon::from(&self.grille.fixee_par.source)),
        }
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
        let fonctions = c.fonctions_revalorisees.as_ref().ok_or_else(|| manque("2642.fonctions_revalorisees"))?;
        let Some(fonction) = self.fonction(&IDCC_2642, |f| fonctions.connait(f))? else { return Ok(None) };
        let jour = premier_jour_paye(self.paie)?;
        if permanent(self.paie)? {
            let Some(m) = fonctions.le_mois(&fonction, jour) else { return Ok(None) };
            let (horaire, heures_du_mois) = c.mensuel_a_l_heure(m.montant)?;
            return Ok(plancher(
                ParUnite::Heure(horaire),
                format!(
                    "CCN 2642, {} en CDI ou CDD de droit commun : {} par mois à temps plein, ramenés à l'heure sur {}",
                    fonction,
                    euros(m.montant),
                    socle::texte::heures(heures_du_mois * socle::grandeurs::NombreDeMois::UN)
                ),
                &m.textes,
            ));
        }
        let du_genre = |g: GenreAudiovisuel| fonctions.la_semaine(&fonction, g, jour);
        // Les fonctions propres au documentaire et a la captation n'ont pas encore leur liste : ce que l'une d'elles aurait.
        let si_la_liste_la_nomme = fonctions.la_semaine_au_plus(&fonction, jour);
        // La semaine comparee, le programme qui la fixe, et le montant plus haut qui vaut peut-etre, avec ses textes.
        let (semaine, programme, plus_haut) = match self.paie.spectacle.as_ref().and_then(|s| s.champs.genre_audiovisuel) {
            Some(g) => {
                let Some(s) = du_genre(g) else { return Ok(None) };
                let (programme, plus_haut) = match g {
                    GenreAudiovisuel::Fiction => (", programme de fiction", None),
                    GenreAudiovisuel::Flux => (", programme de flux", None),
                    GenreAudiovisuel::Autre => (", documentaire ou captation de spectacle vivant", si_la_liste_la_nomme.map(|h| (h, "si la fonction est de celles que la branche doit encore lister"))),
                };
                (s, programme, plus_haut)
            }
            None => {
                let genres: Vec<_> = [GenreAudiovisuel::Fiction, GenreAudiovisuel::Flux, GenreAudiovisuel::Autre].into_iter().filter_map(du_genre).collect();
                let haut = genres.iter().cloned().chain(si_la_liste_la_nomme).max_by_key(|s| s.montant);
                let Some(s) = plus_bas(genres, |x| x.montant) else { return Ok(None) };
                (s, "", haut.map(|h| (h, concat!("selon le genre du programme, que la fiche du spectacle (", droit::page!(Spectacles), ") ne dit pas"))))
            }
        };
        let mut textes = semaine.textes;
        let jusqu_a = match plus_haut {
            Some((h, quand)) if h.montant > semaine.montant => {
                for t in h.textes {
                    if !textes.contains(&t) {
                        textes.push(t);
                    }
                }
                format!(", jusqu'à {} {}", euros(h.montant), quand)
            }
            _ => String::new(),
        };
        let semaine = semaine.montant;
        let jours = jours_du_contrat(&self.paie.engagement);
        let regle = &droit::regles::regles()?.cddu_audiovisuel_2642;
        let (grille, court, au_mois) = (&regle.grille, &regle.court, &regle.au_mois);
        let long = match self.paie.engagement.contrat().fermee() {
            Some(c) => au_mois.contrat.retient_depuis(&c.debut(), &c.fin().lendemain()?)?,
            None => false,
        };
        let (au_mois_a_l_heure, heures_du_mois) = c.mensuel_a_l_heure(au_mois.semaines.le_prix(semaine).par(NonNul::une()))?;
        let au_mois_dit = |quoi: String| format!("{} : la semaine x {} par mois", quoi, au_mois.semaines);
        let (h, regle, dite) = match jours {
            Some(j) if court.contrat.retient(j) => (
                par_heure(ParUnite::Jour((semaine * Semaines::UNE).par(court.diviseur.nombre())), grille.journee, "cddu_audiovisuel_2642.grille")?,
                format!("contrat de {} ou moins : la semaine / {} par journée de {} h", court.contrat.nombre(), virgule(court.diviseur.nombre().grandeur()), virgule(grille.journee)),
                &court.source,
            ),
            Some(_) if long => {
                // Le mensuel ramene a l'heure, ou cette part du SMIC horaire, le plus haut.
                let smic = self.paie.smic.fois_taux(au_mois.part_du_smic);
                (
                    if smic > au_mois_a_l_heure { smic } else { au_mois_a_l_heure },
                    format!("{} de {}, pas moins de {} % du SMIC", au_mois_dit(format!("contrat de {} ou plus", au_mois.contrat.nombre())), socle::texte::heures(heures_du_mois * socle::grandeurs::NombreDeMois::UN), virgule(au_mois.part_du_smic)),
                    &au_mois.source,
                )
            }
            None => (au_mois_a_l_heure, "durée du contrat inconnue : la base mensuelle, la plus basse".to_string(), &au_mois.source),
            Some(_) => (par_heure(ParUnite::Semaine(semaine), grille.semaine, "cddu_audiovisuel_2642.grille")?, format!("la semaine de {} h", virgule(grille.semaine)), &grille.source),
        };
        textes.push(dite);
        Ok(plancher(
            ParUnite::Heure(h.au_centime()),
            format!(
                "CCN 2642, {} en CDDU{} : {} la semaine de {} h{} ; {}",
                fonction,
                programme,
                euros(semaine),
                virgule(grille.semaine),
                jusqu_a,
                regle
            ),
            &textes,
        ))
    }

    fn plancher_3097(&self, ligne: &LigneBrut) -> R<Option<Plancher>> {
        let c = self.t.convention(&IDCC_3097).ok_or_else(|| manque("3097"))?;
        let spec = self.paie.spectacle.as_ref();
        let statut = self.statut();
        let c3097 = self.m.au_catalogue().and_then(|f| f.classification_3097.as_ref());
        let a_fonction = c3097.is_some();
        let heures = !ligne.heures_annexes.est_nul();
        let regle = self.regles.de(&ligne.code);
        if (statut == Statut::Technicien || a_fonction) && (horaire(&regle) || mensuel(&regle)) && heures {
            if permanent(self.paie)? {
                let emploi = c3097.and_then(|c| c.titre_iv.as_ref());
                let reperes = c.permanents_du_cinema.as_ref().ok_or_else(|| manque("3097.permanents_du_cinema"))?;
                let Some((emploi, repere)) = emploi.and_then(|e| reperes.lignes.la_ligne(e.as_str()).map(|r| (e, r))) else {
                    return Ok(None);
                };
                let mensuel = repere.montant.du_tableau(reperes.en_tete.prix_de);
                let (horaire, heures_du_mois) = c.mensuel_a_l_heure(mensuel)?;
                return Ok(plancher(
                    ParUnite::Heure(horaire),
                    format!(
                        "CCN 3097, titre IV, {}{} : {} par mois, salaire de base sans les compléments, ramené à l'heure sur {}",
                        emploi,
                        match &repere.niveau {
                            Some(n) => format!(" ({})", n.as_str().replace('_', " ")),
                            None => String::new(),
                        },
                        euros(mensuel),
                        socle::texte::heures(heures_du_mois * socle::grandeurs::NombreDeMois::UN)
                    ),
                    &[&repere.source, &reperes.en_tete.source],
                ));
            }
            let techniciens = c.techniciens_du_cinema.as_ref().ok_or_else(|| manque("3097.techniciens_du_cinema"))?;
            let Some(fonction) = self.fonction(&IDCC_3097, |f| techniciens.connait(f))? else { return Ok(None) };
            let Some(semaine) = techniciens.la_semaine(&fonction, premier_jour_paye(self.paie)?) else { return Ok(None) };
            let heures = &techniciens.heures;
            let mut textes = vec![&semaine.source, &techniciens.en_tete.source, &heures.source];
            let reference = semaine.montant.du_tableau(techniciens.en_tete.prix_de) * Semaines::UNE;
            let (semaine, quoi) = if spec.is_some_and(|s| s.champs.derogation_annexe_iii_3097 == Some(true)) {
                textes.push(&techniciens.annexe_iii.source);
                (techniciens.annexe_iii.garanti(reference), "film sous dérogation de l'annexe III")
            } else {
                (reference, "annexe I du titre II")
            };
            let h = par_heure(ParUnite::Semaine(semaine.par(NonNul::une())), heures.payees(), "3097.techniciens_du_cinema.heures")?.au_centime();
            return Ok(plancher(
                ParUnite::Heure(h),
                format!(
                    "CCN 3097, {}, {} : {} la semaine de {} h, soit {} h au taux de base ({} h, et {} h majorées de {} %)",
                    fonction,
                    quoi,
                    euros(semaine.au_centime()),
                    virgule(heures.semaine),
                    virgule(heures.payees()),
                    virgule(heures.au_taux_de_base),
                    virgule(heures.majorees),
                    virgule(heures.majoration)
                ),
                &textes,
            ));
        }
        if statut == Statut::Artiste && cachet(&self.regles.de(&ligne.code))? {
            let Some(reference) = self.ligne_de_minima(&IDCC_3097) else {
                return Ok(None);
            };
            use droit::fiche::FormatCinema;
            let fmt = spec.and_then(|s| s.champs.format_cinema);
            let artistes = c.artistes_du_cinema.as_ref().ok_or_else(|| manque("3097.artistes_du_cinema"))?;
            let (en_tete_journee, en_tete_semaine, grille, quoi) = if *reference == droit::minima::ACTEUR {
                let long = fmt == Some(FormatCinema::Long);
                let cl = if long { "long" } else { "court" };
                let sous = if fmt.is_some() {
                    String::new()
                } else {
                    concat!(" (le plus bas : la fiche du spectacle, dans ", droit::page!(Spectacles), ", ne dit pas le format)").into()
                };
                let tableau = if long { &artistes.long } else { &artistes.court };
                (&tableau.en_tete_journee, &tableau.en_tete_semaine, &tableau.lignes, format!("artiste-interprète, {}-métrage{}", cl, sous))
            } else {
                let tableau = &artistes.complement;
                let Some(role) = tableau.lignes.la_ligne(reference.as_str()).filter(|_| fmt == Some(FormatCinema::Long)) else {
                    return Ok(None);
                };
                (&tableau.en_tete_journee, &tableau.en_tete_semaine, role, format!("acteur de complément ({}), long-métrage", reference.as_str().replace('_', " ")))
            };
            let semaine = &droit::regles::regles()?.artiste_a_la_semaine_3097;
            // Sans la duree de l'engagement, la plus basse des deux : a la semaine.
            let a_la_semaine = self.nb_cachets >= semaine.semaine_courte.grandeur() && jours_du_contrat(&self.paie.engagement).is_none_or(|d| semaine.engagement.retient(d));
            let (montant, regle) = if a_la_semaine {
                let par_cachet = |s: Par<Montant, Semaines>, n: NonNul<Cachets>| (s * Semaines::UNE).par(n);
                let s5 = par_cachet(grille.semaine_5j.du_tableau(en_tete_semaine.prix_de), semaine.semaine_courte);
                let s6 = par_cachet(grille.semaine_6j.du_tableau(en_tete_semaine.prix_de), semaine.semaine_longue);
                (s5.min(s6).au_centime(), "engagement à la semaine, rapporté au cachet")
            } else {
                (grille.journee.du_tableau(en_tete_journee.prix_de), "engagement à la journée")
            };
            return Ok(plancher(ParUnite::Cachet(montant), format!("CCN 3097, titre III, {}, {}", quoi, regle), &[&grille.source, if a_la_semaine { &en_tete_semaine.source } else { &en_tete_journee.source }]));
        }
        Ok(None)
    }

    fn a_grilles(&self) -> bool {
        self.grille.grilles.as_ref().is_some_and(|g| !g.is_empty())
    }

    /// Les conditions `c` valent-elles pour le salarie de la paie (`SalarieDuMinimum::conditions`) ?
    fn conditions(&self, c: Conditions) -> R<bool> {
        self.salarie()?.conditions(c)
    }

    /// Les grilles de cette convention qui visent cette ligne.
    fn grilles_de(&self, ligne: &LigneBrut, grilles: &'a [Grille]) -> R<Vec<&'a Grille>> {
        let population = self.paie.engagement.nat()?.paie;
        let statut = self.statut();
        let est_cachet = cachet(&self.regles.de(&ligne.code))?;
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
            // Un minimum journalier d'artiste vaut pour ses cachets : la journee entiere s'y compare (`journees_de_la_carte`).
            let des_cachets = gr.unite() == Unite::Cachet || est_cachet && gr.unite() == Unite::Jour && gr.statut == Some(Statut::Artiste);
            if est_cachet != des_cachets {
                continue;
            }
            if !est_cachet {
                if gr.se_ramene_a_l_heure() {
                    if !(heures && (horaire(&self.regles.de(&ligne.code)) || mensuel(&self.regles.de(&ligne.code)))) {
                        continue;
                    }
                } else if ligne_de_l_unite(gr.unite()) != Some(self.regles.de(&ligne.code)) {
                    continue;
                }
            }
            if !self.conditions(gr.conditions())? {
                continue;
            }
            out.push(gr);
        }
        // Une grille en remplace une autre (`remplace`) quand elle s'applique.
        let remplacees: BTreeSet<&str> = out.iter().flat_map(|gr| gr.remplace.iter().flatten().map(|g| g.as_str())).collect();
        Ok(out.into_iter().filter(|gr| !remplacees.contains(gr.nom.as_str())).collect())
    }

    /// Le plancher d'une ligne dans une convention a grilles : le montant du
    /// cachet, un taux horaire (la ligne de grille sur les heures qu'elle
    /// couvre, au centime le plus proche), ou le montant d'une unite.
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
        let unitaires: Vec<&Grille> = grilles.iter().copied().filter(|gr| gr.unite() != Unite::Cachet && !gr.se_ramene_a_l_heure()).collect();
        if !unitaires.is_empty() {
            grilles = unitaires;
        }
        // Un classement connu d'une grille ne se noie pas dans les autres.
        let connues: Vec<&Grille> = grilles.iter().copied().filter(|gr| classement.as_ref().is_some_and(|c| gr.classements().contains(&c.as_str()))).collect();
        let cherchees = if connues.is_empty() { grilles } else { connues };
        let mut trouves: Vec<Plancher> = Vec::new();
        for gr in cherchees {
            let lignes = gr.lignes_pour(Some(&|c: Conditions| self.conditions(c)))?;
            let du_classement = classement.as_ref().and_then(|c| lignes.iter().find(|l| l.cle == c));
            let Some(retenue) = du_classement.or_else(|| plus_bas(lignes.iter().collect(), |l| l.montant)) else { continue };
            let abattu = |m: ParUnite| match &gr.abattement_max {
                Some(ab) => m.fois_taux(Taux::CENT_POUR_CENT - ab.taux).au_centime(),
                None => m,
            };
            let par = match gr.unite() {
                Unite::Cachet => "le cachet",
                Unite::Mois => "par mois",
                Unite::Semaine => "la semaine",
                Unite::Jour => "la journée",
                Unite::Heure => "de l'heure",
                autre => return Err(socle::refus!("La grille {} paie à l'unité « {} », que le calcul du minimum ne sait pas lire.", gr.nom.as_str(), autre)),
            };
            let de_la_grille = || jusqu_a(lignes.iter().map(|l| abattu(l.montant).dans_sa_case()), par);
            let mut dit = match (&classement, du_classement) {
                (_, Some(l)) => l.cle.to_string(),
                (Some(c), None) => format!("{}, le plus bas de la grille{} ({} n'y est pas)", retenue.cle, de_la_grille(), repr_texte(c)),
                (None, None) => format!(concat!("{}, le plus bas de la grille{} (la fiche, dans ", droit::page!(Salaries), ", ne dit pas le classement)"), retenue.cle, de_la_grille()),
            };
            if !retenue.majorees.is_empty() {
                let majorees: Vec<String> = retenue.majorees.iter().map(ToString::to_string).collect();
                dit += &format!(" ; {}", majorees.join(", "));
            }
            let mut textes = retenue.textes.clone();
            let montant = abattu(retenue.montant);
            if let Some(ab) = &gr.abattement_max {
                dit += &format!(" ; abattu de {} % au plus ({})", socle::texte::a_virgule(ab.taux), ab.motif.as_str());
                textes.push(&ab.source);
            }
            let quoi = |dit: &str| format!("CCN {}, {}, {} : {} {}", idcc, gr.nom.as_str(), dit, euros(montant.dans_sa_case()), par);
            let sources = |textes: Vec<&droit::source::Fondement>| textes.into_iter().flat_map(|f| f.sources()).cloned().collect();
            let Some((mut horaire, payees)) = gr.a_l_heure(montant)?.filter(|_| gr.unite() != Unite::Cachet) else {
                trouves.push(Plancher { montant, quoi: quoi(&dit), sources: sources(textes) });
                continue;
            };
            if let Some(f) = &gr.forfait {
                // Un taux horaire qui ne vaut pas pour toutes les heures : le plus bas taux effectif.
                horaire = f.sur_toutes_ses_heures(horaire)?;
                dit += &format!(" ; {}", f.motif.as_str());
                textes.push(&f.source);
            }
            textes.extend(gr.heures.iter().map(droit::minima::HeuresDeLaValeur::source));
            trouves.push(Plancher { montant: ParUnite::Heure(horaire), quoi: format!("{}, pour {} h, ramené à l'heure", quoi(&dit), payees.dites()), sources: sources(textes) });
        }
        Ok(plus_bas(trouves, |p| p.montant))
    }

    /// L'echelon de la grille administrative de la 3090 : « Échelon 1 = Salariés présents dans l'entreprise et dans la
    /// fonction depuis moins de 5 ans. Échelon 2 = [...] depuis plus de 5 ans », puis plus de 10, 15 et 20 ans (avenant
    /// du 21/07/2025, clauses communes, KALIARTI000053721751,
    /// `atelier/reference/sources/kali-3090-avenant-2025-administratifs-anciennete-20260929.md`). « Plus de » : les ans
    /// revolus a la veille du dernier jour paye. Seule la compagnie sait depuis quand (`poste_depuis`) : sans elle, le
    /// minimum refuse en nommant la case, et l'avertissement de la ligne la demande (`minimum_dans`).
    fn echelon_3090(&self) -> R<(usize, String)> {
        let Some(depuis) = self.fiche.metier.ouvrir(&self.par_la_grille).poste_depuis.dite() else {
            return Err(droit::fiche::CaseARemplir::du_salarie(&self.fiche.id, &crate::qui_de(self.fiche)?.to_string(), CasePieceSalarie::PosteDepuis).refus(
                    socle::echec::Classe::CaseExigee,
                socle::mots!(
                    "La fiche de {} ne dit pas depuis quand ce poste est le sien, et le minimum de la grille administrative de la 3090 en dépend : l'échelon suit l'ancienneté dans l'entreprise et la fonction. Le dire sur sa fiche (« Dans ce poste depuis »).",
                    crate::qui_de(self.fiche)?
                ),
                ));
        };
        let jour = jour_de_paie(self.paie)?;
        let mut e = 1;
        for seuil in &droit::regles::regles()?.echelons_3090.depuis {
            if seuil.retient_depuis(depuis, &jour)? {
                e += 1;
            }
        }
        Ok((e, format!("échelon {}, dans la fonction depuis le {}", e, depuis.jj_mm_aaaa())))
    }

    /// Le taux horaire minimum d'un salarie qui n'est pas artiste, par son niveau de la grille administrative 3090 (une
    /// ligne a l'heure comme un salaire mensuel, ramene a l'heure).
    fn plancher_horaire(&self) -> R<Option<Plancher>> {
        if *self.idcc != IDCC_3090 {
            return Ok(None);
        }
        // Un technicien que seule la grille technique range se lit dans ce que la convention lui fixe (`Cx::releve`,
        // `droit::minima::Convention::releve_du_metier`), comme son aide le dit.
        let Some(niveau) = self.m.classification_3090().and_then(niveau_administratif) else {
            return Ok(None);
        };
        // Grille mensuelle pour un temps plein, ramenee a l'heure. Le cadre du groupe 1 n'a qu'une valeur :
        // aucune anciennete a lire.
        let Some((en_tete, echelons)) = echelons_administratifs(self.grille, niveau)? else { return Ok(None) };
        let mensuels = &echelons.montants;
        let (montant, d_ou) = if let [seul] = mensuels.as_slice() {
            (seul.du_tableau(en_tete.prix_de), "sans échelon".to_string())
        } else {
            let (echelon, d_ou) = self.echelon_3090()?;
            let montant = mensuels.get(echelon.min(mensuels.len()) - 1).map(|m| m.du_tableau(en_tete.prix_de)).ok_or_else(|| refus(socle::fichiers::trop_courte(&format!("l'échelon {} du niveau {}", echelon, niveau))))?;
            (montant, d_ou)
        };
        let (horaire, heures_du_mois) = self.grille.mensuel_a_l_heure(montant)?;
        Ok(plancher(
            ParUnite::Heure(horaire),
            format!(
                "CCN 3090, grille administrative, {}, {} : {} par mois ramenés à l'heure sur {}",
                niveau.as_str().replace('_', " "),
                d_ou,
                euros(montant),
                socle::texte::heures(heures_du_mois * socle::grandeurs::NombreDeMois::UN)
            ),
            &[&echelons.source, &en_tete.source],
        ))
    }

    /// Le plancher d'une ligne, ou rien.
    fn plancher_de(&self, ligne: &LigneBrut) -> R<Option<Plancher>> {
        let statut = self.statut();
        let heures = !ligne.heures_annexes.est_nul();
        let code = &self.regles.de(&ligne.code);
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
        // Un metier de la 3090 ou de la 1285 ne se compare qu'a ce qu'elle releve pour lui (`minimum_releve` : ses
        // releves, ses grilles par niveau ou par classement) ; un cachet sans releve, au plancher des cachets de la
        // convention (`plancher_des_cachets`).
        if horaire(code) && statut == Statut::Technicien {
            return self.plancher_horaire();
        }
        self.plancher_administratif(ligne)
    }

    /// LE PLANCHER DE LA GRILLE ADMINISTRATIVE DE LA 3090 POUR LA LIGNE `ligne` (`plancher_horaire`) : une ligne a l'heure,
    /// ou le salaire mensuel d'un permanent, sa grille etant mensuelle, pour 151,67 h, quand la ligne dit ses heures. Ce
    /// qui vaut aussi hors de ce que le releve du metier fixe (`grille_hors_du_releve`).
    fn plancher_administratif(&self, ligne: &LigneBrut) -> R<Option<Plancher>> {
        let code = &self.regles.de(&ligne.code);
        if self.statut() != Statut::Technicien || *self.idcc != IDCC_3090 {
            return Ok(None);
        }
        if horaire(code) || (mensuel(code) && !ligne.heures_annexes.est_nul()) {
            return self.plancher_horaire();
        }
        Ok(None)
    }
}

/// LE NIVEAU DU METIER DANS LA GRILLE ADMINISTRATIVE DE LA 3090 (`c`) : celui de sa grille quand c'est elle, sinon
/// celui ou elle le range aussi (`Classification3090::administratif`, le souffleur) ; rien : elle ne le range pas.
fn niveau_administratif(c: &droit::emplois::Classification3090) -> Option<&CleDeGrille> {
    match c.grille == droit::minima::ADMINISTRATIF {
        true => Some(&c.niveau),
        false => c.administratif.as_ref(),
    }
}

/// LES MENSUELS DU NIVEAU `niveau` DE LA GRILLE ADMINISTRATIVE DE LA 3090 dans `grille` (celle qui lie la compagnie),
/// echelon par echelon, et leur texte (clauses communes de ses avenants de salaires) : la seule lecture de cette grille, pour l'avertissement (`Cx::plancher_horaire`)
/// et pour l'aide (`CeQueFixeAuMetier::minimum_de_l_autre_grille`). Rien : la grille n'a pas ce niveau ; un niveau
/// sans aucun echelon se refuse.
fn echelons_administratifs<'g>(grille: &'g Convention, niveau: &CleDeGrille) -> R<Option<(&'g droit::minima::EnTete<NombreDeMois>, &'g droit::minima::Echelons)>> {
    let communes = grille.clauses_communes.as_ref().ok_or_else(|| manque("3090.clauses_communes"))?;
    let tableau = &communes.administratifs_mensuel_echelons;
    match tableau.lignes.du_niveau(niveau) {
        None => Ok(None),
        Some(v) if v.montants.is_empty() => Err(refus(socle::fichiers::trop_courte(&format!("les échelons du niveau {}", niveau)))),
        Some(v) => Ok(Some((&tableau.en_tete, v))),
    }
}

/// JUSQU'OU VONT LES `montants` dont le plus bas est retenu, quand la paie ne dit pas lequel vaut : le plus haut, a la suite
/// de « le plus bas », et son unite `par` ; rien quand ils sont tous egaux.
fn jusqu_a(montants: impl Iterator<Item = MontantUnitaire> + Clone, par: &str) -> String {
    match (montants.clone().min(), montants.max()) {
        (Some(bas), Some(haut)) if bas < haut => format!(", qui va jusqu'à {} {}", euros(haut), par),
        _ => String::new(),
    }
}

fn ligne_de_l_unite(unite: Unite) -> Option<RegleDeRubrique> {
    match unite {
        Unite::Jour => Some(JOURNEE),
        Unite::Semaine => Some(SEMAINE),
        Unite::Mois => Some(crate::conges::MOIS_PAYE),
        Unite::Cachet | Unite::Heure | Unite::Service | Unite::Forfait | Unite::Pourcentage => None,
    }
}

// ------------------------------------------------------------------ les deux lectures

/// Une lecture, pas un verdict : la phrase renvoie au texte qu'elle nomme pour qu'on verifie. Elle s'affiche : elle le
/// nomme en mots dans le « i » (`d_ou`), ou sont aussi les passages du minimum (`Cx::selon`). Ce qui vient de la
/// convention se dit au niveau d'une information (`Avis::info`, en gris sur la carte : la route le rend dans
/// `informations`) ; seul ce qui vient de la loi, sous le SMIC (`sous_le_smic`), est un avertissement.
fn a_verifier(cx: &Cx, minimum: &Minimum, phrase: PhraseCourte, d_ou: &str) -> R<Avis> {
    Ok(Avis::info(phrase, cx.selon(&minimum.sources)?).en_detail(detail!("Le minimum lu : {}. Un cas de la convention peut le changer : vérifiez-le sur son texte.", d_ou)))
}

/// Le contexte d'un plancher pour cette paie (la convention du contrat, le metier de la fiche), passe a `f` ; rien
/// quand la table ne connait pas la convention ou que la fiche ne dit pas de metier connu.
fn avec_cx<T>(ctx: &Contexte, paie: &Paie, f: impl FnOnce(&Cx) -> R<Option<T>>) -> R<Option<T>> {
    // Une gratification de stage n'est pas un salaire : aucune grille ne la borne (`stage::gratification_minimale` le fait).
    if paie.engagement.nat()?.stage() {
        return Ok(None);
    }
    // La convention du contrat, comme l'aide de la ligne la lit (`ce_que_fixe_la_convention`) : la meme convention, la
    // meme annexe.
    let mois = jour_de_paie(paie)?.mois_civil();
    // Le metier de la paie : celui de la carte, sinon celui du code declare (`SalarieDuContrat::metier_de_la_paie`).
    let metier = paie.salarie.metier_de_la_paie()?;
    let Some((ent, idcc)) = convention_du_contrat(ctx, mois, paie.spectacle.as_ref(), &paie.salarie, metier.as_ref())? else { return Ok(None) };
    let ent = &ent;
    let tab = table()?;
    let t: &Table = &tab;
    if t.convention(&idcc).is_none() {
        return Ok(None);
    }
    let Some(m) = metier else { return Ok(None) };
    // Un metier que la compagnie a cree n'est pas celui dont il est la copie : il n'a pas de minimum releve, et sa fiche,
    // celle de la copie, ne le compare a aucune grille (`ce_que_fixe_la_convention` ne lui en lit pas non plus).
    if m.code.numero_cree().is_some() {
        return Ok(None);
    }
    // Le niveau du metier : celui que la carte dit quand il est a dire, sinon celui du catalogue, comme l'aide le lit.
    // Un metier que la convention nomme sans rien lui fixer (`MetierDansLaConvention::ne_fixe_rien`) ne se compare,
    // comme un metier qu'elle ne releve pas, qu'aux planchers : le SMIC, le plancher des cachets et celui d'un jour.
    // Son classement dans la convention (le groupe d'un emploi autre qu'artistique de la CCNEAC), celui du catalogue.
    let classement = m.cle_par_classement(&idcc)?;
    let releve = t.convention(&idcc).and_then(|c| c.releve_du_metier(&m.code, m.niveau_de_l_aide(paie.engagement.niveau.as_ref()), classement.as_ref(), m.personnel())).filter(|r| !r.ne_fixe_rien());
    // Les paliers comptent les representations du salarie dans le mois, ses cartes validees et celle de la paie : la paie les porte
    // une fois son mois lu (`charger_donnees`).
    let compte = paie.compte_du_mois.ok_or_else(|| refus(socle::du_logiciel!("Les représentations du mois d'une paie sont lues avant son mois.")))?;
    // La grille qui lie la compagnie au mois de la paie, au meme jour et par le meme chemin que l'aide de la ligne.
    let Some((grille, lie_depuis, par_la_grille, organisation)) = grille_du_mois(ctx, t, &idcc, ent.organisation_patronale.dite(), mois)? else { return Ok(None) };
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
        annexe: t.convention(&idcc).and_then(|c| c.partie_de_l_entreprise(ent.annexe_convention.dite().copied())),
        organisation,
        nb_cachets: compte.representations,
        compte,
        mois,
        regles: ctx.lu.regles()?,
    };
    f(&cx)
}

/// Le minimum d'une ligne de remuneration (`saisie` : la ligne telle que saisie, pour ses dates), ou rien. `Ok(Err)` :
/// il lui manque ce que seule la compagnie dit (une case de la fiche que le minimum demande, `Echec::manque_une_case` ;
/// ce qu'elle a pose et qui empeche de lire un tarif) : la ligne le dit, le reste du mois se calcule (« Le logiciel est
/// doux ») ; une panne remonte.
fn minimum_du_metier(cx: &Cx, l: &LigneBrut, saisie: Option<&crate::LignePaie>) -> R<Result<Option<Minimum>, Echec>> {
    // Un metier que la convention releve se compare a ce qu'elle releve, comme son aide le dit ; et, la ou son releve ne
    // lui fixe aucun minimum pour la ligne, au minimum de sa grille de fonctions (`Cx::grille_hors_du_releve`) : le plus
    // bas des deux, comme entre deux annexes.
    let Some(releve) = &cx.releve else { return minimum_du_plancher(cx.plancher_de(l)) };
    // Une convention qui range ses fonctions dans des grilles (la 3252) et dont le releve ne nomme pas le metier dans
    // l'annexe de la compagnie : sa grille de fonctions, comme pour un metier qu'elle ne releve pas.
    if cx.a_grilles() && cx.annexe.as_ref().is_some_and(|p| releve.annexes_de(Some(p)).next().is_none()) {
        return minimum_du_plancher(cx.plancher_de(l));
    }
    // Un tarif se lit au jour ou le calcul le pose (`crate::jour_du_tarif`), depuis la ligne saisie : une ligne de
    // paie que rien ne rattache a la sienne (`saisies_de`) n'a pas ce jour, et son tarif ne se compare pas.
    let jour = saisie.map(|s| crate::jour_du_tarif(s.dates(), cx.mois));
    let du_releve = cx.minimum_releve(releve, l, jour.as_ref())?;
    // La grille administrative vaut aussi pour un metier que la grille technique range et qu'elle range aussi, sans que le
    // texte dise laquelle s'applique (le souffleur, `Classification3090::administratif`) : le plus bas des deux sonne,
    // celui que la comparaison trouve, et l'aide de la ligne dit les deux (`CeQueFixeAuMetier::minimum_de_l_autre_grille`).
    let range_aussi = cx.m.classification_3090().is_some_and(|c| c.administratif.is_some());
    if !range_aussi && !cx.grille_hors_du_releve(releve, l)? {
        return Ok(du_releve);
    }
    // La grille de fonctions d'une convention qui en a (la 3252, ses lignes de toutes les annexes), la grille
    // administrative de la 3090 sinon.
    let plancher = match cx.a_grilles() {
        true => cx.plancher_de(l),
        false => cx.plancher_administratif(l),
    };
    let de_la_grille = minimum_du_plancher(plancher)?;
    // Ce qui manque a l'un (une case de la fiche, un tarif) empeche de savoir le plus bas : la ligne le dit. Deux
    // minimums ne se comparent que dans la meme unite.
    Ok(match (du_releve, de_la_grille) {
        (Err(e), _) | (_, Err(e)) => Err(e),
        (Ok(Some(a)), Ok(Some(b))) => Ok(Some(if b.montant < a.montant { b } else { a })),
        (Ok(a), Ok(b)) => Ok(a.or(b)),
    })
}

/// Le minimum conventionnel d'une ligne (`minimum_du_metier`), pour le contrat de la paie : un salarie en alternance
/// n'en a que sa part (`droit::alternance::Minimum::part_du_conventionnel`), ou aucune.
fn minimum_dans(cx: &Cx, l: &LigneBrut, saisie: Option<&crate::LignePaie>) -> R<Result<Option<Minimum>, Echec>> {
    use crate::apprentissage::MinimumDuContrat;
    match crate::apprentissage::minimum(&cx.paie.engagement, cx.fiche.date_naissance.dite())? {
        // `sous_le_smic` demande la naissance ; un salaire coupe en deux se compare periode par periode (`avertissements`).
        MinimumDuContrat::NaissanceInconnue(_) | MinimumDuContrat::FinDansLeMois => Ok(Ok(None)),
        MinimumDuContrat::DeLAlternance(a) => match a.part_du_conventionnel {
            None => Ok(Ok(None)),
            Some(part) => Ok(minimum_du_metier(cx, l, saisie)?.map(|m| {
                m.map(|m| Minimum { montant: part_du_minimum(cx, &a, part, &m), quoi: format!("{} pour ce contrat d'alternance ; {}", socle::texte::pourcent(part), m.quoi), ..m })
            })),
        },
        MinimumDuContrat::SansAlternance => minimum_du_metier(cx, l, saisie),
    }
}

/// La `part` que l'alternance `a` prend du minimum conventionnel `m`, majoree quand elle l'est : le plafond d'une majoration est un SMIC,
/// que seul un minimum a l'heure se compare.
fn part_du_minimum(cx: &Cx, a: &droit::alternance::Minimum, part: Taux, m: &Minimum) -> ParUnite {
    match (&a.majoree, m.montant) {
        (Some(majoree), ParUnite::Heure(horaire)) => ParUnite::Heure(majoree.du_conventionnel(part, horaire, cx.paie.smic)),
        (Some(_), _) | (None, _) => m.montant.fois_taux(part).au_centime(),
    }
}

/// Le minimum d'une ligne que donne le plancher `p` (`Cx::plancher_de`, `Cx::plancher_administratif`) ;
/// `Ok(Err)` : il lui manque une case que seule la compagnie dit ; une panne remonte.
fn minimum_du_plancher(p: R<Option<Plancher>>) -> R<Result<Option<Minimum>, Echec>> {
    let p = match p {
        Ok(p) => p,
        Err(e) if e.manque_une_case() => return Ok(Err(e)),
        Err(e) => return Err(e),
    };
    let Some(p) = p else { return Ok(Ok(None)) };
    Ok(Ok(Some(Minimum { montant: p.montant, quoi: p.quoi, sources: p.sources })))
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

/// Le minimum conventionnel de la ligne `i` de la remuneration de cette paie, tel que `avertissements` le compare.
/// `Ok(Err)` : ce qui lui manque et que seule la compagnie dit (`minimum_dans`), que l'avertissement de la ligne demande.
pub(crate) fn minimum_de_la_ligne(ctx: &Contexte, paie: &Paie, i: usize) -> R<Result<Option<Minimum>, Echec>> {
    let Some(l) = paie.remuneration.get(i) else { return Ok(Ok(None)) };
    let saisie = saisies_de(paie)[i];
    // Sans convention ni metier au catalogue (`avec_cx`), aucun minimum.
    Ok(match avec_cx(ctx, paie, |cx| minimum_dans(cx, l, saisie).map(Some))? {
        Some(m) => m,
        None => Ok(None),
    })
}

/// CE QUE LA LIGNE `l` PAIE DE CE QUE LE MINIMUM `p` COMPARE : a l'heure, ou le prix de son unite (un cachet, un service,
/// une journee se paient a l'unite). Un repas ou une nuitee dont la part au-dela de la limite s'est detachee
/// (`crate::frais_au_dela`) paie le taux saisi, pas sa part sous la limite.
fn paye_de_la_ligne(p: &Minimum, l: &LigneBrut, saisie: Option<&crate::LignePaie>) -> Option<ParUnite> {
    match p.montant.unite() {
        Unite::Heure => paye_a_l_heure(l).map(ParUnite::Heure),
        _ => taux_de_la_ligne(l, saisie),
    }
}

/// Le prix d'une unite de la ligne `l` : celui que sa saisie dit (`Marques::taux_saisi`), sinon le sien.
fn taux_de_la_ligne(l: &LigneBrut, saisie: Option<&crate::LignePaie>) -> Option<ParUnite> {
    let sien = l.paiement.taux().par_unite()?;
    match saisie.and_then(|s| s.marques()).and_then(|m| m.taux_saisi) {
        Some(saisi) => sien.unite().prix(saisi),
        None => Some(sien),
    }
}

/// LA LIGNE `i` DE CETTE PAIE NE PAIE-T-ELLE PAS PLUS QUE SON MINIMUM, celui de la convention (`minimum_de_la_ligne`) ou
/// le SMIC de ses heures faites (`sous_le_smic`) ? Au centime ; une ligne sans minimum qui se lise : non.
pub(crate) fn au_plus_le_minimum(ctx: &Contexte, paie: &Paie, i: usize) -> R<bool> {
    let Some(l) = paie.remuneration.get(i) else { return Ok(false) };
    let au_forfait = ctx.lu.catalogues()?.rubrique(&l.code, &ctx.lue_au)?.heures_forfait.is_some();
    if !au_forfait {
        let smic = ctx.smic(&paie.engagement.periode_payee()?.fin())?;
        if paye_a_l_heure(l).is_some_and(|x| x <= smic) {
            return Ok(true);
        }
    }
    let Ok(Some(p)) = minimum_de_la_ligne(ctx, paie, i)? else { return Ok(false) };
    Ok(paye_de_la_ligne(&p, l, saisies_de(paie)[i]).is_some_and(|x| x <= p.montant))
}

/// LE PLANCHER DES CACHETS DE LA CONVENTION, pour un cachet qu'elle ne fixe pas au metier de la ligne : le plus bas des
/// cachets qu'elle fixe, toutes ses grilles comprises, au montant de la grille qui lie la compagnie (`Cx::grille`) :
/// chaque minimum qu'elle fixe a une rubrique declaree en cachets (`droit::catalogue::Rubrique::declaree_en`), pour un
/// metier qu'elle releve (`metiers` de la table), dans l'annexe de la compagnie, ou dans toutes quand elle ne la dit
/// pas ; chacun de leurs minimums peut valoir (le plus bas), ceux d'une representation comme ceux d'une repetition ou
/// d'un service isole. Son montant, et pour qui le texte le fixe, tel que la phrase le dit : le metier (et son annexe,
/// quand la partie en est une ; une autre partie porte le nom du metier). Rien : la convention ne fixe aucun cachet, ou
/// l'un de ces minimums n'a pas de montant qui se lise (le plus bas ne se sait pas). Un minimum de journee en plusieurs
/// cachets n'y entre pas (`RubriqueDeLAnnexe::minimum_pour`) : le texte ne fixe que leur somme, et la part d'un cachet
/// n'est pas un minimum qu'il ecrit. Un tarif qu'un minimum reprend se lit au premier jour du mois ; `Ok(Err)` : ce que
/// la compagnie a pose empeche de le lire, et l'avertissement le dit.
fn plancher_des_cachets(cx: &Cx) -> R<Result<Option<(Par<Montant, Cachets>, String)>, Echec>> {
    let Some(c) = cx.t.convention(cx.idcc) else { return Ok(Ok(None)) };
    let mut en_cachets: std::collections::BTreeMap<RegleDeRubrique, bool> = std::collections::BTreeMap::new();
    let mut le_plus_bas: Option<(Par<Montant, Cachets>, &droit::minima::MetierDansLAnnexe)> = None;
    for a in c.metiers.iter().flatten().flat_map(|m| m.annexes_de(cx.annexe.as_ref())) {
        for r in &a.rubriques {
            let declaree = match en_cachets.get(&r.rubrique) {
                Some(d) => *d,
                None => {
                    let d = cx.ctx.lu.catalogues()?.rubrique(r.rubrique.code(), &cx.ctx.lue_au)?.declaree_en() == Some(droit::catalogue::DeclareeEn::Cachets);
                    en_cachets.insert(r.rubrique.clone(), d);
                    d
                }
            };
            if !declaree {
                continue;
            }
            let tarifs = match tarifs_repris(&LuPour::Compagnie(cx.ctx), &r.minima, Some(&cx.mois.premier_jour()))? {
                Ok(t) => t,
                Err(e) => return Ok(Err(e)),
            };
            // Un minimum sans montant qui se lise peut valoir : le plus bas ne se sait plus, aucun plancher ne s'annonce
            // (regle 6 bis : l'avertissement ne sonne qu'au plus bas), comme `minimum_pour`.
            if r.sans_montant_qui_peut_valoir(None, None, cx.grille, tarifs.as_ref())?.is_some() {
                return Ok(Ok(None));
            }
            let montant = match r.minimum_pour(None, None, cx.grille, None, tarifs.as_ref())? {
                droit::minima::LePlusBas::Vaut((_, montant, _)) => match montant.par_cachet() {
                    Some(cachet) => cachet,
                    None => continue,
                },
                droit::minima::LePlusBas::Aucun => continue,
                // Un cachet dont le palier compte les heures d'un contrat : sans contrat, le plus bas ne se sait pas.
                droit::minima::LePlusBas::NeSeComptePas(_) => return Ok(Ok(None)),
            };
            if le_plus_bas.as_ref().is_none_or(|(x, _)| montant < *x) {
                le_plus_bas = Some((montant, a));
            }
        }
    }
    let Some((montant, a)) = le_plus_bas else { return Ok(Ok(None)) };
    Ok(Ok(Some((montant, pour_le_metier(c, a)?))))
}

/// Pour qui la convention `c` fixe un minimum de son releve, tel que la phrase d'un plancher le dit : le metier, et son
/// annexe quand la partie en est une (une autre partie porte le nom du metier).
fn pour_le_metier(c: &Convention, a: &droit::minima::MetierDansLAnnexe) -> R<String> {
    Ok(match a.annexe.annexe() {
        Some(_) => format!("le métier {}, {}", a.nom, c.partie_dite(&a.annexe)?),
        None => format!("le métier {}", a.nom),
    })
}

/// L'AVERTISSEMENT D'UN CACHET SOUS LE PLANCHER DES CACHETS DE LA CONVENTION (`plancher_des_cachets`), pour une ligne
/// declaree en cachets (`droit::catalogue::Rubrique::declaree_en`) a laquelle la convention ne fixe aucun minimum : il
/// dit d'ou vient le plancher, et demande, sans refuser, au niveau de ce qui vient de la convention (`a_verifier`).
/// Rien pour une autre ligne, ou au-dessus du plancher.
fn sous_le_plancher_des_cachets(cx: &Cx, l: &LigneBrut, designation: &str, saisie: Option<&crate::LignePaie>) -> R<Option<Avis>> {
    if cx.ctx.lu.catalogues()?.rubrique(&l.code, &cx.ctx.lue_au)?.declaree_en() != Some(droit::catalogue::DeclareeEn::Cachets) {
        return Ok(None);
    }
    let Some(paye) = taux_de_la_ligne(l, saisie).and_then(ParUnite::par_cachet) else { return Ok(None) };
    let (montant, pour) = match plancher_des_cachets(cx)? {
        Ok(Some(p)) => p,
        Ok(None) => return Ok(None),
        Err(manque) => return Ok(Some(ne_se_compare_pas(cx, designation, &manque)?)),
    };
    if paye >= montant {
        return Ok(None);
    }
    Ok(Some(
        Avis::info(dit!("{} : {} le cachet, sous le plus petit cachet de votre convention, {}.", designation, euros(paye), euros(montant)), cx.selon(&[])?)
            .en_detail(detail!("Votre convention ne fixe pas de cachet à ce métier. Le plus petit qu'elle fixe est pour {}.", pour)),
    ))
}

/// L'AVIS D'UNE LIGNE DONT LE MINIMUM NE SE COMPARE PAS (`designation` : la ligne, et ses jours quand il ne vaut que
/// pour eux) : il lui manque ce que seule la compagnie dit (`manque`) ; la ligne le demande, et elle seule : une aide ne
/// ferme pas le mois.
fn ne_se_compare_pas(cx: &Cx, designation: &str, manque: &Echec) -> R<Avis> {
    Ok(Avis::info(dit!("{} : son minimum conventionnel attend une précision. {}", designation, manque.phrase), cx.selon(&[])?))
}

/// Des jours tels qu'une phrase les dit (`avant`, puis `dernier`) : « le 11/10/2026 », « les 11/10/2026, 12/10/2026 et
/// 13/10/2026 ».
fn jours_dits(avant: &[Jour], dernier: &Jour) -> String {
    if avant.is_empty() {
        return format!("le {}", dernier.jj_mm_aaaa());
    }
    let avant: Vec<String> = avant.iter().map(|j| j.jj_mm_aaaa()).collect();
    format!("les {} et {}", avant.join(", "), dernier.jj_mm_aaaa())
}

/// UN JOUR DE LA CARTE DONT LES CACHETS SONT CEUX D'UNE JOURNEE QUE LA CONVENTION PAIE EN PLUSIEURS CACHETS ENSEMBLE
/// (`droit::minima::JourneeEnCachets::paie`) : son jour, ses cachets et ce qu'ils paient ensemble, les lignes (leur rang
/// dans la remuneration) qui les paient, et le plus bas de ce que la convention permet pour eux ce jour-la
/// (`minimum_du_jour`, `plancher_du_jour`) : `Ok(None)`, le plus bas ne se sait pas et rien ne sonne ; `Err`, ce que la
/// compagnie a pose empeche de lire un tarif, et l'avis le dit, avec le jour et les lignes. `du_metier` : la convention
/// fixe ce minimum au metier ; sinon, c'est le plus petit qu'elle fixe a un autre.
struct JourneeDeLaCarte {
    jour: Jour,
    cachets: Cachets,
    paye: Montant,
    lignes: BTreeSet<usize>,
    minimum: Result<Option<Minimum>, Echec>,
    du_metier: bool,
}

/// LES JOURS DE LA CARTE DONT LES CACHETS SONT CEUX D'UNE JOURNEE QUE LA CONVENTION PAIE EN PLUSIEURS CACHETS ENSEMBLE :
/// un jour ou les lignes de la carte paient exactement les cachets qu'un minimum de journee nomme
/// (`droit::minima::JourneeEnCachets::paie`), dans ce que la convention releve pour le metier (`minimum_du_jour`), ou,
/// pour un metier qu'elle ne releve pas, dans toute la convention (`plancher_du_jour`, la regle du plancher des
/// cachets) : la somme de ces cachets, et le plus bas de ce que la convention permet pour eux ce jour-la. Un jour d'un
/// seul cachet, un jour dont une ligne ne dit pas ses cachets ou son taux, un jour dont les cachets ne sont ceux
/// d'aucune journee, une ligne que rien ne rattache a sa saisie (`saisies_de`, sans jours) n'en font pas : leurs cachets
/// se comparent chacun au minimum d'un cachet (`minimum_dans`) ou au plancher des cachets. Un cachet dont la grille fixe
/// un salaire minimum JOURNALIER (3241, liste 2 ; 2642, categorie C) fait toujours une journee : tout ce que ses cachets
/// paient ce jour-la s'y compare, un cachet ou plusieurs.
fn journees_de_la_carte(cx: &Cx, paie: &Paie) -> R<Vec<JourneeDeLaCarte>> {
    let c = cx.t.convention(cx.idcc).ok_or_else(|| manque(&cx.idcc.to_string()))?;
    // Les parties ou un minimum de journee peut valoir : celles que la convention releve pour le metier, ou, sans releve,
    // celles de tous les metiers qu'elle releve (le plancher des cachets) ; aucune journee : rien a regrouper.
    let a_des_journees = |a: &droit::minima::MetierDansLAnnexe| a.rubriques.iter().any(|r| r.minima.iter().any(|m| m.journee.is_some()));
    let des_journees = match &cx.releve {
        Some(releve) => releve.annexes_de(cx.annexe.as_ref()).any(a_des_journees),
        None => c.metiers.iter().flatten().flat_map(|m| m.annexes_de(cx.annexe.as_ref())).any(a_des_journees),
    };
    // Le salaire minimum journalier de chaque ligne payee en cachets, quand sa grille en fixe un.
    let mut journaliers: BTreeMap<usize, Minimum> = BTreeMap::new();
    for (i, (l, saisie)) in paie.remuneration.iter().zip(saisies_de(paie)).enumerate() {
        if !matches!(l.paiement.quantite(), Some(QuantiteDeLigne::Cachets(_))) {
            continue;
        }
        if let Some(m) = minimum_dans(cx, l, saisie)?.ok().flatten().filter(|m| m.montant.unite() == Unite::Jour) {
            journaliers.insert(i, m);
        }
    }
    if !des_journees && journaliers.is_empty() {
        return Ok(Vec::new());
    }
    // Les cachets de chaque jour de la carte : par rubrique, leur nombre et ce qu'ils paient, et les lignes qui les
    // paient ; un jour qu'une ligne ne dit pas en entier ne se compte pas (`None`).
    type DuJour = Option<(BTreeMap<RegleDeRubrique, Cachets>, Montant, BTreeSet<usize>)>;
    let mut jours: BTreeMap<Jour, DuJour> = BTreeMap::new();
    for (i, (l, saisie)) in paie.remuneration.iter().zip(saisies_de(paie)).enumerate() {
        let Some(saisie) = saisie else { continue };
        if !matches!(l.paiement.quantite(), Some(QuantiteDeLigne::Cachets(_))) {
            continue;
        }
        let r = cx.ctx.lu.catalogues()?.rubrique(&l.code, &cx.ctx.lue_au)?;
        // Sans releve pour le metier, le jour ne lit que le plancher des cachets : un cachet que la convention compare
        // autrement (`minimum_dans`) ne s'y compte pas, et son jour non plus.
        let se_compte = cx.releve.is_some() || journaliers.contains_key(&i) || (matches!(minimum_dans(cx, l, Some(saisie))?, Ok(None)) && r.declaree_en() == Some(droit::catalogue::DeclareeEn::Cachets));
        let taux = taux_de_la_ligne(l, Some(saisie)).and_then(ParUnite::par_cachet);
        let quantites = saisie.quantites_des_jours(r.unite);
        for (k, d) in saisie.dates().iter().enumerate() {
            let entree = jours.entry(d.jour()).or_insert_with(|| Some((BTreeMap::new(), Montant::ZERO, BTreeSet::new())));
            let q = quantites.as_ref().and_then(|q| q.get(k).copied().flatten());
            match (entree.as_mut(), q, taux) {
                (Some((par_rubrique, paye, lignes)), Some(QuantiteDeLigne::Cachets(n)), Some(taux)) if se_compte => {
                    *par_rubrique.entry(r.regle()).or_insert(Cachets::ZERO) += n;
                    *paye += taux * n;
                    lignes.insert(i);
                }
                _ => *entree = None,
            }
        }
    }
    let mut out = Vec::new();
    for (jour, du_jour) in jours {
        let Some((par_rubrique, paye, lignes)) = du_jour else { continue };
        let journalier = plus_bas(lignes.iter().filter_map(|i| journaliers.get(i)).collect(), |m| m.montant).cloned();
        let du_metier = journalier.is_some() || cx.releve.is_some();
        let minimum = match (journalier, &cx.releve) {
            (Some(m), _) => Some(Ok(Some(m))),
            (None, Some(releve)) => minimum_du_jour(cx, c, releve, &par_rubrique, &jour)?,
            (None, None) => plancher_du_jour(cx, c, &par_rubrique)?,
        };
        let Some(minimum) = minimum else { continue };
        let mut cachets = Cachets::ZERO;
        for n in par_rubrique.values() {
            cachets += *n;
        }
        out.push(JourneeDeLaCarte { jour, cachets, paye, lignes, minimum, du_metier });
    }
    Ok(out)
}

/// LE PLUS BAS DE CE QUE LA CONVENTION `c` PERMET POUR CES CACHETS D'UN JOUR (`cachets`, par rubrique), pour un metier
/// qu'elle releve (`releve`), sous chaque lecture que le texte permet (regle 6 bis : l'avertissement ne sonne que quand
/// c'est surement trop bas) : sur chaque partie qui vaut (`MetierDansLaConvention::annexes_de` : celle de la compagnie,
/// ou toutes celles qui nomment le metier), sa journee quand elle en fixe une pour ces cachets
/// (`MetierDansLAnnexe::journee_pour`, son palier et l'abattement de la categorie du salarie comme pour un cachet), sinon
/// la somme du plus bas de chacun de ces cachets chez elle (`minimum_de_la_rubrique`, comme un cachet seul) ; une partie
/// qui ne fixe pas de minimum a l'un d'eux ne dit rien de ce jour, comme elle ne dit rien de ce cachet seul
/// (`Cx::minimum_releve`). Rien : aucune partie ne fixe de journee pour ces cachets, qui se comparent chacun.
/// `Ok(None)` : l'un des minimums qui peuvent valoir n'a pas de montant qui se lise, le plus bas ne se sait pas
/// (`journee_sans_montant_qui_peut_valoir`, `sans_montant_qui_peut_valoir`). `Err` : ce que la compagnie a pose
/// empeche de lire un tarif que l'un d'eux reprend (`tarifs_repris`, lu au jour).
fn minimum_du_jour(cx: &Cx, c: &Convention, releve: &droit::minima::MetierDansLaConvention, cachets: &BTreeMap<RegleDeRubrique, Cachets>, jour: &Jour) -> R<Option<Result<Option<Minimum>, Echec>>> {
    let compte = Some(&cx.compte);
    // Le salarie, tel qu'une condition de grille le lit (la categorie dont un abattement depend), et ce que sa fiche dit
    // de ce qu'un minimum attend d'elle, comme pour un cachet.
    let salarie = cx.salarie()?;
    let est = |c: droit::minima::Conditions| salarie.conditions(c);
    let dite = |si: &droit::minima::SiSalarie| salarie.dite(si);
    let fiche: Option<droit::minima::FicheLue> = Some(&dite);
    if !releve.annexes_de(cx.annexe.as_ref()).any(|a| a.journees_qui_peuvent_valoir(cachets, compte, fiche, cx.grille).next().is_some()) {
        return Ok(None);
    }
    let mut le_plus_bas: Option<Minimum> = None;
    'parties: for a in releve.annexes_de(cx.annexe.as_ref()) {
        let tarifs = match tarifs_repris(&LuPour::Compagnie(cx.ctx), a.rubriques.iter().flat_map(|r| &r.minima), Some(jour))? {
            Ok(t) => t,
            Err(e) => return Ok(Some(Err(e))),
        };
        if a.journee_sans_montant_qui_peut_valoir(cachets, compte, fiche, cx.grille, tarifs.as_ref())?.is_some() {
            return Ok(Some(Ok(None)));
        }
        // Les passages qui le fixent : ceux du minimum de la journee, ou, cachet par cachet, ceux du premier.
        let (montant, ce_qui_vaut, premier) = match a.journee_pour(cachets, compte, fiche, cx.grille, Some(&est), tarifs.as_ref())? {
            droit::minima::LePlusBas::Vaut((r, m, montant, abattement)) => (montant, format!("{} : {}", r.nom, dit_abattu(m, abattement)), minimum_lu(cx.grille, m, montant, dit_abattu(m, abattement), Some(&est))?),
            droit::minima::LePlusBas::NeSeComptePas(m) => return Ok(Some(Err(palier_qui_ne_se_compte_pas(m)))),
            droit::minima::LePlusBas::Aucun => {
                let mut somme = Montant::ZERO;
                let mut dits = Vec::new();
                let mut premier = None;
                for (code, n) in cachets {
                    let Some(r) = a.rubrique(code) else { continue 'parties };
                    match minimum_de_la_rubrique(&LuPour::Compagnie(cx.ctx), cx.grille, r, compte, fiche, Some(jour), Some(&est))? {
                        Ok(Some(lu)) => {
                            let Some(cachet) = lu.montant.par_cachet() else { continue 'parties };
                            somme += cachet * *n;
                            dits.push(if *n == Cachets::UN {
                                format!("{} : {}, {}", r.nom, lu.dit, euros(cachet))
                            } else {
                                format!("{} x {} : {}, {}", virgule(*n), r.nom, lu.dit, euros(cachet))
                            });
                            premier.get_or_insert(lu);
                        }
                        Ok(None) if r.sans_montant_qui_peut_valoir(compte, fiche, cx.grille, tarifs.as_ref())?.is_some() => return Ok(Some(Ok(None))),
                        Ok(None) => continue 'parties,
                        Err(e) => return Ok(Some(Err(e))),
                    }
                }
                let Some(premier) = premier else { continue };
                (ParUnite::Jour(somme.par(NonNul::une())), format!("ses cachets un à un : {}", dits.join(" + ")), premier)
            }
        };
        if le_plus_bas.as_ref().is_none_or(|x| montant < x.montant) {
            let texte = cx.texte_qui_fixe(&premier)?;
            le_plus_bas = Some(Minimum { montant, quoi: format!("CCN {}, {} ({}), {}", cx.idcc, c.partie_dite(&a.annexe)?, texte, ce_qui_vaut), sources: premier.sources });
        }
    }
    Ok(Some(Ok(le_plus_bas)))
}

/// LE PLANCHER DE CES CACHETS D'UN JOUR (`cachets`, par rubrique), pour un metier que la convention `c` ne releve pas
/// (regle 8, `plancher_des_cachets`) : quand ils sont ceux d'une journee qu'elle fixe a l'un des metiers qu'elle releve
/// (dans l'annexe de la compagnie, ou dans toutes quand elle ne la dit pas), le plus bas de ces journees et de ces
/// cachets chacun au plancher des cachets, comme `minimum_du_jour` sur chaque lecture. Rien : aucune journee de la
/// convention ne paie ces cachets, qui se comparent chacun au plancher. `Ok(None)` : un minimum qui peut valoir n'a pas
/// de montant qui se lise, ou le plancher des cachets ne se sait pas. `Err` : ce que la compagnie a pose empeche de lire
/// un tarif.
fn plancher_du_jour(cx: &Cx, c: &Convention, cachets: &BTreeMap<RegleDeRubrique, Cachets>) -> R<Option<Result<Option<Minimum>, Echec>>> {
    let parties: Vec<&droit::minima::MetierDansLAnnexe> = c.metiers.iter().flatten().flat_map(|m| m.annexes_de(cx.annexe.as_ref())).filter(|a| a.journees_qui_peuvent_valoir(cachets, None, None, cx.grille).next().is_some()).collect();
    if parties.is_empty() {
        return Ok(None);
    }
    // Comme le plancher des cachets, les tarifs se lisent au premier jour du mois, sans compte ni salarie.
    let jour = cx.mois.premier_jour();
    let mut le_plus_bas: Option<Minimum> = None;
    for a in parties {
        let tarifs = match tarifs_repris(&LuPour::Compagnie(cx.ctx), a.rubriques.iter().flat_map(|r| &r.minima), Some(&jour))? {
            Ok(t) => t,
            Err(e) => return Ok(Some(Err(e))),
        };
        if a.journee_sans_montant_qui_peut_valoir(cachets, None, None, cx.grille, tarifs.as_ref())?.is_some() {
            return Ok(Some(Ok(None)));
        }
        let (r, m, montant) = match a.journee_pour(cachets, None, None, cx.grille, None, tarifs.as_ref())? {
            droit::minima::LePlusBas::Vaut((r, m, montant, _)) => (r, m, montant),
            droit::minima::LePlusBas::Aucun => continue,
            // Une journee dont le palier compte les heures d'un contrat : sans contrat, le plus bas ne se sait pas.
            droit::minima::LePlusBas::NeSeComptePas(_) => return Ok(Some(Ok(None))),
        };
        if le_plus_bas.as_ref().is_none_or(|x| montant < x.montant) {
            le_plus_bas = Some(Minimum { montant, quoi: format!("{} : {}, pour {}", r.nom, m.dit(), pour_le_metier(c, a)?), sources: cx.grille.passages_du_minimum(m, None)?.into_iter().cloned().collect() });
        }
    }
    let mut n = Cachets::ZERO;
    for x in cachets.values() {
        n += *x;
    }
    match plancher_des_cachets(cx)? {
        Ok(Some((montant, pour))) => {
            let somme = ParUnite::Jour((montant * n).par(NonNul::une()));
            if le_plus_bas.as_ref().is_none_or(|x| somme < x.montant) {
                le_plus_bas = Some(Minimum { montant: somme, quoi: format!("chaque cachet au cachet minimum, {}, pour {}", euros(montant), pour), sources: Vec::new() });
            }
        }
        Ok(None) => return Ok(Some(Ok(None))),
        Err(e) => return Ok(Some(Err(e))),
    }
    Ok(Some(Ok(le_plus_bas)))
}

/// Les lignes de cette paie payees sous un minimum conventionnel : une phrase
/// par ligne fautive, qui dit le paye, le minimum, et la grille lue. Un cachet que la convention ne fixe pas au metier
/// se compare au plancher des cachets de la convention (`sous_le_plancher_des_cachets`). Un jour dont les cachets sont
/// ceux d'une journee que la convention paie en plusieurs cachets ensemble (`journees_de_la_carte`) se compare entier,
/// une phrase par jour fautif : la somme de ses cachets au plus bas de ce que la convention permet pour eux ce jour-la ;
/// ses cachets ne se comparent pas un par un, et une ligne qui a d'autres jours ne se compare que pour eux, en les
/// nommant (Leandre, 30/11/2026 : « voir s'il y a deux cachets dans la journée »).
pub(crate) fn avertissements(ctx: &Contexte, paie: &Paie) -> R<Vec<Avis>> {
    if matches!(crate::apprentissage::minimum(&paie.engagement, paie.salarie.date_naissance.dite())?, crate::apprentissage::MinimumDuContrat::FinDansLeMois) {
        let mut avis = Vec::new();
        for p in &paie.periodes {
            let mut p = p.clone();
            p.ecrire().compte_du_mois = paie.compte_du_mois.clone();
            avis.extend(avertissements(ctx, &p)?);
        }
        return Ok(dits_une_fois(avis));
    }
    let avis = avec_cx(ctx, paie, |cx| {
        let texte_source = cx.texte_de_la_grille()?;
        let mut avis = Vec::new();
        let journees = journees_de_la_carte(cx, paie)?;
        for j in &journees {
            let jour = j.jour.jj_mm_aaaa();
            let ses_cachets = if j.cachets == Cachets::UN { "le cachet".to_string() } else { format!("les {} cachets", virgule(j.cachets)) };
            match &j.minimum {
                Ok(Some(minimum)) if ParUnite::Jour(j.paye.par(NonNul::une())) < minimum.montant => avis.push(match j.du_metier {
                    true => a_verifier(
                        cx,
                        minimum,
                        dit!("Le {} : {} {}, sous le minimum de votre convention, {}.", jour, euros(j.paye), ses_cachets, euros(minimum.montant.dans_sa_case())),
                        &minimum.quoi,
                    )?,
                    // Un metier que la convention ne releve pas : le plancher des cachets, qui demande sans refuser.
                    false => Avis::info(
                        dit!("Le {} : {} {}, sous le plus petit que fixe votre convention, {}.", jour, euros(j.paye), ses_cachets, euros(minimum.montant.dans_sa_case())),
                        cx.selon(&minimum.sources)?,
                    )
                    .en_detail(detail!("Votre convention ne fixe pas de cachet à ce métier. Le montant lu : {}.", minimum.quoi)),
                }),
                Ok(_) => {}
                Err(manque) => {
                    let lignes: Vec<String> = j.lignes.iter().filter_map(|i| paie.remuneration.get(*i)).map(|l| l.designation()).collect();
                    avis.push(ne_se_compare_pas(cx, &format!("{}, le {}", lignes.join(", "), jour), manque)?);
                }
            }
        }
        for (i, (l, saisie)) in paie.remuneration.iter().zip(saisies_de(paie)).enumerate() {
            // Les jours ou les cachets de la ligne se comparent avec ceux de leur journee : la ligne ne se compare, cachet
            // par cachet, que pour ses autres jours, qu'elle nomme ; aucun autre : rien de plus a comparer.
            let en_journees: BTreeSet<Jour> = journees.iter().filter(|j| j.lignes.contains(&i)).map(|j| j.jour).collect();
            let designation = match saisie {
                Some(s) if !en_journees.is_empty() => {
                    let autres: Vec<Jour> = s.dates().iter().map(|d| d.jour()).filter(|d| !en_journees.contains(d)).collect::<BTreeSet<Jour>>().into_iter().collect();
                    let Some((dernier, avant)) = autres.split_last() else { continue };
                    format!("{}, {}", l.designation(), jours_dits(avant, dernier))
                }
                _ => l.designation(),
            };
            let p = match minimum_dans(cx, l, saisie)? {
                Ok(Some(p)) => p,
                Ok(None) => {
                    avis.extend(sous_le_plancher_des_cachets(cx, l, &designation, saisie)?);
                    continue;
                }
                Err(manque) => {
                    avis.push(ne_se_compare_pas(cx, &designation, &manque)?);
                    continue;
                }
            };
            let Some(paye) = paye_de_la_ligne(&p, l, saisie) else { continue };
            // D'ou vient le minimum : un minimum releve pour le metier cite son texte (`minimum_releve`) ; un autre, le
            // texte de la grille.
            let cite = if cx.releve.is_some() { p.quoi.clone() } else { format!("{} ; {}", p.quoi, texte_source) };
            let unite = match p.montant.unite() {
                // Une grille a l'unite : le taux de la ligne contre le montant de la grille.
                Unite::Jour | Unite::Semaine | Unite::Mois | Unite::Forfait | Unite::Pourcentage => {
                    let regle = cx.regles.de(&l.code);
                    if regle == JOURNEE {
                        "la journée"
                    } else if regle == SEMAINE {
                        "la semaine"
                    } else if regle == crate::conges::MOIS_PAYE {
                        "le mois"
                    } else {
                        "l'unité"
                    }
                }
                Unite::Heure => "l'heure",
                Unite::Cachet => "le cachet",
                Unite::Service => "le service",
            };
            if paye < p.montant {
                avis.push(a_verifier(
                    cx,
                    &p,
                    dit!("{} : {} {}, sous le minimum de votre convention, {}.", designation, euros(paye.dans_sa_case()), unite, euros(p.montant.dans_sa_case())),
                    &cite,
                )?);
            }
        }
        Ok(Some(avis))
    })?;
    // Sans convention ni metier au catalogue, rien a dire.
    Ok(dits_une_fois(avis.into_iter().flatten()))
}

/// LA MEME PHRASE SE DIT UNE FOIS : un frais se paie en plusieurs lignes, une par limite ou par facture de ses jours
/// (`crate::frais_au_dela`), et un mois d'apprenti en plusieurs periodes.
fn dits_une_fois(avis: impl IntoIterator<Item = Avis>) -> Vec<Avis> {
    let mut dits: Vec<Avis> = Vec::new();
    for a in avis {
        if !dits.contains(&a) {
            dits.push(a);
        }
    }
    dits
}

/// UNE LIGNE DE SALAIRE DONT UNE DATE EST UNE FETE QUE LA LOI REND CHOMEE (`droit::feries::chome_de_droit` : le 1er
/// mai) : une information sur la carte, chiffree pour cette ligne, rien de pre-rempli ni de refuse (Leandre, 29/11/2026 :
/// « Oui gris quand 1er mai », « Avertissement sans pré-rempli »). La loi vise tout salarie occupe ce jour (L3133-6) :
/// toute ligne payee au temps, en cachets, en heures, a la journee (`Rubrique::declaree_en`). Elle dit chaque regle que
/// la convention du contrat releve pour le metier de la paie et cette rubrique, dans l'annexe de la compagnie ou, sans
/// elle, dans toutes (`RegleDeLAnnexe::chome_de_droit`), puis le salaire d'une unite de la ligne, auquel l'indemnite que
/// ces textes nomment est egale ; chaque passage cite est un lien a part, resolu ici (`droit::source::lus`) : ce que la
/// loi dit de ce jour et du salarie qui y travaille (`chome` et `si_travaille` de `feries-base.json`), puis ceux de chaque
/// regle.
/// Une ligne qu'on ne rattache pas a sa saisie (`saisies_de`) n'a pas ses dates : rien.
pub(crate) fn jours_chomes_de_droit_travailles(ctx: &Contexte, paie: &Paie) -> R<Vec<Avis>> {
    let mut avis = Vec::new();
    for (l, saisie) in paie.remuneration.iter().zip(saisies_de(paie)) {
        let Some(saisie) = saisie else { continue };
        let rub = ctx.lu.catalogues()?.rubrique(&l.code, &ctx.lue_au)?;
        if rub.declaree_en().is_none() {
            continue;
        }
        let mut jours: Vec<Jour> = saisie.dates().iter().map(|d| d.jour()).collect();
        jours.sort();
        jours.dedup();
        for jour in jours {
            let Some((fete, chome)) = droit::feries::chome_de_droit(&jour)? else { continue };
            let mut plus = Vec::new();
            // Chaque passage cite est un lien a part de la phrase, comme dans l'aide d'une ligne : d'abord ce que la loi
            // dit de ce jour et du salarie qui y travaille, lu au chargement des feries (`droit::source::Fondement`).
            let mut selon = Selon::from(&chome.dit).avec(&chome.si_travaille);
            // Ce que la convention du contrat releve pour ce metier et cette rubrique, ce jour-la : chaque regle dans la
            // phrase, chacun de ses passages en lien.
            let de_la_convention = avec_cx(ctx, paie, |cx| {
                let Some(releve) = &cx.releve else { return Ok(None) };
                let mut dits = Vec::new();
                let mut passages = Vec::new();
                let mut dire = |ou: String, g: &droit::minima::RegleDeLAnnexe| -> R<()> {
                    dits.push(format!("{} {}", ou, g.dit.dite(cx.grille)?));
                    passages.extend(g.passages(cx.grille)?.into_iter().cloned());
                    Ok(())
                };
                // Ce que les clauses generales fixent a chaque personnel dont est le metier, une fois, sous son libelle ;
                // puis chaque annexe, ce qu'elle fixe au metier, puis a chaque personnel dont il est, sous le libelle
                // que l'aide lui donne (`RubriqueDUnPersonnel::libelle_dans_l_annexe`).
                let regle = rub.regle();
                for r in releve.generales_de(&regle) {
                    for g in r.regles.iter().filter(|g| g.chome_de_droit) {
                        dire(r.libelle_dans_la_convention(), g)?;
                    }
                }
                for a in releve.annexes_de(cx.annexe.as_ref()) {
                    let partie = cx.partie_dite(&a.annexe)?;
                    for r in a.rubriques.iter().filter(|r| r.rubrique == regle) {
                        for g in r.regles.iter().filter(|g| g.chome_de_droit) {
                            dire(format!("Convention, {} ({}) :", partie, a.nom), g)?;
                        }
                        for p in &r.du_personnel {
                            for g in p.regles.iter().filter(|g| g.chome_de_droit) {
                                dire(format!("Convention, {}. {}", partie, p.libelle_dans_l_annexe()), g)?;
                            }
                        }
                    }
                }
                Ok((!dits.is_empty()).then_some((dits, passages)))
            })?;
            if let Some((dits, passages)) = de_la_convention {
                plus.extend(dits);
                selon = passages.iter().fold(selon, |s, x| s.avec(x));
            }
            // Le salaire d'une unite de ce jour : un cachet, une heure, une journee, un service ; une semaine ou un mois
            // n'est pas le salaire d'un jour.
            let unite = rub.unite;
            let du_jour = matches!(unite, droit::catalogue::Unite::Cachet | droit::catalogue::Unite::Heure | droit::catalogue::Unite::Jour | droit::catalogue::Unite::Service);
            let saisi = saisie.marques().and_then(|m| m.taux_saisi);
            if let (true, Some(prix)) = (du_jour, saisi.or(l.paiement.taux().par_unite().map(ParUnite::dans_sa_case))) {
                plus.push(format!("Pour cette ligne, l'indemnité égale au salaire de ce jour est de {} par {}.", euros(prix), unite));
            }
            avis.push(Avis::info(dit!("{} : le {} ({}) est chômé, et son travail se paie en plus.", l.designation(), jour.jj_mm_aaaa(), fete), selon).en_detail(detail!("{}", plus.join("\n"))));
        }
    }
    Ok(avis)
}

/// Les lignes de cette paie payees sous le SMIC horaire. Le SMIC est la loi :
/// aucune convention, aucun statut, aucun catalogue de metiers n'entre ici.
/// Les lignes visees portent des heures reellement faites (pas un forfait) ;
/// la comparaison porte sur le total, pas sur un taux reconstitue.
pub(crate) fn sous_le_smic(ctx: &Contexte, paie: &Paie) -> R<Vec<Avis>> {
    // Un stagiaire n'est pas un salarie : son minimum est celui de sa gratification (`stage::lignes_du_mois`).
    if paie.engagement.nat()?.stage() {
        return Ok(Vec::new());
    }
    let naissance = paie.salarie.date_naissance.dite();
    if matches!(crate::apprentissage::minimum(&paie.engagement, naissance)?, crate::apprentissage::MinimumDuContrat::FinDansLeMois) {
        let mut avis = Vec::new();
        for p in &paie.periodes {
            avis.extend(sous_le_smic(ctx, p)?);
        }
        return Ok(avis);
    }
    let jour = paie.engagement.periode_payee()?.fin();
    let loi = &droit::avis::textes()?.le_smic_vaut_pour_tous;
    let smic = ctx.smic(&jour)?;
    use crate::apprentissage::MinimumDuContrat;
    let alternance = match crate::apprentissage::minimum(&paie.engagement, paie.salarie.date_naissance.dite())? {
        MinimumDuContrat::DeLAlternance(a) => Some(a),
        MinimumDuContrat::SansAlternance | MinimumDuContrat::FinDansLeMois => None,
        MinimumDuContrat::NaissanceInconnue(selon) => {
            return Ok(vec![Avis::avertir(dit!("Renseignez sa date de naissance : son salaire minimum en dépend."), selon)]);
        }
    };
    let mut avis = Vec::new();
    for l in &paie.remuneration {
        let heures = l.heures_annexes;
        if heures <= socle::grandeurs::Heures::ZERO {
            continue;
        }
        if ctx.lu.catalogues()?.rubrique(&l.code, &ctx.lue_au)?.heures_forfait.is_some() {
            continue;
        }
        let du = match &alternance {
            Some(a) => (heures * smic).fois_taux(a.part_du_smic).au_centime(),
            None => (heures * smic).au_centime(),
        };
        let paye = l.montant;
        if paye >= du {
            continue;
        }
        if let Some(a) = &alternance {
            avis.push(
                Avis::avertir(dit!("{} : {}, sous le minimum d'un contrat en alternance. Il manque {}.", l.designation(), euros(paye), euros(du - paye)), &a.pourquoi)
                    .en_detail(detail!("Pour {} h, {}, son minimum est de {} du SMIC, soit {}.", virgule(heures.a_deux_decimales()), a.pourquoi.dit(), socle::texte::pourcent(a.part_du_smic), euros(du))),
            );
            continue;
        }
        avis.push(
            Avis::avertir(dit!("{} : {}, sous le SMIC. Il manque {}.", l.designation(), euros(paye), euros(du - paye)), loi).en_detail(detail!(
                "Au {}, le SMIC est de {} de l'heure : pour {} h, il faut {}.",
                jour.jj_mm_aaaa(),
                euros(smic),
                virgule(heures.a_deux_decimales()),
                euros(du)
            )),
        );
    }
    Ok(avis)
}

/// LE SMIC HORAIRE `smic` QUAND IL PASSE PAR-DESSUS LE MINIMUM `montant` QUE LA CONVENTION FIXE : le releve d'une convention ecrit ses minimums tels que le texte les dit, meme sous le SMIC, et
/// l'aide met par-dessus le SMIC du jour de la paie (`Contexte::smic_livre`, celui du calcul), pour toute convention (le SMIC vaut pour tous,
/// C. trav. L. 3231-2). Le SMIC horaire ne vise que des heures reellement faites, comme `sous_le_smic` : un minimum se
/// compare a lui quand l'unite de sa rubrique est l'heure ; un cachet (ses heures sont un forfait) jamais, et une
/// journee, une semaine ou un mois ne se ramene a l'heure qu'avec les heures de sa ligne, que l'aide d'une rubrique n'a
/// pas. Rien : le minimum n'est pas sous le SMIC, ou ne se compare pas a lui.
pub fn smic_par_dessus(montant: ParUnite, smic: Par<Montant, Heures>) -> Option<Par<Montant, Heures>> {
    montant.par_heure().filter(|m| *m < smic).map(|_| smic)
}

/// LES CASES DE LA FICHE D'UN SALARIE QUE LE MINIMUM DE SON METIER LIT, pour un engagement de metier `m` (le metier de
/// sa paie, `emplois::metier_paye`) a `jour` :
/// les memes chemins que `Cx::plancher_de` et `Cx::minimum_releve`, lus sans paie. Le poste depuis lequel la grille
/// administrative de la 3090 compte ses echelons (`echelon_3090`) ; chaque case qu'une grille ou une majoration qui vise
/// ce metier nomme (`anciennete`, `si_salarie` : l'experience de la 3241) ; et chaque case qu'un minimum releve pour ce
/// metier attend (`si_salarie` : l'echelon de la CCNEAC d'un emploi autre qu'artistique, art. X.4.1), ou qu'un
/// abattement nomme sur lui (`si_salarie` : l'artiste stagiaire de la CCNEAC).
/// Ce que la paie seule departage (la population, l'unite de la ligne, les conditions sur le spectacle et
/// l'entreprise) ne retire rien : une case que le calcul peut demander se montre. La fiche du salarie montre ces
/// cases-la, et seulement celles-la (`droit::fiche::Piece::Metier`, `routes::fiches::montres`) ; le calcul ne les lit
/// qu'avec la cle de la grille trouvee (`droit::minima::ParLaGrille`).
pub fn cases_du_metier(ctx: &Contexte, m: &emplois::Metier, jour: &Jour) -> R<BTreeSet<CasePieceSalarie>> {
    let mut lues = BTreeSet::new();
    let ent = ctx.entreprise_au(jour);
    let Some(idcc) = ent.idcc.dite() else { return Ok(lues) };
    let tab = table()?;
    let t: &Table = &tab;
    // L'organisation telle que la fiche l'ecrit (sa cle, `reconnaitre` a l'enregistrement) : montrer les cases d'un metier
    // ne demande aucun bareme ; seul le calcul des minima la reconnait dans celui de l'annee (`avec_cx`).
    let Some((grille, _, _)) = grille_au(t, idcc, ent.organisation_patronale.dite(), Some(*jour)) else { return Ok(lues) };
    let statut = m.statut();
    if *idcc == IDCC_3090 && statut == Statut::Technicien {
        let administratif = m.classification_3090().filter(|c| c.grille == droit::minima::ADMINISTRATIF);
        let communes = t.convention(&IDCC_3090).and_then(|c| c.clauses_communes.as_ref());
        if let (Some(c), Some(communes)) = (administratif, communes) {
            if communes.administratifs_mensuel_echelons.lignes.du_niveau(&c.niveau).is_some_and(|v| v.montants.len() > 1) {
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
    // Ce que dit la fiche d'un salarie d'une categorie qu'un abattement vise (`droit::minima::AbattementDUneCategorie`),
    // sur un minimum que la convention releve pour ce metier (ses releves, sa grille par classement), et ce qu'un tel
    // minimum attend d'elle (`droit::minima::MinimumDeLAnnexe::si_salarie` : l'echelon de la CCNEAC, art. X.4.1).
    let classement = m.cle_par_classement(idcc)?;
    let releve = t.convention(idcc).and_then(|c| c.releve_du_metier(&m.code, m.niveau_technique(), classement.as_ref(), m.personnel()));
    for minimum in releve.iter().flat_map(|r| &r.annexes).flat_map(|a| &a.rubriques).flat_map(|r| &r.minima) {
        lues.extend(grille.abattements_du(minimum).flat_map(|a| a.si_salarie.cases()));
        lues.extend(minimum.si_salarie.iter().flat_map(|s| s.cases()));
    }
    let grilles = grille.grilles.iter().flatten().chain(grille.grilles_complementaires.iter().flatten());
    for gr in grilles.filter(|gr| gr.statut.is_none_or(|st| st == statut)) {
        let c = gr.conditions();
        if !vise(&c) {
            continue;
        }
        nommees(&c, &mut lues);
        for c in gr.conditions_des_majorations() {
            if vise(&c) {
                nommees(&c, &mut lues);
            }
        }
    }
    Ok(lues)
}

// ------------------------------------------------------------ ce que la convention fixe au metier

/// LA GRILLE DE LA CONVENTION `idcc` QUI LIE LA COMPAGNIE POUR UNE PAIE OU UNE CARTE DU MOIS `mois`
/// (`droit::minima::grille_au`), au premier jour du mois : le seul chemin de l'avertissement de minimum (`avec_cx`), de
/// l'aide d'une ligne (`CeQueFixeAuMetier::grille`) et de la prime d'anciennete (`clauses::prime_anciennete`), qui la
/// lisent au meme jour. Avec elle, ce que `grille_au` rend (le
/// jour depuis lequel elle lie la compagnie quand c'est celle d'un accord, la cle des cases du metier), et
/// l'organisation patronale de la fiche Employeur (`organisation`), reconnue dans le bareme en vigueur au premier jour du
/// mois ; un mois ou le bareme livre n'a pas de valeur ne la reconnait pas : le refus le dit (`Contexte::organisation_reconnue`),
/// et ni l'aide ni l'avertissement ne supposent la compagnie hors des signataires. Seule une convention qui a des
/// accords de salaires (`Convention::accords`) lit l'organisation : sans accord, elle ne change pas la grille. Rien :
/// aucune grille ne lie la compagnie ce jour-la.
pub(crate) fn grille_du_mois<'t>(
    ctx: &Contexte,
    t: &'t Table,
    idcc: &Idcc,
    organisation: Option<&droit::forme_bareme::OrganisationPatronale>,
    mois: socle::mois::Mois,
) -> R<Option<(&'t Convention, Option<Jour>, droit::minima::ParLaGrille, Option<droit::forme_bareme::OrganisationPatronale>)>> {
    let jour = mois.premier_jour();
    let organisation = match t.accords_de(idcc).next().is_some() {
        true => ctx.organisation_reconnue(&jour, organisation)?,
        false => None,
    };
    Ok(grille_au(t, idcc, organisation.as_ref(), Some(jour)).map(|(grille, lie_depuis, par_la_grille)| (grille, lie_depuis, par_la_grille, organisation)))
}

/// CE QUE LA CONVENTION DE LA COMPAGNIE RELEVE POUR UN METIER, pour une carte d'un mois : sa convention, ce qu'elle
/// releve pour lui, partie par partie (`droit::minima::MetierDansLaConvention`), la partie que la fiche Employeur dit,
/// quand elle la dit (celle qui vient seule dans l'aide, et la seule que l'avertissement lit), et ce qui dit quel accord
/// de salaires la lie ce mois-la (`grille`) : le mois, et l'organisation patronale que la fiche Employeur dit.
#[derive(Debug, Clone)]
pub struct CeQueFixeAuMetier {
    pub idcc: Idcc,
    /// La table livree, ou la convention dit le montant de chaque minimum (`Convention::montant_du`).
    pub table: std::sync::Arc<Table>,
    pub releve: droit::minima::MetierDansLaConvention,
    pub annexe: Option<PartieDeLaConvention>,
    mois: socle::mois::Mois,
    organisation: Option<droit::forme_bareme::OrganisationPatronale>,
    /// Le niveau de la grille administrative de la 3090 qui range aussi le metier
    /// (`droit::emplois::Classification3090::administratif`), dans une compagnie de la 3090.
    administratif: Option<CleDeGrille>,
    /// Le metier, et la fiche Employeur au premier jour du mois, tels que la convention s'est lue : ce que lit le
    /// salarie de la carte (`salarie`). Un contrat depose n'a pas de fiche Employeur, ni de salarie.
    metier: emplois::Metier,
    entreprise: Option<droit::fiche::ChampsEntreprise>,
}

impl CeQueFixeAuMetier {
    /// LE MINIMUM DE L'AUTRE GRILLE QUI RANGE AUSSI LE METIER, pour la rubrique `code` (le salaire mensuel, ou l'heure :
    /// le mensuel ramene a l'heure sur les heures du mois de la grille `grille`), que l'aide de la ligne dit avec ceux de
    /// sa grille : la grille administrative de la 3090 (`administratif`), a son premier echelon, le plus bas
    /// (« Échelon 1 = Salariés présents dans l'entreprise et dans la fonction depuis moins de 5 ans », avenant du
    /// 21/07/2025, KALIARTI000053721751). Ce qu'il paie, son montant et son texte ; rien pour une autre rubrique, ou un metier
    /// qu'une seule grille range.
    pub fn minimum_de_l_autre_grille(&self, grille: &Convention, code: &RegleDeRubrique) -> R<Option<MinimumDUneRubrique>> {
        let Some(niveau) = &self.administratif else { return Ok(None) };
        let par_heure = *code == HEURE;
        if !par_heure && *code != crate::conges::MOIS_PAYE {
            return Ok(None);
        }
        let (mensuel, sources) = echelons_administratifs(grille, niveau)?
            .and_then(|(en_tete, v)| Some((v.montants.first()?.du_tableau(en_tete.prix_de), [&v.source, &en_tete.source])))
            .ok_or_else(|| refus(socle::fichiers::trop_courte(&format!("les échelons du niveau {}", niveau))))?;
        let quoi = format!("Grille des emplois administratifs et commerciaux, {}, échelon 1", niveau.as_str().replace('_', " "));
        let lu = |montant: ParUnite, dit| Ok(Some(MinimumDUneRubrique { montant, dit, sources: sources.iter().flat_map(|s| s.sources()).cloned().collect(), fixe_par: None }));
        if !par_heure {
            return lu(ParUnite::Mois(mensuel), quoi);
        }
        let (horaire, heures) = grille.mensuel_a_l_heure(mensuel)?;
        lu(ParUnite::Heure(horaire), format!("{}, ramené à l'heure sur {}", quoi, socle::texte::heures(heures * socle::grandeurs::NombreDeMois::UN)))
    }

    /// LE SALARIE DE LA CARTE, tel qu'un minimum le lit (`SalarieDuMinimum`, le meme que l'avertissement lit de la
    /// paie) : sa fiche `fiche`, le spectacle `spectacle` de la carte, la cle des cases du metier que donne la grille du
    /// mois (`grille`), la nature et le contrat de la carte (`CarteDuCompte::nature_et_contrat`). Son anciennete se compte
    /// au dernier jour que le contrat paie dans le mois, comme la paie la compte. Une carte qui ne dit pas son contrat
    /// (neuve), ou dont le contrat ne touche pas le mois, n'a pas ce jour : rien, et l'aide dit le minimum sans lui.
    pub fn salarie<'a>(
        &'a self,
        fiche: &'a droit::fiche::FicheSalarie,
        spectacle: Option<&'a droit::fiche::ChampsSpectacle>,
        par_la_grille: droit::minima::ParLaGrille,
        nature: &droit::natures::Nature,
        contrat: Option<socle::date::PeriodeOuverte>,
    ) -> Option<SalarieDuMinimum<'a>> {
        let paye = contrat.and_then(|c| c.croise(&socle::date::Periode::du_mois(self.mois)))?;
        let ent = self.entreprise.as_ref()?;
        Some(SalarieDuMinimum {
            idcc: &self.idcc,
            metier: &self.metier,
            fiche,
            par_la_grille,
            spectacle,
            ent,
            au_mois: nature.au_mois(),
            duree_du_contrat: contrat.and_then(|c| c.fermee()).map(|c| c.duree()),
            jour: paye.fin(),
        })
    }

    /// La convention de la compagnie, dans la table livree : ses releves et ses parties.
    pub fn convention(&self) -> R<&Convention> {
        self.table.convention(&self.idcc).ok_or_else(|| manque(&self.idcc.to_string()))
    }

    /// LA GRILLE QUI LIE LA COMPAGNIE POUR LE MOIS DE LA CARTE (`grille_du_mois`, le chemin de l'avertissement) : celle
    /// ou le montant de chaque minimum se lit (`Convention::montant_du`), et la cle des cases du metier de la fiche du
    /// salarie qu'elle donne (ce qu'un minimum attend d'elle : `droit::minima::MinimumDeLAnnexe::si_salarie`). Le refus
    /// de reconnaitre l'organisation de la fiche (le bareme de l'annee manque) remonte : l'aide le dit (route
    /// `convention-du-metier`). Pour un contrat depose, sans compagnie, la grille qui lie au jour du contrat sans
    /// organisation patronale (`grille_au`, comme `minimum_d_une_piece` la lit).
    pub fn grille(&self, lu: &LuPour) -> R<(&Convention, droit::minima::ParLaGrille)> {
        let trouvee = match lu {
            LuPour::Compagnie(ctx) => grille_du_mois(ctx, &self.table, &self.idcc, self.organisation.as_ref(), self.mois)?.map(|(grille, _, par_la_grille, _)| (grille, par_la_grille)),
            LuPour::Contrat { jour, .. } => grille_au(&self.table, &self.idcc, None, Some(*jour)).map(|(grille, _, par_la_grille)| (grille, par_la_grille)),
        };
        trouvee.ok_or_else(|| manque(&self.idcc.to_string()))
    }

    /// LES POURCENTAGES QU'UNE LIGNE NEUVE PREND, rubrique par rubrique : celui que chaque annexe de l'aide
    /// (`MetierDansLaConvention::annexes_de` l'annexe de la compagnie, toutes quand elle ne la dit pas) fixe seul a la
    /// rubrique, au metier et a chaque personnel dont il est, avec ce que les clauses generales fixent a chaque personnel
    /// dont il est (`MetierDansLaConvention::pourcentage_dans`), quand toutes disent le meme. Une annexe de l'aide qui n'en fixe pas,
    /// ou qui ne regle pas la rubrique, n'en dit aucun : rien ne se propose alors, et l'aide dit chaque annexe (route
    /// `convention-du-metier`). Un metier qu'elle nomme sans rien lui fixer n'en a aucun
    /// (`MetierDansLaConvention::ne_fixe_rien`).
    pub fn pourcentages_proposes(&self) -> BTreeMap<RegleDeRubrique, socle::grandeurs::Taux> {
        let mut out = BTreeMap::new();
        if self.releve.ne_fixe_rien() {
            return out;
        }
        for code in self.releve.rubriques_de(self.annexe.as_ref()) {
            let dits: Vec<Option<socle::grandeurs::Taux>> = self.releve.annexes_de(self.annexe.as_ref()).map(|a| self.releve.pourcentage_dans(a, &code)).collect();
            if let Some(Some(premier)) = dits.first().copied() {
                if dits.iter().all(|t| *t == Some(premier)) {
                    out.insert(code, premier);
                }
            }
        }
        out
    }
}

/// LA CONVENTION QUI LIE UN CONTRAT DU MOIS `mois` : la fiche Employeur au premier jour du mois, et la convention de la
/// compagnie, ou celle que le spectacle `spectacle` impose a son salarie `salarie` (`idcc_du_contrat` : une emission de
/// television, pour le metier de la paie `metier`). Le seul chemin de l'aide d'une ligne et de l'avertissement de
/// minimum. Une compagnie sans convention : rien.
pub fn convention_du_contrat(ctx: &Contexte, mois: socle::mois::Mois, spectacle: Option<&droit::fiche::Spectacle>, salarie: &droit::fiche::ChampsSalarie, metier: Option<&emplois::Metier>) -> R<Option<(droit::fiche::ChampsEntreprise, Idcc)>> {
    let ent = ctx.entreprise_au(&mois.premier_jour());
    let Some(idcc_compagnie) = ent.idcc.dite() else { return Ok(None) };
    let idcc = idcc_du_contrat(idcc_compagnie, spectacle, salarie, metier)?;
    Ok(Some((ent, idcc)))
}

/// CE QUE LA CONVENTION RELEVE POUR LE METIER `code`, pour une carte du mois `mois` (`metiers` de la table livree, et
/// pour un technicien les grilles par niveau : `droit::minima::Convention::releve_du_metier`), et
/// l'annexe de la fiche Employeur : la convention du contrat de son salarie et de son spectacle (`contrat`,
/// `convention_du_contrat`), comme l'avertissement la lit (`avec_cx`) ; une carte sans salarie, la convention de la
/// compagnie. Le niveau du metier est celui que la carte dit (`niveau`) quand il est a dire, sinon celui du catalogue
/// (`emplois::Metier::niveau_de_l_aide`) ; son classement dans la convention, celui du catalogue
/// (`emplois::Metier::cle_par_classement`). Une lecture : un metier que rien ne releve, ou une compagnie sans convention,
/// rien.
pub fn ce_que_fixe_la_convention(
    ctx: &Contexte,
    code: &emplois::CodeEmploi,
    niveau: Option<&droit::minima::CleDeGrille>,
    mois: socle::mois::Mois,
    contrat: Option<(Option<&droit::fiche::Spectacle>, &droit::fiche::ChampsSalarie)>,
) -> R<Option<CeQueFixeAuMetier>> {
    // Un metier que la compagnie a cree n'est pas au catalogue : aucun releve ne nomme son code, et il n'a pas de niveau
    // (`releve_du_metier`) ; rien, sans le lire (retire de ses metiers, il ne se lit plus, et une lecture ne refuse pas).
    if code.numero_cree().is_some() {
        return Ok(None);
    }
    let metier = code.du_catalogue_ou_de_la_nomenclature()?;
    let lue = match contrat {
        Some((spectacle, salarie)) => convention_du_contrat(ctx, mois, spectacle, salarie, Some(&metier))?,
        None => {
            let ent = ctx.entreprise_au(&mois.premier_jour());
            ent.idcc.dite().cloned().map(|idcc| (ent, idcc))
        }
    };
    let Some((ent, idcc)) = lue else { return Ok(None) };
    releve_au_metier(idcc, metier, niveau, mois, Some(ent))
}

/// CE QUE LA CONVENTION `idcc` RELEVE POUR LE METIER `metier` D'UN CONTRAT DEPOSE, au `jour` du contrat, sans compagnie
/// (la route `relecture-des-contrats`) : le meme releve que `ce_que_fixe_la_convention` (`releve_au_metier`), sans fiche
/// Employeur : aucune annexe dite (l'aide les dit toutes), aucune organisation patronale, le niveau du catalogue. Une
/// lecture : un metier que la convention ne releve pas, ou une convention sans table, rien.
pub fn ce_que_fixe_la_convention_au_contrat(idcc: &Idcc, metier: &emplois::Metier, jour: Jour) -> R<Option<CeQueFixeAuMetier>> {
    releve_au_metier(idcc.clone(), metier.clone(), None, jour.mois_civil(), None)
}

/// LE RELEVE DU METIER `metier` DANS LA CONVENTION `idcc` (`Convention::releve_du_metier`, le niveau `niveau` dit, sinon
/// celui du catalogue, et le classement du catalogue), pour le mois `mois`, et ce que dit la fiche Employeur `entreprise`
/// quand il y en a une (l'annexe, l'organisation patronale) : le seul chemin de `ce_que_fixe_la_convention` et de
/// `ce_que_fixe_la_convention_au_contrat`.
fn releve_au_metier(idcc: Idcc, metier: emplois::Metier, niveau: Option<&droit::minima::CleDeGrille>, mois: socle::mois::Mois, entreprise: Option<droit::fiche::ChampsEntreprise>) -> R<Option<CeQueFixeAuMetier>> {
    let tab = table()?;
    let classement = metier.cle_par_classement(&idcc)?;
    let Some(c) = tab.convention(&idcc) else { return Ok(None) };
    let Some(releve) = c.releve_du_metier(&metier.code, metier.niveau_de_l_aide(niveau), classement.as_ref(), metier.personnel()) else { return Ok(None) };
    let annexe = match &entreprise {
        Some(ent) => c.partie_de_l_entreprise(ent.annexe_convention.dite().copied()),
        None => None,
    };
    let organisation = entreprise.as_ref().and_then(|ent| ent.organisation_patronale.dite().cloned());
    let administratif = metier.classification_3090().and_then(|c| c.administratif.clone()).filter(|_| idcc == IDCC_3090);
    Ok(Some(CeQueFixeAuMetier { idcc, table: tab, releve, annexe, mois, organisation, administratif, metier, entreprise }))
}

/// LES NIVEAUX QU'UNE CARTE DU MOIS `mois` PEUT DIRE POUR SON METIER `metier`, lu tel que l'engagement l'a choisi
/// (`saisie::Carte::metier_lu`) (la case `niveau`,
/// `carte::FaitQuiOuvre::NiveauADire`, et ses choix) : ceux que ce metier peut avoir dans la grille par niveau de la
/// convention du contrat, comme l'aide la lit (`ce_que_fixe_la_convention` ; `emplois::Metier::niveaux_possibles`),
/// chacun avec le nom que le texte lui donne, quand le catalogue ne sait pas celui du metier
/// (`emplois::Metier::niveau_a_dire`) et qu'un calcul paye ou une declaration le lit : la prime d'anciennete de
/// l'annexe de la compagnie (`clauses::prime_anciennete_possible`), sur un contrat de travail (sa nature `nature` n'est pas un
/// stage), ou le statut DSN, quand ces niveaux n'ont pas tous la meme categorie dans la
/// convention (`emplois::categories_des_niveaux` : cadre, agent de maitrise, employe). Rien : aucun ne le lit, la
/// convention ne range pas ses techniciens par niveau, ou le catalogue sait le niveau.
pub fn niveaux_a_dire(
    ctx: &Contexte,
    metier: &emplois::Metier,
    nature: droit::natures::NatureDeContrat,
    mois: socle::mois::Mois,
    contrat: Option<(Option<&droit::fiche::Spectacle>, &droit::fiche::ChampsSalarie)>,
) -> R<Vec<(CleDeGrille, String)>> {
    if !metier.niveau_a_dire() {
        return Ok(Vec::new());
    }
    let lue = match contrat {
        Some((spectacle, salarie)) => convention_du_contrat(ctx, mois, spectacle, salarie, Some(metier))?,
        None => {
            let ent = ctx.entreprise_au(&mois.premier_jour());
            ent.idcc.dite().cloned().map(|idcc| (ent, idcc))
        }
    };
    let Some((ent, idcc)) = lue else { return Ok(Vec::new()) };
    let tab = table()?;
    let Some(c) = tab.convention(&idcc) else { return Ok(Vec::new()) };
    let niveaux = metier.niveaux_possibles(c.niveaux_de_la_grille());
    let proprietes = nature.proprietes()?;
    let paye = !proprietes.stage() && droit::clauses::prime_anciennete_possible(Some(&idcc), ent.annexe_convention.dite().copied(), Some(metier), Some(metier.statut()))?;
    let declare = match emplois::categories_des_niveaux(Some(&idcc))? {
        Some(categories) => {
            let des_niveaux: Vec<_> = niveaux.iter().map(|(n, _)| categories.get(n)).collect();
            des_niveaux.windows(2).any(|deux| deux[0] != deux[1])
        }
        None => false,
    };
    if !(paye || declare) {
        return Ok(Vec::new());
    }
    Ok(niveaux.into_iter().map(|(n, nom)| (n, nom.to_string())).collect())
}

/// CE QUE LE TARIF D'UNE RUBRIQUE PAIE, dit par l'aide et l'avertissement (`minimum_de_la_rubrique`).
pub const LE_TARIF: &str = "le tarif de la convention";

/// LE MINIMUM QU'UNE CONVENTION FIXE A UNE RUBRIQUE, tel que l'aide et l'avertissement le lisent (`minimum_de_la_rubrique`) :
/// son montant, ce qu'il paie, les passages qui le fixent, et le nom de son texte quand la convention le fixe elle-meme
/// (`droit::minima::Convention::texte_du_minimum`).
pub struct MinimumDUneRubrique {
    pub montant: ParUnite,
    pub dit: String,
    pub sources: Vec<droit::source::Source>,
    pub fixe_par: Option<socle::valeur_de_texte::MotsDuTexte>,
}

/// Le minimum `m` de la grille `c`, au `montant` lu pour le salarie `salarie`.
fn minimum_lu(c: &Convention, m: &droit::minima::MinimumDeLAnnexe, montant: ParUnite, dit: String, salarie: Option<droit::minima::SalarieLu>) -> R<MinimumDUneRubrique> {
    Ok(MinimumDUneRubrique { montant, dit, sources: c.passages_du_minimum(m, salarie)?.into_iter().cloned().collect(), fixe_par: c.texte_du_minimum(m)?.cloned() })
}

/// LE MINIMUM QU'UNE ANNEXE DE LA CONVENTION `c` FIXE A LA RUBRIQUE `r`, pour ce que le salarie compte dans le mois
/// (`compte`) et ce que sa fiche dit (`fiche` : l'echelon qu'un minimum attend, `droit::minima::MinimumDeLAnnexe::si_salarie` ;
/// vide, chacun peut valoir), au `jour` : son montant et ce qu'il paie. Le plus bas de ses minimums qui vaut pour ce compte
/// (`droit::minima::RubriqueDeLAnnexe::minimum_pour`, son montant ecrit ou repris de la repetition de l'annexe) ; pour une rubrique sans minimums, le tarif de la convention, lu
/// ou le calcul le lit (`crate::tarif_conventionnel` : le repas, la nuitee). Le meme pour l'aide d'une ligne et pour
/// l'avertissement. Rien : aucun minimum ne vaut, ou le logiciel n'a pas le tarif a ce jour, ou il ne sait pas le jour
/// du tarif (`jour` vide : une ligne de paie que rien ne rattache a sa ligne saisie). `Ok(Err)` : ce que la
/// compagnie a pose empeche de lire le tarif (`crate::tarif_lu`), ou le palier d'un minimum compte les heures d'un
/// contrat qui ne les dit pas (`palier_qui_ne_se_compte_pas`), ou la fiche du salarie ne dit pas une case que la
/// majoration d'une ligne de grille reprise demande (`droit::minima::Grille::lignes_pour`) ; l'aide le dit, et l'avertissement de la ligne aussi,
/// sans fermer le calcul du mois (`minimum_dans`, `avertissements`). Pour un salarie dont la fiche se lit (`salarie`,
/// celui de la paie pour l'avertissement, celui de la carte pour l'aide : `SalarieDuMinimum`), le minimum avec les
/// majorations de la ligne de grille qu'il reprend (`droit::minima::Convention::majorations_pour`), moins l'abattement
/// que sa partie fixe a la categorie dont il est (`droit::minima::Convention::abattement_pour`), et ce qu'il paie le
/// dit ; sans salarie (une carte qui n'en a pas), le minimum entier.
/// Le tarif vient avec les passages de la source des tarifs qui le portent (`crate::tarif_et_passages`, la meme
/// lecture), que l'aide cite ; un minimum releve, ceux de sa source (`MinimumDeLAnnexe::source`), ou l'avertissement
/// ouvre la convention (`droit::minima::Minimum::sources`). Un minimum
/// qui reprend un tarif du bareme (`droit::minima::TarifRepris`) le lit au meme jour (`tarifs_repris`).
pub fn minimum_de_la_rubrique(
    lu: &LuPour,
    c: &Convention,
    r: &droit::minima::RubriqueDeLAnnexe,
    compte: Option<&droit::minima::CompteDuMois>,
    fiche: Option<droit::minima::FicheLue>,
    jour: Option<&Jour>,
    salarie: Option<droit::minima::SalarieLu>,
) -> R<Result<Option<MinimumDUneRubrique>, Echec>> {
    if r.minima.is_empty() {
        let Some(jour) = jour else { return Ok(Ok(None)) };
        let (tarif, sources) = match crate::tarif_et_passages(lu, &r.rubrique, jour)? {
            Ok(Some(t)) => t,
            Ok(None) => return Ok(Ok(None)),
            Err(e) => return Ok(Err(e)),
        };
        // Une rubrique en pourcentage n'a pas de prix a comparer.
        return Ok(Ok(lu.rubrique(r.rubrique.code())?.unite.prix(tarif).map(|montant| MinimumDUneRubrique { montant, dit: LE_TARIF.to_string(), sources, fixe_par: None })));
    }
    let tarifs = match tarifs_repris(lu, &r.minima, jour)? {
        Ok(t) => t,
        Err(e) => return Ok(Err(e)),
    };
    minimum_aux_tarifs(c, r, compte, fiche, salarie, tarifs.as_ref())
}

/// LE MINIMUM QU'UNE ANNEXE DE LA CONVENTION `c` FIXE A LA RUBRIQUE `r`, les tarifs du jour deja lus (`tarifs` ; aucun :
/// un minimum qui reprend un tarif n'a pas de montant qui se lise) : la lecture commune de l'aide et de l'avertissement
/// (`minimum_de_la_rubrique`) et d'une paie qu'une piece deposee imprime, sans compagnie (`minimum_d_une_piece`). Le
/// plus bas de ses minimums qui vaut (`droit::minima::RubriqueDeLAnnexe::minimum_pour`), ce qu'il paie et ses sources ;
/// rien : aucun ne vaut, ou l'un d'eux n'a pas de montant qui se lise ; `Ok(Err)` : un palier qui ne se compte pas, ou
/// une case de la fiche que demande la majoration d'une ligne de grille reprise.
pub fn minimum_aux_tarifs(
    c: &Convention,
    r: &droit::minima::RubriqueDeLAnnexe,
    compte: Option<&droit::minima::CompteDuMois>,
    fiche: Option<droit::minima::FicheLue>,
    salarie: Option<droit::minima::SalarieLu>,
    tarifs: Option<&droit::forme_bareme::Tarifs>,
) -> R<Result<Option<MinimumDUneRubrique>, Echec>> {
    // Une case de la fiche que la majoration d'une grille reprise demande (la date d'ou se compte l'anciennete) : la ligne
    // la demande, le reste du mois se calcule (`minimum_dans`).
    let le_plus_bas = match r.minimum_pour(compte, fiche, c, salarie, tarifs) {
        Ok(x) => x,
        Err(e) if e.manque_une_case() => return Ok(Err(e)),
        Err(e) => return Err(e),
    };
    Ok(match le_plus_bas {
        droit::minima::LePlusBas::Vaut((m, montant, abattement)) => {
            let mut dit = dit_abattu(m, abattement);
            let majorees = c.majorations_pour(m, salarie)?;
            if !majorees.is_empty() {
                dit += &format!(" ; {}", majorees.join(", "));
            }
            if r.hors_de_ses_paliers(compte) {
                let mut le_plus_haut = (m, montant);
                for x in r.minima_qui_peuvent_valoir(compte, fiche, c) {
                    match c.montant_pour(x, salarie, tarifs)? {
                        Some((haut, _)) if haut > le_plus_haut.1 => le_plus_haut = (x, haut),
                        _ => {}
                    }
                }
                dit += &format!(" ; la grille ne nomme pas un contrat de ce nombre d'heures : le plus bas de ses taux est retenu, le plus haut est {} ({})", euros(le_plus_haut.1.dans_sa_case()), le_plus_haut.0.dit());
            }
            Ok(Some(minimum_lu(c, m, montant, dit, salarie)?))
        }
        droit::minima::LePlusBas::Aucun => Ok(None),
        droit::minima::LePlusBas::NeSeComptePas(m) => Err(palier_qui_ne_se_compte_pas(m)),
    })
}

/// Ce que le minimum `m` paie, et l'abattement de la categorie du salarie qui le diminue, quand il y en a un.
fn dit_abattu(m: &droit::minima::MinimumDeLAnnexe, abattement: Option<&droit::minima::AbattementDUneCategorie>) -> String {
    match abattement {
        Some(a) => format!("{} ({} : moins {})", m.dit(), a.categorie, socle::texte::pourcent(a.taux)),
        None => m.dit(),
    }
}

/// LES TARIFS DE LA CONVENTION AU `jour` (`Contexte::tarifs_conventionnels`, tels que le bareme les date), quand l'un des
/// minimums `minima` en reprend un (`droit::minima::TarifRepris`) : son montant s'y lit (`Convention::montant_du`).
/// Aucun minimum qui en reprenne : rien ne se lit, et rien ne peut manquer. Sans jour (une ligne de paie que rien ne
/// rattache a sa ligne saisie), aucun : un tarif ne se lit qu'a son jour, et le minimum qui le reprend n'a pas de
/// montant qui se lise ; de meme quand le logiciel n'a pas le bareme de l'annee. `Ok(Err)` : ce que la compagnie a pose
/// empeche de lire les tarifs ; qui lit le minimum le dit.
pub fn tarifs_repris<'m>(lu: &LuPour, minima: impl IntoIterator<Item = &'m droit::minima::MinimumDeLAnnexe>, jour: Option<&Jour>) -> R<Result<Option<droit::forme_bareme::Tarifs>, Echec>> {
    let Some(jour) = jour else { return Ok(Ok(None)) };
    if !minima.into_iter().any(|m| m.tarif_repris().is_some()) {
        return Ok(Ok(None));
    }
    lu.tarifs_conventionnels(jour)
}

/// POUR QUI SE LIT CE QUE LA CONVENTION FIXE A UN METIER (`CeQueFixeAuMetier`, l'aide de la route `convention-du-metier`) :
/// une compagnie (sa fiche Employeur, son bareme), ou un contrat depose, sans compagnie (la route
/// `relecture-des-contrats`) : sa convention, le catalogue et le bareme livres, depuis la racine de l'installation, et
/// le jour du contrat ou se lit une rubrique. Une compagnie se lit par son `Contexte` (son catalogue, `ctx.lu`) ; un
/// contrat depose n'a pas de compagnie : son catalogue est celui de la racine de l'installation
/// (`mur::catalogues`), lu par qui le depose, et son refus ne ferme que ce qui le lit.
#[derive(Clone, Copy)]
pub enum LuPour<'a> {
    Compagnie(&'a Contexte),
    Contrat { catalogues: &'a R<std::sync::Arc<droit::catalogue::Catalogues>>, idcc: &'a Idcc, jour: Jour },
}

impl LuPour<'_> {
    fn catalogues(&self) -> R<&droit::catalogue::Catalogues> {
        match self {
            LuPour::Compagnie(ctx) => ctx.lu.catalogues(),
            LuPour::Contrat { catalogues, .. } => catalogues.as_deref().map_err(Clone::clone),
        }
    }

    /// Le catalogue des rubriques a `jour`.
    pub fn catalogue(&self, jour: &Jour) -> R<std::sync::Arc<Vec<droit::catalogue::Rubrique>>> {
        self.catalogues()?.au(jour)
    }

    /// La rubrique `code` telle qu'on la regarde sans ligne (`lue_au`).
    pub fn rubrique(&self, code: &droit::catalogue::CodeDeRubrique) -> R<droit::catalogue::Rubrique> {
        self.catalogues()?.rubrique(code, &self.lue_au())
    }

    /// Le jour ou se lit une rubrique qu'on regarde sans ligne (son unite) : celui de la configuration de la compagnie,
    /// ou celui du contrat.
    fn lue_au(&self) -> Jour {
        match self {
            LuPour::Compagnie(ctx) => ctx.lue_au,
            LuPour::Contrat { jour, .. } => *jour,
        }
    }

    /// Les tarifs de la convention a `jour` (`Contexte::tarifs_conventionnels` ; sans compagnie,
    /// `droit::contexte::tarifs_conventionnels_livres`).
    pub fn tarifs_conventionnels(&self, jour: &Jour) -> R<Result<Option<droit::forme_bareme::Tarifs>, Echec>> {
        match self {
            LuPour::Compagnie(ctx) => ctx.tarifs_conventionnels(jour),
            LuPour::Contrat { idcc, .. } => droit::contexte::tarifs_conventionnels_livres(idcc, jour),
        }
    }

    /// Le SMIC horaire du calcul a `jour` (`Contexte::smic_livre` ; sans compagnie, `droit::contexte::smic_livre_au`) ;
    /// `None` : le bareme livre n'a pas de valeur ce jour-la, et rien ne se compare a lui.
    pub fn smic(&self, jour: &Jour) -> R<Option<socle::grandeurs::Par<Montant, socle::grandeurs::Heures>>> {
        match self {
            LuPour::Compagnie(ctx) => Ok(ctx.smic_livre(jour)?.ok().flatten()),
            LuPour::Contrat { .. } => droit::contexte::smic_livre_au(jour),
        }
    }
}

/// LES RUBRIQUES QUE LA CONVENTION DE LA COMPAGNIE PREVOIT POUR LE METIER `code` au `jour`, dans son annexe ou, quand
/// elle ne la dit pas, dans toutes celles qui le nomment, etage par etage : le metier, sa categorie, tout le personnel
/// (`MetierDansLaConvention::rubriques_par_etage`) : celles qu'une carte propose au-dessus de sa barre, dans cet ordre
/// (`proposees`). Aucune pour un metier que rien ne releve, ni pour un metier qu'elle nomme sans rien lui fixer
/// (`MetierDansLaConvention::ne_fixe_rien`) : ce qu'elle fixe a tout un personnel ne lui prevoit rien en propre.
pub fn rubriques_prevues(ctx: &Contexte, code: &emplois::CodeEmploi, jour: Jour) -> R<Vec<RegleDeRubrique>> {
    Ok(match ce_que_fixe_la_convention(ctx, code, None, jour.mois_civil(), None)? {
        Some(f) if !f.releve.ne_fixe_rien() => f.releve.rubriques_par_etage(f.annexe.as_ref()),
        _ => Vec::new(),
    })
}

// ------------------------------------------------------------ une paie qu'une piece deposee imprime, sans compagnie

/// UNE LIGNE DE SALAIRE QU'UNE PIECE DEPOSEE IMPRIME (un bulletin de la page des droits, un contrat de la relecture des
/// contrats, sans compagnie) : la regle de sa rubrique (`droit::catalogue::Rubrique::regle`) et ce qu'elle paie d'une
/// unite de cette rubrique, tel que la piece l'imprime (`crate::ligne::PaiementDeLigne::imprime`), et cette unite ; un
/// salaire au mois se donne ramene a l'heure (`Unite::Heure`) quand la piece dit ses heures. `a_l_heure` : ce qu'elle paie
/// l'heure, quand la piece imprime les heures d'une ligne payee a une autre unite (« 2 services (8 h) »).
#[derive(Debug, Clone)]
pub struct LigneImprimee {
    pub regle: RegleDeRubrique,
    pub paye: ParUnite,
    pub a_l_heure: Option<Par<Montant, Heures>>,
}

/// UNE LIGNE IMPRIMEE COMPAREE AU MINIMUM DE SA CONVENTION (`minimum_d_une_piece`) : la regle de sa rubrique, ce qu'elle
/// paie d'une unite, le minimum, le nom que l'annexe qui le fixe donne au metier, et les passages qui le disent.
#[derive(Debug, Clone)]
pub struct MinimumDUneLigne {
    pub regle: RegleDeRubrique,
    pub paye: ParUnite,
    pub minimum: ParUnite,
    pub metier: String,
    pub sources: Vec<droit::source::Source>,
}

impl MinimumDUneLigne {
    /// La ligne paie-t-elle moins que son minimum ?
    pub fn sous(&self) -> bool {
        self.paye < self.minimum
    }
}

/// CE QUI EMPECHE DE COMPARER UNE PAIE D'UNE PIECE DEPOSEE A LA GRILLE DE SA CONVENTION (`minimum_d_une_piece`) :
/// la page n'en dit rien, et l'editeur le recoit (la lecture ou la grille s'ameliore), sauf ce que
/// `ManqueAuMinimum::va_a_l_editeur` ecarte. Rien ne se devine (regle 1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ManqueAuMinimum {
    /// Le bulletin n'imprime pas sa convention, ou rien de ce qu'il en imprime ne la nomme.
    ConventionNonLue,
    /// La table des minima n'a pas de grille pour la convention.
    ConventionSansGrille,
    /// La plus ancienne grille que la table connait pour la convention entre en vigueur apres la paie.
    GrilleDApres,
    /// Le bulletin n'imprime pas d'emploi, ou l'emploi imprime ne nomme aucun metier du catalogue, ou plusieurs.
    EmploiNonReconnu,
    /// La grille de la convention ne releve pas le metier.
    EmploiHorsDeLaGrille,
    /// Le metier est releve, mais aucune de ses annexes ne regle la rubrique de la ligne.
    RubriqueHorsDeLaGrille,
    /// Un palier depend d'un fait que le bulletin ne dit pas (les heures par semaine du contrat, les representations
    /// du mois quand une ligne ne dit pas ses cachets).
    PalierNonCompte,
    /// Un minimum qui peut valoir n'a pas de montant qui se lise sans compagnie (le texte n'en donne pas, ou il reprend
    /// un tarif du bareme).
    MontantNonLu,
    /// La ligne de salaire n'imprime pas sa quantite ou son taux.
    TauxNonImprime,
    /// Le minimum est a l'heure, et la piece n'imprime pas les heures que la ligne paie (un salaire mensuel, un service).
    HeuresNonImprimees,
    /// La ligne de cachets imprime un nombre a virgule, qui n'est pas un nombre de cachets.
    CachetsAVirgule,
}

impl ManqueAuMinimum {
    /// Ce qui part chez l'editeur : tout, sauf la grille d'apres (la paie est d'avant ce que le logiciel livre : il n'a pas
    /// les minimums de ce jour-la), et la rubrique que la grille ne regle pas pour le metier : c'est la piece qui nomme ce
    /// que la convention ne prevoit pas, le logiciel n'y peut rien (Léandre, 12/12/2026, ticket #838 : « Le nom de
    /// rubrique ne correspond pas à la convention »).
    pub fn va_a_l_editeur(self) -> bool {
        !matches!(self, ManqueAuMinimum::GrilleDApres | ManqueAuMinimum::RubriqueHorsDeLaGrille)
    }

    /// Ce qui a manque, en mots, pour l'editeur.
    pub fn dit(self) -> &'static str {
        match self {
            ManqueAuMinimum::ConventionNonLue => "la convention ne se lit pas sur la pièce",
            ManqueAuMinimum::ConventionSansGrille => "la convention n'a pas de grille des minima",
            ManqueAuMinimum::GrilleDApres => "la grille des minima connue entre en vigueur après la paie",
            ManqueAuMinimum::EmploiNonReconnu => "l'emploi imprimé ne nomme pas un seul métier du catalogue",
            ManqueAuMinimum::EmploiHorsDeLaGrille => "la grille ne relève pas ce métier",
            ManqueAuMinimum::RubriqueHorsDeLaGrille => "la grille ne règle pas cette rubrique pour ce métier",
            ManqueAuMinimum::PalierNonCompte => "un palier dépend d'un fait que la pièce ne dit pas",
            ManqueAuMinimum::MontantNonLu => "un minimum n'a pas de montant qui se lise",
            ManqueAuMinimum::TauxNonImprime => "une ligne de salaire n'imprime pas sa quantité ou son taux",
            ManqueAuMinimum::HeuresNonImprimees => "un salaire n'imprime pas les heures qu'il paie",
            ManqueAuMinimum::CachetsAVirgule => "une ligne de cachets imprime un nombre à virgule",
        }
    }
}

/// CE QU'UNE PAIE D'UNE PIECE DEPOSEE DIT DU MINIMUM DE SA CONVENTION : chaque ligne comparee, et, pour chaque ligne
/// qui ne se compare pas, sa rubrique et ce qui a manque ; et ce que le salarie compte dans le mois, tel que la
/// comparaison l'a lu (aucun : les representations ne se comptent pas).
///
/// Ce qu'une paie d'une pièce déposée dit du minimum de sa convention : `minimum_d_une_piece`, par le chemin de l'aide
/// : `minimum_aux_tarifs`) : chaque ligne comparée (`MinimumDUneLigne`), ce qui empêche d'en comparer une, et ce que le
/// salarié compte dans le mois tel que la comparaison l'a lu (le `CompteDuMois` que la relecture des contrats passe à
/// l'aide.
#[derive(Debug, Clone)]
pub struct MinimumDUnePiece {
    pub comparees: Vec<MinimumDUneLigne>,
    pub manques: Vec<(Option<RegleDeRubrique>, ManqueAuMinimum)>,
    pub compte: Option<droit::minima::CompteDuMois>,
}

/// LE MINIMUM DE LA CONVENTION `idcc` POUR CHAQUE LIGNE DE SALAIRE `lignes` D'UNE PIECE DEPOSEE (un bulletin, un
/// contrat), au `jour` de la fin de sa periode, pour le metier `metier` que son emploi nomme : sans compagnie, par le meme chemin que l'aide et
/// l'avertissement (`Convention::releve_du_metier`, la grille qui lie au jour, `grille_au`, et `minimum_aux_tarifs`).
/// Ce que le bulletin dit tient lieu de compagnie : aucune organisation patronale (la grille liee est la base, ou un
/// accord qui lie sans signataire), aucune fiche (un minimum qui attend une case de la fiche peut valoir : le plus bas ;
/// un abattement ne vaut que pour la categorie qu'une case dit, comme sur la carte, et la piece n'en dit aucune : le
/// minimum entier, Léandre, 12/12/2026, ticket #837 : « Le minimum est le minimum »),
/// aucun tarif du bareme (un minimum qui en reprend un n'a pas de montant qui se lise). Le bulletin ne dit pas l'annexe :
/// toutes celles qui nomment le metier se lisent, et le minimum d'une ligne est le plus bas des leurs. Une ligne payee a l'heure
/// se compare a chaque rubrique a l'heure que l'annexe regle au metier (Leandre, 10/12/2026, ticket #848 : « On a juste a
/// comparer les heures et comparer au minimum par heure ») : l'heure d'un artiste dramatique de la 3090 n'a de minimum que
/// celui de ses services de repetition (annexe 1, art. 1.33.1, « Les répétitions peuvent être rémunérées en cachet et/ou
/// en heures »), quel que soit le mot que la piece imprime ; l'unite de chaque rubrique est celle du catalogue au `jour`
/// (`catalogues`) ; une annexe qui
/// ne fixe aucun minimum pour ce compte laisse la ligne sans minimum. Ce que le salarie compte dans le mois (`compte`) :
/// ses representations, les heures du contrat quand la piece les dit (sinon un palier qui les compte ne se choisit pas),
/// et sa population (une piece payee au cachet ou a l'heure, comme une paie d'intermittent,
/// `droit::natures::Paie::Activite` ; un salaire mensuel, comme celle d'un permanent, `Mensuelle`, sa ligne donnee a
/// l'heure). Aucun compte quand une ligne de representation ne dit pas ses cachets : une rubrique dont un palier les
/// compte ne se compare pas.
pub fn minimum_d_une_piece(
    catalogues: &droit::catalogue::Catalogues, idcc: &Idcc, metier: &emplois::Metier, jour: Jour,
    compte: Option<droit::minima::CompteDuMois>, lignes: &[LigneImprimee],
) -> R<MinimumDUnePiece> {
    let mut dit = MinimumDUnePiece { comparees: Vec::new(), manques: Vec::new(), compte };
    let t = table()?;
    let (Some(base), Some((grille, depuis, _))) = (t.convention(idcc), grille_au(&t, idcc, None, Some(jour))) else {
        dit.manques.push((None, ManqueAuMinimum::ConventionSansGrille));
        return Ok(dit);
    };
    // Une grille ne vaut que du jour ou elle entre en vigueur : une paie d'avant la plus ancienne que la table connait
    // n'a pas de grille ici (`ManqueAuMinimum::va_a_l_editeur` dit quand l'editeur le recoit).
    let en_vigueur = match depuis {
        Some(d) => d,
        None => base.fixee_par.en_vigueur,
    };
    if jour < en_vigueur {
        dit.manques.push((None, ManqueAuMinimum::GrilleDApres));
        return Ok(dit);
    }
    let classement = metier.cle_par_classement(idcc)?;
    let Some(releve) = base.releve_du_metier(&metier.code, metier.niveau_de_l_aide(None), classement.as_ref(), metier.personnel()) else {
        dit.manques.push((None, ManqueAuMinimum::EmploiHorsDeLaGrille));
        return Ok(dit);
    };
    // Un metier que la convention nomme sans rien lui fixer n'a pas de minimum : rien a dire, rien qui manque.
    if releve.ne_fixe_rien() {
        return Ok(dit);
    }
    let compte = compte.as_ref();
    let catalogue = catalogues.au(&jour)?;
    'lignes: for l in lignes {
        let mut le_plus_bas: Option<(ParUnite, ParUnite, String, Vec<droit::source::Source>)> = None;
        let mut regles = 0;
        for a in releve.annexes_de(None) {
            for r in a.rubriques_d_une_ligne(&l.regle, l.paye.unite(), &catalogue, grille)? {
                regles += 1;
                if compte.is_none() && r.compte_les_representations() {
                    dit.manques.push((Some(l.regle.clone()), ManqueAuMinimum::PalierNonCompte));
                    continue 'lignes;
                }
                match minimum_aux_tarifs(grille, r, compte, None, None, None)? {
                    Ok(Some(lu)) => {
                        let montant = grille.au_prix_compare(lu.montant, l.paye.unite())?;
                        // Un minimum a l'heure se compare a ce qu'un service paie l'heure, quand la piece dit ses heures.
                        let paye = match (montant.unite() == l.paye.unite(), montant.unite(), l.a_l_heure) {
                            (true, _, _) => l.paye,
                            (false, Unite::Heure, Some(h)) => ParUnite::Heure(h),
                            (false, _, _) => {
                                dit.manques.push((Some(l.regle.clone()), ManqueAuMinimum::HeuresNonImprimees));
                                continue 'lignes;
                            }
                        };
                        // Entre deux annexes qui ne le fixent pas par la meme unite, celle que la ligne respecte.
                        let plus_bas = |x: &ParUnite| match montant.partial_cmp(x) {
                            Some(o) => o.is_lt(),
                            None => paye >= montant,
                        };
                        if le_plus_bas.as_ref().is_none_or(|(x, ..)| plus_bas(x)) {
                            le_plus_bas = Some((montant, paye, a.nom.to_string(), lu.sources));
                        }
                    }
                    Ok(None) => {
                        if r.sans_montant_qui_peut_valoir(compte, None, grille, None)?.is_some() {
                            dit.manques.push((Some(l.regle.clone()), ManqueAuMinimum::MontantNonLu));
                        }
                        // Une annexe qui ne fixe aucun minimum pour ce compte : la ligne n'a pas de minimum.
                        continue 'lignes;
                    }
                    Err(_palier) => {
                        dit.manques.push((Some(l.regle.clone()), ManqueAuMinimum::PalierNonCompte));
                        continue 'lignes;
                    }
                }
            }
        }
        if regles == 0 {
            dit.manques.push((Some(l.regle.clone()), ManqueAuMinimum::RubriqueHorsDeLaGrille));
            continue;
        }
        if let Some((minimum, paye, nom, sources)) = le_plus_bas {
            dit.comparees.push(MinimumDUneLigne { regle: l.regle.clone(), paye, minimum, metier: nom, sources });
        }
    }
    Ok(dit)
}

/// UN CACHET DE REPRESENTATION, celui que les paliers des grilles comptent (`cachet`) : la lecture que la page des droits
/// fait des lignes d'un bulletin depose pour compter les representations du mois (`minimum_d_une_piece`).
pub fn est_une_representation(c: &RegleDeRubrique) -> R<bool> {
    cachet(c)
}
