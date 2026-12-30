//! Le « Plafond Urssaf » du bas de bulletin : le plafond de securite sociale d'une paie (L. 241-3 CSS), celui sur
//! lequel s'assoient la vieillesse plafonnee, le FNAL et le chomage d'un intermittent (`calcul::calculer`, 7.6).
//!
//! ```text
//! artiste, periode d'engagement continu de moins de cinq jours (du debut a la fin du contrat, jours calendaires) :
//!     plafond = PSS horaire x 12 x journees de travail accomplies dans la paie (dates distinctes)
//! autre intermittent (artiste engage cinq jours ou plus, technicien) :
//!     plafond = au centime( PSS mensuel x jours calendaires du contrat dans la periode de paie / jours du mois )
//! permanent (mensualise) :
//!     plafond = au centime( PSS mensuel x jours de la periode de paie couverts par le contrat, hors absence non
//!                           remuneree / jours du mois )
//! ```
//!
//! Textes (`atelier/reference/sources/`) :
//! - arrete du 24/01/1975, art. 3, al. 2 (`arrete-1975-artistes-du-spectacle/articles-20261010.md`) : « Pour les
//!   periodes d'engagement continu inferieures a cinq jours, le plafond [...] applicable a chaque journee de travail
//!   accomplie par un artiste du spectacle pour un meme employeur est egal a douze fois le plafond horaire, quels que
//!   soient le nombre d'heures et la nature du travail effectues dans ladite journee. » Une journee, pas un cachet ;
//!   « est egal », pas un plancher ; la duree de l'engagement, pas une suite de jours travailles. L'arrete ne vise que
//!   les artistes (art. 1 : 15° de L. 311-3 CSS) ;
//! - CSS R. 242-2, I, al. 2 et 3 (`code-de-la-securite-sociale/articles-20261010.md`) : le plafond « retenu pour
//!   chaque paie », « reduit[s] a due proportion du nombre de jours de la periode pendant laquelle les personnes sont
//!   employees » ; BOSS, assiette generale, version du 01/08/2026, § 690-750 (`boss/boss-assiette-generale-20260801.txt`,
//!   l. 987-1025) : « a proportion des jours couverts par le contrat de travail au cours de cette periode », la formule
//!   du § 700, « valeur mens. du plafond x (nombre de jours de la periode d'emploi / nombre de jours calendaires du
//!   mois) », et le § 740, « Pour les salaries non mensualises, le plafond retenu est ajuste en fonction de la periode
//!   d'emploi a laquelle se rattache la paie ». La regle de tout salarie hors de l'arrete de 1975, permanent ou
//!   intermittent : les jours de la periode d'emploi sont les jours calendaires du contrat dans la periode de la paie,
//!   les deux bornes incluses, quels que soient les jours travailles ;
//! - BOSS, assiette generale, § 1090 (l. 1472-1483), premiere phrase : les artistes du spectacle « ne sont pas eligibles
//!   a la reduction du plafond : pour ces salaries, s'ils ne sont pas mensualises, le plafond applicable depend uniquement
//!   de la periodicite de la paie ». Aucun jour d'absence ne sort donc du prorata d'un artiste. Le meme paragraphe admet que,
//!   « pour les salaries intermittents, le plafond soit proratise pour ne tenir compte que des jours ayant donne lieu a
//!   remuneration » : la compagnie le choisit (la case `plafond_artiste_jours_payes`, `EngagementPlafond::seuls_jours_payes`) ;
//! - CSS D. 242-19 : la valeur horaire (dans le bareme, `plafond_securite_sociale`).
//!
//! Les plafonds (PSS) ne sont pas dans le code : le module recoit un resolveur `annee -> Pss`
//! (`Contexte::plafond_securite_sociale` en production, qui les lit en euros entiers). Un refus du resolveur passe tel
//! quel.

use socle::date::{Duree, EnJours, Jour, Periode};
use socle::echec::R;
use socle::grandeurs::ecrit::texte::dit;
use socle::grandeurs::{nulle, Coefficient, Heures, Jours, Montant, NombreDeMois, NonNul, Par};
use std::collections::{BTreeMap, BTreeSet};

/// LE PLAFOND DE LA SECURITE SOCIALE D'UNE ANNEE (CSS L. 241-3, D. 242-17 a D. 242-19) : sa valeur mensuelle, et sa
/// valeur horaire, des euros par heure, en euros entiers.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pss {
    mois: Par<Montant, NombreDeMois>,
    horaire: Par<Montant, Heures>,
}

impl Pss {
    /// Le plafond que dit un texte (le bareme, la table des parametres du BOSS).
    pub fn de(mois: Par<Montant, NombreDeMois>, horaire: Par<Montant, Heures>) -> Pss {
        Pss { mois, horaire }
    }

    /// Sa valeur mensuelle : celle d'un mois.
    pub fn mensuel(self) -> Montant {
        self.mois * NombreDeMois::UN
    }

    /// Sa valeur annuelle : celle des mois d'une annee.
    pub fn annuel(self) -> Montant {
        self.mois * NombreDeMois::D_UNE_ANNEE
    }

    /// Sa valeur horaire.
    pub fn horaire(self) -> Par<Montant, Heures> {
        self.horaire
    }
}

// ---------------------------------------------------------------- les dates

use socle::mois::Annee;

// ----------------------------------------------------------------- le calcul

/// Vrai quand l'arrete du 24/01/1975, art. 3, al. 2 s'applique : la duree continue de l'engagement
/// d'un artiste (les jours calendaires du `contrat`, bornes incluses : du 24 au 24 fait un jour).
pub fn engagement_court(contrat: &Periode, artiste: bool) -> R<bool> {
    Ok(artiste && duree_courte(contrat.duree())?)
}

/// Cette duree est-elle celle d'un engagement que l'arrete plafonne par journee (`regles::PlafondDUnArtiste`) ?
fn duree_courte(duree: Duree<EnJours>) -> R<bool> {
    Ok(crate::regles::regles()?.plafond_d_un_artiste.engagement.retient(duree))
}

/// Tant de fois le PSS horaire (`regles::PlafondDUnArtiste`) par journee de travail accomplie (dates distinctes : deux cachets le meme jour font une
/// journee), au PSS horaire de l'annee de chaque journee. Arrete du 24/01/1975, art. 3, al. 2.
pub fn plafond_journees(dates: &[Jour], pss: &dyn Fn(Annee) -> R<Pss>) -> R<Montant> {
    let journees: BTreeSet<Jour> = dates.iter().copied().collect();
    let fois = crate::regles::regles()?.plafond_d_un_artiste.fois_le_plafond_horaire;
    let mut total: Montant = nulle();
    for j in journees {
        total += fois.le_prix(pss(j.annee())?.horaire);
    }
    Ok(total)
}

/// Le refus d'un artiste engage moins de cinq jours dont les journees de travail ne se lisent pas : l'arrete de 1975
/// compte son plafond par journee, et une journee ne se devine pas.
#[track_caller]
fn journees_illisibles(contrat: &Periode, dites: Jours, datees: socle::compte::Compte) -> R<socle::echec::Echec> {
    let regles = crate::regles::regles()?;
    let regle = &regles.plafond_d_un_artiste;
    Ok(socle::refus!(
        "Contrat du {} au {} : le plafond d'un artiste engagé moins de {} se compte par journée de travail, \
         répétitions comprises, et la saisie dit {} jour(s) \
         travaillé(s) pour {} date(s). Datez chaque journée de travail sur les lignes de paie.",
        contrat.debut().jj_mm_aaaa(), contrat.fin().jj_mm_aaaa(), regle.engagement.nombre(), dit(dites), datees)
    .selon(&regle.source))
}

/// Le plafond d'un contrat d'intermittent entier, arrondi au centime. `artiste` : le statut (l'arrete de 1975 ne vise
/// que les artistes). Artiste engage moins de cinq jours : 12 x PSS horaire par journee `dates` (arrete de 1975) ; sans
/// date, ou avec une date hors du contrat, refus. Sinon : le prorata calendaire du contrat (`plafond_de_la_periode`,
/// R. 242-2, I, al. 3), sans jour retire, quels que soient les jours travailles. Le plafond d'une paie :
/// `pour_paie`.
pub fn plafond_urssaf(contrat: &Periode, artiste: bool, pss: &dyn Fn(Annee) -> R<Pss>, dates: &[Jour]) -> R<Montant> {
    if !engagement_court(contrat, artiste)? {
        return plafond_de_la_periode(contrat, &JoursSansRemuneration::aucun(), None, pss);
    }
    if dates.is_empty() {
        return Err(journees_illisibles(contrat, nulle(), socle::compte::Compte::AUCUN)?);
    }
    if let Some(j) = dates.iter().find(|j| !contrat.contient(j)) {
        return Err(socle::refus!("La journée de travail du {} est hors du contrat du {} au {}.", j.jj_mm_aaaa(), contrat.debut().jj_mm_aaaa(), contrat.fin().jj_mm_aaaa()));
    }
    Ok(plafond_journees(dates, pss)?.au_centime())
}

/// Le plafond d'une periode de paie, arrondi au centime : le prorata calendaire de R. 242-2, I, al. 3 (PSS mensuel x
/// jours calendaires de la periode / jours du mois, mois par mois, les deux bornes incluses ; BOSS, assiette generale,
/// § 700), celui de tout salarie hors de l'arrete de 1975, permanent ou intermittent, sur la part du contrat que la
/// periode `periode` couvre, et, quand l'employeur l'a choisi pour un salarie a temps partiel, la
/// correction du dernier alinea du meme I : « l'employeur est en droit de corriger le plafond, sans pouvoir augmenter sa
/// valeur mensuelle, a due proportion de la duree de travail inscrite a leur contrat de travail [...], majoree du
/// nombre d'heures complementaires [...], rapportee a celle correspondant a la plus courte des durees mentionnees au 1°
/// de l'article L. 3123-1 du code du travail » (`code-de-la-securite-sociale/articles-20261010.md`, R242-2 ; BOSS,
/// assiette generale, § 760-770, `boss/boss-assiette-generale-20260801.txt` l. 1033-1072 : « valeur mens. du plafond x
/// (duree contractuelle + heures complementaires) / duree legale du travail », et l'exemple « Plafond mensuel x
/// (121,33 h / 151,67 h) x (12 jours / 31 jours) »). `temps_partiel` : (duree du contrat, duree de reference), `None`
/// sans correction. Le rapport ne depasse jamais 1. Textes : `atelier/reference/sources/plafond-temps-partiel/`.
///
/// Les jours `sans_remuneration` (`JoursSansRemuneration`) sortent du prorata : CSS R. 242-2, I, al. 4, dernier tiret,
/// « Le plafond est egalement reduit [...] pour tenir compte de periodes d'absence n'ayant pas donne lieu a
/// remuneration » ; BOSS, assiette generale, § 870-880 (l. 1189-1195) : « valeur mensuelle du plafond x (nombre de jours
/// remuneres de la periode d'emploi / nombre de jours calendaires du mois) », les jours remuneres etant « le nombre de
/// jours calendaires desquels sont retires les jours d'absence ne donnant pas lieu a maintien de la remuneration ». La
/// correction du temps partiel s'applique ensuite (§ 910 ; l'exemple du § 770 multiplie les deux rapports).
///
/// Les jours d'un horaire que l'activite partielle reduit comptent pour la part de leurs heures qui se travaille (§ 1080 :
/// « le plafond est réduit en application des règles de droit commun applicables en cas de recours au temps partiel », et
/// l'exemple d'avril, « x (15 jours / 30 jours) x (75,835/151,67) + [...] x (15 jours / 30 jours) »).
pub fn plafond_de_la_periode(
    periode: &Periode, sans_remuneration: &JoursSansRemuneration, temps_partiel: Option<(Heures, Heures)>, pss: &dyn Fn(Annee) -> R<Pss>,
) -> R<Montant> {
    let prorata = prorata_calendaire(periode, sans_remuneration, pss)?;
    match temps_partiel {
        Some((contrat, reference)) if contrat < reference => {
            let Some(entiere) = NonNul::de(reference).filter(|_| reference > Heures::ZERO) else {
                return Err(socle::refus!("durée de référence du temps partiel nulle ou négative : {}", dit(reference)));
            };
            Ok(crate::regles::regles()?.plafond_d_un_temps_partiel.corrige.de(prorata, contrat, entiere).au_centime())
        }
        _ => Ok(prorata.au_centime()),
    }
}

/// Le prorata de `plafond_de_la_periode`, exact.
fn prorata_calendaire(periode: &Periode, sans_remuneration: &JoursSansRemuneration, pss: &dyn Fn(Annee) -> R<Pss>) -> R<Montant> {
    let regles = crate::regles::regles()?;
    let reduit = match sans_remuneration.jours.is_empty() {
        true => regles.plafond_d_un_mois_commence.reduit,
        false => regles.plafond_d_une_absence.reduit,
    };
    let mut prorata: Montant = nulle();
    for mois in periode.mois() {
        let Some(commun) = periode.croise(&Periode::du_mois(mois)) else { continue };
        let entiers = commun.jours().filter(|j| !sans_remuneration.jours.contains(j) && !sans_remuneration.reduits.contains_key(j));
        let (mensuel, du_mois) = (pss(mois.annee())?.mensuel(), Jours::d_un_mois(mois));
        prorata += reduit.de(mensuel, Jours::du_compte(socle::compte::Compte::de(entiers)), du_mois);
        for (_, part) in sans_remuneration.reduits.iter().filter(|(j, _)| commun.contient(j) && !sans_remuneration.jours.contains(j)) {
            prorata += regles.plafond_d_une_activite_partielle.reduit.de(mensuel, Jours::UN, du_mois) * *part;
        }
    }
    Ok(prorata)
}

/// LES JOURS D'ABSENCE SANS REMUNERATION D'UNE PAIE, qui reduisent son plafond (`plafond_de_la_periode`) : CSS R. 242-2, I,
/// al. 4, dernier tiret ; BOSS, assiette generale, § 820-900 (`boss/boss-assiette-generale-20260801.txt`, l. 1142-1203).
/// Un jour y entre quand l'absence de ce jour « ne donne pas lieu a un maintien de la remuneration par l'employeur »
/// (§ 840) ; une absence « partiellement ou totalement remuneree par l'employeur, sous forme de versement visant au
/// maintien de salaire » n'y entre pas (§ 820). Seules les journees d'absence totale comptent (§ 890), de date a date, les
/// jours de repos et feries compris (§ 900). Qui sont ces jours, la deduction du mois d'un permanent le dit
/// (`engagement::conges::lignes_du_mois`, avec les § 860 et 920) ; ce type ne fait que les porter, et les jours `reduits`
/// par l'activite partielle, chacun avec la part de son horaire qui se travaille.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct JoursSansRemuneration {
    jours: BTreeSet<Jour>,
    reduits: BTreeMap<Jour, Coefficient>,
}

impl JoursSansRemuneration {
    /// Aucun jour : une paie sans absence non remuneree.
    pub fn aucun() -> JoursSansRemuneration {
        JoursSansRemuneration::default()
    }

    /// Ces jours.
    pub fn de(jours: BTreeSet<Jour>) -> JoursSansRemuneration {
        JoursSansRemuneration { jours, reduits: BTreeMap::new() }
    }

    /// Les memes, et ces jours que l'activite partielle reduit.
    pub fn avec_les_reduits(self, reduits: BTreeMap<Jour, Coefficient>) -> JoursSansRemuneration {
        JoursSansRemuneration { reduits, ..self }
    }

    /// Ces jours, sans `jours` : ceux que la paie maintient finalement (le complement d'un maintien garanti en net, que
    /// seul le calcul de la paie connait : `engagement::maintien::Reconstitue::maintenus`), ou ceux d'un arret pour le
    /// mois « s'il avait continue de travailler » (`engagement::maintien::Reconstitution::arrets`).
    pub fn hors(&self, jours: &BTreeSet<Jour>) -> JoursSansRemuneration {
        JoursSansRemuneration {
            jours: self.jours.difference(jours).copied().collect(),
            reduits: self.reduits.iter().filter(|(j, _)| !jours.contains(j)).map(|(j, p)| (*j, *p)).collect(),
        }
    }
}

// ------------------------------------------------------------ la regularisation sur l'annee

/// LES ASSIETTES QUI SE REGULARISENT SUR L'ANNEE CIVILE, d'une paie ou d'une somme de paies (CSS R. 242-2, II : « Les
/// cotisations calculees dans la limite d'un plafond annuel sont regularisees chaque mois ») :
/// - `t1` : la remuneration dans la limite du plafond (la vieillesse plafonnee, le FNAL, la tranche 1 de la retraite
///   complementaire et de la prevoyance : R. 242-2, II ; BOSS, assiette generale, § 1220-1240 ; lettre circulaire Acoss
///   2013-019, annexe 1, « Regularisation progressive ») ;
/// - `t2` : au-dela du plafond, dans la limite de `TranchesDuPlafond::t2` plafonds ; `t1_t2` : dans cette limite ; `cet` :
///   la remuneration dans cette limite quand elle depasse le plafond (la retraite complementaire : ANI Agirc-Arrco du
///   17/11/2017, art. 44, « Les versements de cotisations donnent lieu a une regularisation progressive telle que prevue
///   au II. de l'article R. 242-2 du code de la securite sociale », circulaire 2018-09-DC, l. 1642-1643 ; cahier
///   Agirc-Arrco CT2026). Pour la CET, sa base regularisee devient celle de toute l'annee (la remuneration dans la limite
///   de la tranche 2) des que la somme des remunerations depasse la somme des plafonds, et retombe a zero en dessous :
///   Audiens le dit, Parametres 2026, « Cas particulier : la CET », exemple 2
///   (`audiens-parametres-2026/Audiens-Parametres-2026.txt`, l. 97-101) : « Pas de CET sur les bulletins de janvier a
///   novembre (car le PSS n'est pas atteint) », « Puis, CET due des lors que le salaire atteint le PSS ➔ la CET sera
///   calculee sur la base de 50 600 € sur le bulletin de decembre » ; l'ANI (art. 37) la dit due « pour les participants
///   dont la remuneration excede le plafond », et la fiche net-entreprises 2556
///   (`net-entreprises-base-connaissances/net-entreprises-fiche2556-agirc-arrco-fiabilisation-20260708.txt`, l. 89) la
///   suppose regularisee, « y compris sous forme negative » ;
/// - `t2_conventionnelle` : au-dela du plafond, dans la limite de `TranchesDuPlafond::t2_conventionnelle` plafonds (la
///   prevoyance), regularisee comme la tranche 1 : la prevoyance est assise sur « la rémunération brute annuelle servant de
///   base aux cotisations de la sécurité sociale » (3090, 12.6.1), dont le plafond est celui de L. 241-3 (1285, XII.2) ; la
///   FAQ DSN des organismes complementaires dit cette tranche « pouvant etre negative par effet de regularisation
///   progressive » ;
/// - `abattue_csg` : la part de la remuneration que l'abattement de la CSG abat, dans la limite de `limite_abattement_csg`
///   plafonds (CSS L. 136-2, I ; BOSS, assiette generale, § 290 : le « plafond annuel », calcule comme celui de la
///   vieillesse, « voir le chapitre 6 », sa section 3, la regularisation, comprise).
/// Chacune se regularise sur son propre cumul (`CumulDeLAssiette`), des paies qui la portent (`PorteesParLaPaie`) et sur
/// la remuneration qu'elle compte (`RemunerationsRegularisees`). Textes : `atelier/reference/sources/` (le barème,
/// `regularisation_du_plafond`, les cite). Une assiette regularisee peut etre negative (la FAQ des organismes complementaires le dit de la tranche B) : la DSN la declare signee.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Regularisees {
    pub t1: Montant,
    pub t2: Montant,
    pub t2_conventionnelle: Montant,
    pub t1_t2: Montant,
    pub cet: Montant,
    pub abattue_csg: Montant,
}

impl Regularisees {
    /// Aucune.
    pub const ZERO: Regularisees = Regularisees {
        t1: Montant::ZERO,
        t2: Montant::ZERO,
        t2_conventionnelle: Montant::ZERO,
        t1_t2: Montant::ZERO,
        cet: Montant::ZERO,
        abattue_csg: Montant::ZERO,
    };

    /// CELLES QU'UN ANCIEN LOGICIEL A APPLIQUEES a la somme `r` de ses paies de l'annee, la somme de leurs tranches 1 etant `t1` : ce qui la depasse est en
    /// tranche 2, et la CET porte sur le tout des que la tranche 1 n'en est pas l'entier. Ses pieces ne disent que la
    /// tranche 1 : les autres sont ce qui reste, sous la plus petite de leurs limites.
    pub fn d_un_ancien_logiciel(r: RemunerationsRegularisees, t1: Montant) -> Regularisees {
        let au_dela = r.cotisations - t1;
        Regularisees {
            t1,
            t2: au_dela,
            t2_conventionnelle: au_dela,
            t1_t2: r.cotisations,
            cet: if t1 < r.cotisations { r.cotisations } else { Montant::ZERO },
            abattue_csg: r.brut,
        }
    }

    /// Celles d'une remuneration `remuneration` sous un plafond `plafond` (d'une paie, ou de l'annee : deux sommes),
    /// `limite_csg` le nombre de plafonds sous lequel la CSG abat, `tranches` les bornes des tranches (le bareme).
    fn sous(remuneration: Montant, plafond: Montant, limite_csg: Coefficient, tranches: &TranchesDuPlafond) -> Regularisees {
        let zero = Montant::ZERO;
        let haut_t2 = plafond * tranches.t2.nombre();
        Regularisees {
            t1: remuneration.min(plafond),
            t2: zero.max(remuneration.min(haut_t2) - plafond),
            t2_conventionnelle: zero.max(remuneration.min(plafond * tranches.t2_conventionnelle.nombre()) - plafond),
            t1_t2: remuneration.min(haut_t2),
            cet: if remuneration > plafond { remuneration.min(haut_t2) } else { zero },
            abattue_csg: remuneration.min(plafond * limite_csg),
        }
    }
}

/// LES REMUNERATIONS QU'UNE PAIE COMPTE DANS SES ASSIETTES REGULARISEES, chacune la sienne :
/// - `cotisations` : la base de calcul des cotisations de securite sociale (BOSS, assiette generale, § 1220 : « la somme
///   des bases de calcul des cotisations »), son brut soumis, le brut abattu quand la deduction forfaitaire specifique
///   abat la vieillesse plafonnee (arrete du 4 septembre 2025, art. 9 : la deduction abat « la base de calcul des
///   cotisations ») ; la tranche 1 et les tranches au-dela la comptent ;
/// - `brut` : son brut soumis a la CSG, entier (d'un apprenti, ce qui depasse son exoneration), que compte la part abattue (BOSS, assiette generale, § 290 :
///   « L'abattement de l'assiette de la CSG de 1,75 % est calcule sur le montant brut des remunerations » ; la CSG n'a
///   pas la deduction forfaitaire specifique, CSS L. 136-1-1).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RemunerationsRegularisees {
    pub cotisations: Montant,
    pub brut: Montant,
}

impl RemunerationsRegularisees {
    /// Une remuneration que chaque assiette compte telle quelle : sans deduction forfaitaire specifique, ou celle que
    /// compte la retraite complementaire d'un intermittent sur l'annee.
    pub fn la_meme(remuneration: Montant) -> RemunerationsRegularisees {
        RemunerationsRegularisees { cotisations: remuneration, brut: remuneration }
    }
}

/// LES ASSIETTES REGULARISEES QU'UNE PAIE PORTE, celles ou elle entre dans le cumul de l'annee (`AnneeAnterieure::ajouter`) :
/// chaque assiette ne cumule que les paies qui la portent.
/// - `Toutes` : la paie d'un salarie au mois, qui applique chacune (`Regularisees`) ;
/// - `SecuriteSociale` : la paie d'un technicien intermittent, qui n'applique que la tranche 1 de la securite sociale (la
///   vieillesse plafonnee et le FNAL : BOSS, assiette generale, § 1230, « l'ensemble des remunerations dues par un meme
///   employeur a un meme salarie, y compris au titre de plusieurs contrats, successifs ou non ») et la part abattue de la
///   CSG (§ 290, « Les regles de calcul du plafond sont les memes »). Les autres tranches ont chez lui leurs propres
///   regles : sa retraite complementaire se compte sur le plafond de l'annee, a part (circulaire Agirc-Arrco 2018-09-DC, annexe A, art. 1, « les
///   remunerations versees dans l'annee par chaque employeur sont traitees de facon distincte, dans les limites
///   annuelles des assiettes T1 et T2 », `tranches_sous_le_plafond_annuel`) : la tranche 2, la tranche 1 + 2 et la CET ;
///   sa prevoyance sur les tranches journalieres (Audiens, Parametres 2026, l. 41-46, « les plafonds applicables sont
///   les plafonds journaliers ») : la tranche 2 conventionnelle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PorteesParLaPaie {
    Toutes,
    SecuriteSociale,
}

/// LE CUMUL DE L'ANNEE D'UNE ASSIETTE REGULARISEE (BOSS, assiette generale, § 1230) : « la somme des remunerations dues
/// depuis le debut de l'annee », « la somme des plafonds applicables au titre de l'ensemble de cette periode d'emploi »,
/// et « le montant des assiettes plafonnees appliquees sur chaque echeance de paie precedente », des seules paies qui la
/// portent (`PorteesParLaPaie`), chacune sur la remuneration qu'elle compte (`RemunerationsRegularisees`).
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CumulDeLAssiette {
    #[serde(with = "socle::grandeurs::ecrit::nombre")]
    remunerations: Montant,
    #[serde(with = "socle::grandeurs::ecrit::nombre")]
    plafonds: Montant,
    #[serde(with = "socle::grandeurs::ecrit::nombre")]
    appliquee: Montant,
}

impl CumulDeLAssiette {
    const RIEN: CumulDeLAssiette = CumulDeLAssiette { remunerations: Montant::ZERO, plafonds: Montant::ZERO, appliquee: Montant::ZERO };

    fn sous_le_plafond(plafond: Montant) -> CumulDeLAssiette {
        CumulDeLAssiette { plafonds: plafond, ..CumulDeLAssiette::RIEN }
    }

    fn ajouter(&mut self, remuneration: Montant, plafond: Montant, appliquee: Montant) {
        self.remunerations += remuneration;
        self.plafonds += plafond;
        self.appliquee += appliquee;
    }

    /// Les assiettes de la somme des remunerations sous la somme des plafonds, la paie de remuneration `remuneration` et
    /// de plafond `plafond` comprise ; l'appelant en prend celle de ce cumul et en retire `appliquee`.
    fn jusqu_a(&self, remuneration: Montant, plafond: Montant, limite_csg: Coefficient, tranches: &TranchesDuPlafond) -> Regularisees {
        Regularisees::sous(self.remunerations + remuneration, self.plafonds + plafond, limite_csg, tranches)
    }
}

/// CE QUI PRECEDE UNE PAIE DANS L'ANNEE CIVILE, chez la compagnie (CSS R. 242-2, II : l'employeur « fait masse [...] des
/// sommes dues au titre des periodes de travail comprises entre cette echeance et le premier jour de l'annee ou le jour
/// de l'embauche » ; BOSS, assiette generale, § 1230) : un cumul par assiette regularisee (`CumulDeLAssiette`), chacun
/// des paies qui portent l'assiette et sur la remuneration qu'elle compte : la vieillesse plafonnee sur la base de calcul
/// des cotisations, la part abattue de la CSG sur le brut entier. Elle part de rien (`debut`), et chaque paie qui se
/// regularise s'y ajoute (`ajouter`). Ce qu'une paie y ajoute, partie de rien, s'ecrit avec elle (son apport a l'annee) ;
/// l'annee d'une paie joint ceux des paies qui la precedent (`joindre`).
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AnneeAnterieure {
    t1: CumulDeLAssiette,
    t2: CumulDeLAssiette,
    t2_conventionnelle: CumulDeLAssiette,
    t1_t2: CumulDeLAssiette,
    cet: CumulDeLAssiette,
    abattue_csg: CumulDeLAssiette,
}

impl AnneeAnterieure {
    /// Rien avant : le premier jour de l'annee, ou de l'embauche.
    pub fn debut() -> AnneeAnterieure {
        AnneeAnterieure::sous_le_plafond_annuel(Montant::ZERO)
    }

    /// RIEN AVANT, SOUS LE PLAFOND DE L'ANNEE `plafond_annuel` : l'annee de la retraite complementaire d'un intermittent
    /// (`tranches_sous_le_plafond_annuel`). Le plafond est celui de l'annee entiere des le premier jour, « quelle que soit
    /// la duree du travail » (Audiens, Parametres 2026, l. 67-69) : une paie ne l'augmente pas (elle s'ajoute avec un
    /// plafond nul, `ajouter`).
    pub fn sous_le_plafond_annuel(plafond_annuel: Montant) -> AnneeAnterieure {
        let c = CumulDeLAssiette::sous_le_plafond(plafond_annuel);
        AnneeAnterieure { t1: c, t2: c, t2_conventionnelle: c, t1_t2: c, cet: c, abattue_csg: c }
    }

    /// Une paie anterieure qui se regularise : les remunerations qu'elle compte, son plafond, et les assiettes qu'elle a
    /// appliquees, telles qu'elle les a ecrites (celles d'une paie corrigee depuis comprises : la suivante rattrape
    /// l'ecart), dans les seules assiettes qu'elle porte (`portees`).
    pub fn ajouter(&mut self, portees: PorteesParLaPaie, remunerations: RemunerationsRegularisees, plafond: Montant, appliquees: Regularisees) {
        let (c, b) = (remunerations.cotisations, remunerations.brut);
        self.t1.ajouter(c, plafond, appliquees.t1);
        self.abattue_csg.ajouter(b, plafond, appliquees.abattue_csg);
        if portees == PorteesParLaPaie::Toutes {
            self.t2.ajouter(c, plafond, appliquees.t2);
            self.t2_conventionnelle.ajouter(c, plafond, appliquees.t2_conventionnelle);
            self.t1_t2.ajouter(c, plafond, appliquees.t1_t2);
            self.cet.ajouter(c, plafond, appliquees.cet);
        }
    }

    /// CE QU'UNE PAIE A AJOUTE, `apport` (partie de `debut`), en plus : chaque cumul fait la somme.
    pub fn joindre(&mut self, apport: &AnneeAnterieure) {
        for (c, a) in [
            (&mut self.t1, apport.t1),
            (&mut self.t2, apport.t2),
            (&mut self.t2_conventionnelle, apport.t2_conventionnelle),
            (&mut self.t1_t2, apport.t1_t2),
            (&mut self.cet, apport.cet),
            (&mut self.abattue_csg, apport.abattue_csg),
        ] {
            c.ajouter(a.remunerations, a.plafonds, a.appliquee);
        }
    }
}

/// COMMENT LE PLAFOND D'UNE PAIE TIENT COMPTE DE L'ANNEE : il se regularise sur ce qui la precede (`Regularise`, CSS
/// R. 242-2, II), ou il est celui de la paie seule (`ParPaie`) : BOSS, assiette generale, § 1250, « Les salaries
/// beneficiant de taux, d'assiettes ou de montants specifiques ou forfaitaires de cotisations [...] ne sont pas eligibles
/// au principe de regularisation des cotisations plafonnees : pour ces salaries, l'assiette plafonnee applicable lors de
/// chaque paie ne prend pas en compte la ou les assiettes plafonnees appliquees lors des echeances precedentes » ; qui
/// l'est, `se_regularise` le dit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Plafonnement {
    ParPaie,
    Regularise(AnneeAnterieure),
}

/// LA PAIE D'UN ARTISTE (`artiste`) OU D'UN TECHNICIEN, PERMANENT OU INTERMITTENT, SE REGULARISE-T-ELLE SUR L'ANNEE CIVILE ?
/// Le droit commun regularise (CSS R. 242-2, II ; BOSS, assiette generale, § 1220-1230), quel que soit le contrat : « Les
/// remunerations prises en compte sont l'ensemble des remunerations dues par un meme employeur a un meme salarie, y
/// compris au titre de plusieurs contrats, successifs ou non » (§ 1230) ; l'artiste en sort, permanent ou non (§ 1250, les
/// salaries a taux specifiques ; § 1090 : « Sont notamment vises les artistes du spectacle »). Ses paies n'entrent pas
/// dans le cumul des autres : celles d'un artiste qui a aussi un contrat de technicien a la compagnie (aucun texte ne
/// joint le § 1230 et le § 1250 : `decisions::ArtisteEtTechnicien`). Textes : `boss/boss-assiette-generale-20260801.txt`, l. 1697-1740 ; le bareme les cite
/// (`regularisation_du_plafond`).
pub fn se_regularise(artiste: bool) -> R<bool> {
    if !artiste {
        return Ok(true);
    }
    Ok(crate::regles::regles()?.decisions.artiste_et_technicien.paies.fait(|c| match c {
        crate::decisions::PaiesDUnArtiste::APart => false,
    }))
}

/// LES ASSIETTES PLAFONNEES D'UNE PAIE : celles qui se regularisent (`regularisees`), et le brut dans la limite des
/// plafonds de l'Apec d'un permanent (`apec`, `TranchesDuPlafond::apec`), qui ne se regularise pas, comme le chomage
/// (`chomage`) : aucun texte depose ne dit la regularisation de ces contributions (la fiche Unedic ne dit que l'identite
/// de leur assiette avec celle de la securite sociale), et seul se regularise ce qu'un texte depose fonde (Leandre,
/// 19/11/2026).
///
/// Assiettes plafonnées d'une paie : celles qui se régularisent : tranches 1 et 2, T2 conventionnelle, T1 + T2, CET,
/// part abattue de la CSG, `Regularisees` ; et le brut dans la limite des plafonds de l'Apec, `apec`, qui ne se
/// régularise pas, comme l'assiette du chômage, `droit::plafond::chomage` ; le seul calcul,
/// `droit::plafond::assiettes_plafonnees`, qui exige le plafonnement.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AssiettesPlafonnees {
    pub regularisees: Regularisees,
    pub apec: Montant,
}

/// L'ASSIETTE DU CHOMAGE D'UNE PAIE (le chomage et l'AGS d'un permanent, le chomage d'un intermittent) : la remuneration
/// `remuneration` qui y entre (le brut soumis, et sous deduction forfaitaire specifique les frais qu'elle reintegre) dans la limite des plafonds du chomage de la paie
/// (`TranchesDuPlafond::chomage` fois `plafond`), sans regularisation (`AssiettesPlafonnees`).
pub fn chomage(remuneration: Montant, plafond: Montant, tranches: &TranchesDuPlafond) -> Montant {
    remuneration.min(plafond * tranches.chomage.nombre())
}

/// CE QUE LES PAIES DE L'ANNEE CIVILE D'UN SALARIE, CHEZ LA COMPAGNIE, COMPTENT POUR LA LIMITE D'EXCLUSION DE L'ASSIETTE DES
/// CONTRIBUTIONS DE L'EMPLOYEUR A LA PREVOYANCE (CSS D. 242-1 ; BOSS, protection sociale complementaire, § 170-180 :
/// « Le montant annuel des contributions des employeurs ») : ce que l'employeur a verse en prevoyance et en sante
/// (`contributions`), la remuneration soumise a cotisations de securite sociale, sans ce qui en a ete reintegre (§ 80-100 :
/// « la part des contributions de l'employeur pour le financement d'un régime de prévoyance complémentaire qui excède les
/// limites » n'est « pas prise en compte » ; `remunerations`), et ce qui a deja ete reintegre (`reintegree`). Le meme
/// modele que `CumulDeLAssiette` : chaque paie en ajoute sa part, partie de rien, et la suivante joint celles d'avant.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CumulDeLaPrevoyance {
    #[serde(with = "socle::grandeurs::ecrit::nombre")]
    pub contributions: Montant,
    #[serde(with = "socle::grandeurs::ecrit::nombre")]
    pub remunerations: Montant,
    #[serde(with = "socle::grandeurs::ecrit::nombre")]
    pub reintegree: Montant,
}

impl CumulDeLaPrevoyance {
    /// Rien avant : le premier jour de l'annee.
    pub const RIEN: CumulDeLaPrevoyance = CumulDeLaPrevoyance { contributions: Montant::ZERO, remunerations: Montant::ZERO, reintegree: Montant::ZERO };

    /// Ce qu'une paie a ajoute, `apport`, en plus.
    pub fn joindre(&mut self, apport: &CumulDeLaPrevoyance) {
        self.contributions += apport.contributions;
        self.remunerations += apport.remunerations;
        self.reintegree += apport.reintegree;
    }
}

/// LA LIMITE D'EXCLUSION DE L'ANNEE, sur la remuneration `remunerations` de l'annee jusqu'a la paie et le plafond annuel
/// `plafond_annuel` : `du_plafond` du plafond plus `de_la_remuneration` de la remuneration, au plus `au_plus_du_plafond`
/// du plafond. Les deux montants tires du plafond s'arrondissent comme les exemples du BOSS les comptent.
pub fn limite_de_la_prevoyance(limite: &crate::forme_bareme::LimiteDeLaPrevoyance, plafond_annuel: Montant, remunerations: Montant) -> Montant {
    let fixe = limite.arrondi.de(plafond_annuel.fois_taux(limite.du_plafond));
    let maximum = limite.arrondi.de(plafond_annuel.fois_taux(limite.au_plus_du_plafond));
    (fixe + remunerations.fois_taux(limite.de_la_remuneration)).min(maximum)
}

/// CE QUE LA PAIE REINTEGRE DANS L'ASSIETTE DES COTISATIONS de ses contributions de l'employeur a la prevoyance et a la
/// sante : l'annee se compte jusqu'a elle (`avant`, ce que les paies validees d'avant dans l'annee ont compte, et la paie,
/// ses `contributions` et sa `remuneration`) ; ce que les contributions de l'annee depassent la limite de l'annee
/// (`limite_de_la_prevoyance`) est l'excedent de l'annee a ce jour (BOSS, protection sociale complementaire, § 110 :
/// « La fraction des contributions excédant la limite doit être intégrée dans l'assiette des cotisations de sécurité
/// sociale ») ; la paie en reintegre ce que les paies d'avant n'ont pas reintegre. La limite est celle de l'annee : un
/// « montant forfaitaire » exprime en pourcentage du plafond annuel (§ 120, `atelier/reference/sources/boss/
/// boss-protection-sociale-complementaire-20260101.txt` l. 164-165), sur « Le montant annuel des contributions » (§ 170,
/// l. 280) ; ce qui se reintegre sur l'annee est donc l'excedent de l'annee, et lui seul. Quand la remuneration de l'annee
/// fait monter la limite apres un excedent (une prime de decembre), la paie rend ce que l'annee avait reintegre de trop
/// (un montant negatif), avec ou sans contribution patronale a elle.
pub fn prevoyance_a_reintegrer(
    limite: &crate::forme_bareme::LimiteDeLaPrevoyance, plafond_annuel: Montant, avant: &CumulDeLaPrevoyance, contributions: Montant, remuneration: Montant,
) -> Montant {
    let a_ce_jour = limite_de_la_prevoyance(limite, plafond_annuel, avant.remunerations + remuneration);
    Montant::ZERO.max(avant.contributions + contributions - a_ce_jour) - avant.reintegree
}

/// LA PAIE OU LA CONTRIBUTION D'EQUILIBRE TECHNIQUE DE L'ANNEE BASCULE : le critere de `Regularisees::sous` (la somme des
/// remunerations de l'annee depasse la somme des plafonds, celles du cumul de la CET) change avec elle. `Due` : la somme passe au-dessus ;
/// la CET devient due sur toute la remuneration de l'annee. `Rendue` : elle repasse au plus a la somme des plafonds ;
/// la CET de l'annee se rend.
///
/// Bascule de la contribution d'équilibre technique : la paie où la rémunération de l'année passe au-dessus de la somme
/// de ses plafonds, ou repasse dessous : la CET de l'année devient due, ou se rend ; jugée par `BasculeDeLaCet::entre`
/// sur l'année avant la paie et l'année jusqu'à elle, un mois découpé entre l'année avant sa première période et
/// l'année après sa dernière, dite par un avis de la paie du mois, `calcul::avis_de_la_bascule`) ; l'année de part et
/// d'autre d'une période qui se régularise ou dont la retraite se compte sur le plafond de l'année, interne au calcul.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BasculeDeLaCet {
    Due,
    Rendue,
}

impl BasculeDeLaCet {
    /// La bascule d'une paie (ou d'un mois decoupe en periodes), de l'annee qui la precede, `avant`, a l'annee jusqu'a
    /// elle comprise, `apres` ; aucune quand le critere est le meme des deux cotes.
    pub fn entre(avant: &AnneeAnterieure, apres: &AnneeAnterieure) -> Option<BasculeDeLaCet> {
        let (avant, apres) = (&avant.cet, &apres.cet);
        match (avant.remunerations > avant.plafonds, apres.remunerations > apres.plafonds) {
            (false, true) => Some(BasculeDeLaCet::Due),
            (true, false) => Some(BasculeDeLaCet::Rendue),
            _ => None,
        }
    }
}

/// LES ASSIETTES PLAFONNEES de la paie qui compte les remunerations `remunerations` (`RemunerationsRegularisees`) et de
/// plafond `plafond` (le plafond de la paie, `pour_paie`), `limite_csg` le nombre de plafonds sous lequel la CSG abat (le
/// bareme, `limite_abattement_csg`), `tranches` les bornes des tranches en nombre de plafonds (le bareme,
/// `tranches_du_plafond`) : le seul endroit ou elles se calculent, et elles ne se calculent pas sans dire ce qui precede
/// la paie dans l'annee (`plafonnement`). La part abattue de la CSG se compte sur le brut, les autres sur la base de
/// calcul des cotisations ; l'Apec, sur la base de calcul (un permanent n'a pas de deduction forfaitaire specifique).
///
/// Regularisee : chacune est celle de la somme des remunerations sous la somme des plafonds de son cumul
/// (`CumulDeLAssiette`), de l'annee jusqu'a cette paie comprise, moins ce que les paies d'avant y ont applique (BOSS,
/// assiette generale, § 1230 : « si la somme des remunerations est inferieure a la somme des plafonds, l'assiette
/// plafonnee a retenir pour une echeance de paie donnee est egale a la somme des remunerations, diminuee du montant des
/// assiettes plafonnees appliquees sur chaque echeance de paie precedente » ; au-dessus, « egale a la somme des
/// plafonds » diminuee de meme). Elle peut etre negative, ou depasser la remuneration de la paie.
pub fn assiettes_plafonnees(
    remunerations: RemunerationsRegularisees, plafond: Montant, limite_csg: Coefficient, tranches: &TranchesDuPlafond,
    plafonnement: &Plafonnement,
) -> AssiettesPlafonnees {
    let (c, b) = (remunerations.cotisations, remunerations.brut);
    let regularisees = match plafonnement {
        Plafonnement::ParPaie => Regularisees {
            abattue_csg: Regularisees::sous(b, plafond, limite_csg, tranches).abattue_csg,
            ..Regularisees::sous(c, plafond, limite_csg, tranches)
        },
        Plafonnement::Regularise(a) => {
            let de = |cumul: &CumulDeLAssiette, r: Montant| cumul.jusqu_a(r, plafond, limite_csg, tranches);
            Regularisees {
                t1: de(&a.t1, c).t1 - a.t1.appliquee,
                t2: de(&a.t2, c).t2 - a.t2.appliquee,
                t2_conventionnelle: de(&a.t2_conventionnelle, c).t2_conventionnelle - a.t2_conventionnelle.appliquee,
                t1_t2: de(&a.t1_t2, c).t1_t2 - a.t1_t2.appliquee,
                cet: de(&a.cet, c).cet - a.cet.appliquee,
                abattue_csg: de(&a.abattue_csg, b).abattue_csg - a.abattue_csg.appliquee,
            }
        }
    };
    AssiettesPlafonnees { regularisees, apec: c.min(plafond * tranches.apec.nombre()) }
}

/// LES TRANCHES DE LA RETRAITE COMPLEMENTAIRE D'UNE PAIE D'INTERMITTENT, SUR LE PLAFOND DE L'ANNEE : la tranche 1, la
/// tranche 2 et la CET (`Regularisees::t1`, `t2`, `cet` ; les autres champs n'ont pas de sens ici) de la remuneration
/// `remuneration` que la retraite compte, `annee` ce qui la precede dans l'annee chez la compagnie, sous le plafond annuel
/// (`AnneeAnterieure::sous_le_plafond_annuel`). Le meme calcul que celui d'une paie qui se regularise
/// (`assiettes_plafonnees`), une paie n'ajoutant aucun plafond a celui de l'annee. Textes, deux emetteurs :
/// - Audiens, Parametres 2026 (`audiens-parametres-2026/Audiens-Parametres-2026.txt`, l. 66-74) : « Non-cadres : Pour
///   determiner les tranches (T1 et T2), ce sont les plafonds annuels qui doivent etre retenus, quelle que soit la duree
///   du travail » ; « 100 jours de travail remuneres : 50 000 € ➔ T1 = 48 060 € et T2 = 1 940 € » ; et la CET (l. 103-105) :
///   « intermittent du spectacle non-cadre : 35 000 € de salaire brut sur l'annee ➔ CET non due », « 50 000 € [...] ➔ CET
///   due » ;
/// - la circulaire Agirc-Arrco 2018-09-DC, annexe A, art. 1, « Intermittents des professions du spectacle et mannequins »
///   (`agirc-arrco/agirc-arrco-circulaire-2018-09-dc-ani-20171117-20181219.txt`, l. 4246-4248) : « les remunerations
///   versees dans l'annee par chaque employeur sont traitees de facon distincte, dans les limites annuelles des assiettes
///   T1 et T2 telles que definies a l'article 32 ne tenant pas compte de la duree de chaque emploi ».
/// Le moment de la CET est celui d'une paie qui se regularise (`Regularisees`, l'exemple 2 d'Audiens) : rien tant que la
/// remuneration de l'annee reste sous le plafond, toute celle de l'annee a la paie qui le passe (`BasculeDeLaCet`).
pub fn tranches_sous_le_plafond_annuel(remuneration: Montant, tranches: &TranchesDuPlafond, annee: &AnneeAnterieure) -> Regularisees {
    let remunerations = RemunerationsRegularisees::la_meme(remuneration);
    assiettes_plafonnees(remunerations, Montant::ZERO, Coefficient::ZERO, tranches, &Plafonnement::Regularise(*annee)).regularisees
}

use crate::forme_bareme::TranchesDuPlafond;

/// Ce que `pour_paie` lit de l'engagement d'un intermittent.
#[derive(Debug, Clone)]
pub struct EngagementPlafond {
    /// Le statut du salarie est `artiste` (vide compris) ; `false` : `technicien`.
    pub artiste: bool,
    /// La periode de paie.
    pub periode: Periode,
    /// Le contrat, du debut a la fin.
    pub contrat: Periode,
    /// Les jours travailles de la paie, dates (les dates distinctes de toutes les lignes) : l'arrete de 1975 les compte.
    pub dates_travail: Vec<Jour>,
    /// Les jours travailles que la saisie dit (saisis, sinon les dates distinctes).
    pub jours: Jours,
    /// La compagnie ne compte, pour un artiste, que ses jours payes (BOSS § 1090, « il est admis »).
    pub seuls_jours_payes: bool,
}

/// Le plafond d'UNE paie d'intermittent (R. 242-2 : le plafond « retenu pour chaque paie » ; celui d'un permanent :
/// `plafond_de_la_periode`, avec ses absences et son temps partiel).
///
/// Artiste engage moins de cinq jours : 12 x horaire par journee datee de CETTE paie (arrete de 1975 ; aucune journee
/// dans le mois, aucun plafond) ; une journee dite et non datee refuse, une date hors de la periode de paie aussi.
///
/// Tout autre intermittent : le prorata calendaire de la part du contrat que couvre la periode de paie
/// (`plafond_de_la_periode`, R. 242-2, I, al. 3 ; BOSS § 700 et 740), quels que soient les jours travailles, sauf
/// pour un artiste dont la compagnie ne compte que les jours payes (`EngagementPlafond::seuls_jours_payes`), au plus ceux que la
/// periode couvre. Aucun autre jour n'en sort : l'artiste « n'est pas eligible a la reduction du plafond » (BOSS § 1090), et
/// le moteur ne connait aucun jour d'absence sans remuneration d'un technicien intermittent (`Engagement::sans_remuneration` n'est deduit que du
/// mois d'un salarie au mois). Sans correction du temps partiel : le moteur ne la calcule que pour un contrat paye au
/// mois (`engagement::calcul::plafond_de_l_engagement`).
pub fn pour_paie(e: &EngagementPlafond, pss: &dyn Fn(Annee) -> R<Pss>) -> R<Montant> {
    if !engagement_court(&e.contrat, e.artiste)? {
        let couverte = e.periode.croise(&e.contrat).ok_or_else(|| {
            socle::refus!(
                "la période de paie du {} au {} ne touche pas le contrat du {} au {}",
                e.periode.debut().iso(), e.periode.fin().iso(), e.contrat.debut().iso(), e.contrat.fin().iso())
        })?;
        if e.artiste && e.seuls_jours_payes {
            let couverts = Jours::du_compte(socle::compte::Compte::de(couverte.jours()));
            let entier = prorata_calendaire(&couverte, &JoursSansRemuneration::aucun(), pss)?;
            let tous = NonNul::de(couverts).ok_or_else(|| socle::fichiers::absent("les jours du contrat"))?;
            return Ok(crate::regles::regles()?.plafond_des_jours_payes.reduit.de(entier, e.jours.min(couverts), tous).au_centime());
        }
        return plafond_de_la_periode(&couverte, &JoursSansRemuneration::aucun(), None, pss);
    }
    let datees = socle::compte::Compte::de(e.dates_travail.iter().collect::<BTreeSet<_>>());
    if e.jours != Jours::du_compte(datees) {
        return Err(journees_illisibles(&e.contrat, e.jours, datees)?);
    }
    if datees.est_nul() {
        return Ok(Montant::ZERO);
    }
    if let Some(j) = e.dates_travail.iter().find(|j| !e.periode.contient(j)) {
        return Err(socle::refus!(
            "La journée de travail du {} est hors de la période de paie du {} au {}, dont le plafond se calcule sur ses jours.",
            j.jj_mm_aaaa(), e.periode.debut().jj_mm_aaaa(), e.periode.fin().jj_mm_aaaa())
        .selon(&crate::avis::textes()?.plafond_de_chaque_paie));
    }
    plafond_urssaf(&e.contrat, e.artiste, pss, &e.dates_travail)
}
