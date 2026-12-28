//! Le bloc « Changements contrat - S21.G00.41 » d'une DSN mensuelle : ce qui a change d'un contrat deja declare.
//!
//! Cahier technique DSN 2026.1 (`atelier/reference/norme-dsn/texte/`) :
//! - le bloc porte l'ANCIENNE valeur, « Les rubriques doivent etre renseignees avec la valeur avant changement »
//!   (`bloc-S21.G00.41.txt`, p. 215), datee en 41.001, « date de survenance du changement » (p. 216) ;
//! - « Le changement d'une des modalites visees doit imperativement etre declare via un bloc « Changements Contrat -
//!   S21.G00.41 » », un bloc par modalite, « meme si plusieurs changements sont concomitants », dans « la DSN du mois
//!   ou le service prend connaissance de ces modifications » (`chapitre-2-principes-de-constitution.txt`, § 2.1.2.5.2,
//!   p. 25) ; CCH-13 et § 4.4.14.2 a (`chapitre-4-controles.txt`, p. 103) ;
//! - jamais un identifiant et une modalite dans le meme bloc (CCH-16, principe b) ; la profondeur de recalcul 41.028
//!   sur le bloc le plus ancien d'une modalite, au premier jour d'un mois civil ou a la date de debut du contrat
//!   (principe c, CCH-11 a 15 de 41.028, p. 226 ; § 2.1.2.5.2, p. 26), jamais pour un identifiant (principe d) ;
//! - un identifiant (date de debut 41.021, SIRET 41.012) se change « obligatoirement des la premiere DSN mensuelle dans
//!   laquelle est utilisee la nouvelle identite » (§ 2.1.2.3.1, p. 20) ; sa date « peut correspondre a toute date »,
//!   sauf celle du SIRET, « date d'effet du changement d'employeur » (p. 21) ;
//! - ce qui n'a pas de rubrique en bloc 41 (libelle de l'emploi, date de fin, taux AT) se change en reecrivant le bloc
//!   40 (§ 2.1.2.4, p. 21-22) : rien a faire ici.
//!
//! Une modalite declaree a tort, que la DSN d'un mois suivant corrige avec la paie (`modalites_corrigees`), porte la valeur
//! JUSTE, datee du premier mois mal declare (§ 2.1.2.5.2, p. 25) ; un changement en cours de mois que la DSN n'a pas dit, ou
//! mal date, se declare a son jour, avec la valeur d'avant lui.
//!
//! CE QUI A ETE DECLARE SE LIT, IL NE SE RECALCULE PAS (regle 4) : l'ancienne valeur est celle du bloc 40 du meme contrat
//! dans la DSN du mois le plus recent qui est partie pour lui, ecrit de la paie de ce mois telle que la version de
//! l'engagement sur laquelle elle est partie l'a ecrite (`dsn::bloc_40_declare`, `engagement::etats::paie_declaree`).
//! Un mois produit et pas encore depose n'est pas un declare.
//!
//! LA DATE SE LIT AUSSI, elle ne se pose jamais au 1er du mois par defaut : le lendemain de la fenetre de l'historique
//! de la fiche (salarie ou entreprise) qui a change le champ, la `date_modification` de la saisie du mois (un avenant),
//! le jour d'effet du code risque AT que la fiche Employeur dit, le 1er janvier d'un bareme annuel, ou le premier jour de
//! la periode payee pour ce que le moteur calcule periode par periode (les emplois multiples, 40.036). La date de debut, identifiant que la norme laisse dater
//! de tout jour, se date sans cela du dernier jour du mois declare (`blocs_41`). Un changement sans date refuse ; un changement anterieur
//! au mois (des mois deja declares avec l'ancienne valeur, que la paie n'a pas recalcules) refuse ; un changement en
//! cours de mois refuse sauf pour ce qui ne la decoupe pas (statut BOETH, code risque), pour les identifiants, et pour ce que la
//! paie decoupee en periodes elementaires porte au jour du changement (`periodes`).




use engagement::calcul::Paie;
use droit::contexte::Contexte;
use droit::fiche::{CaseDeFiche, CaseEntreprise, CasePieceEntreprise, CaseSalarie};
use droit::natures::RubriqueDeLaNorme;
use socle::date::Jour;
use Origine::{Entreprise as E, Etablissement, PieceDeLEntreprise as PE, Salarie as S};
use socle::mois::{Graphie, Mois};
use socle::echec::R;

/// Une modalite du contrat qui a sa rubrique en bloc 41 : d'ou son changement tient sa date.
struct Modalite {
    r40: RubriqueDeLaNorme,
    r41: RubriqueDeLaNorme,
    /// La saisie du mois la porte (`date_modification` de l'engagement la date).
    saisie: bool,
    /// D'ou elle vient, hors de la saisie : les cases des fiches dont l'historique la date, et l'etablissement de la
    /// carte.
    origines: &'static [Origine],
    /// Elle vient du bareme de l'annee : elle change au 1er janvier.
    annuelle: bool,
    /// Elle se lit periode de paie par periode de paie (le moteur la calcule chaque mois) : elle change au premier
    /// jour de la periode payee.
    periodique: bool,
    /// Elle peut changer en cours de mois sans decouper la paie : elle ne la change pas (statut BOETH), ou la paie la lit au
    /// dernier jour du mois (le code risque).
    en_cours_de_mois: bool,
    /// Elle peut changer en cours de mois quand la paie se decoupe au jour du changement (`periodes`) : le
    /// statut, la categorie, la PCS et le code emploi que la fiche date, la duree du travail que l'avenant date avec ses
    /// termes d'avant (`avant`), et la proratisation du plafond qui la suit.
    decoupable: bool,
    /// Le dispositif de l'alternance par laquelle commence un CDI : il change le lendemain de sa fin, que la carte dit
    /// (`Alternance::jusqu_au`) ; la paie se decoupe au lendemain d'un apprentissage, et la fin d'une professionnalisation ne la
    /// change pas.
    alternance: bool,
    /// Sa valeur est un code d'une liste de la norme (`droit::natures::ListeDeLaNorme`) : l'ancienne se relit dans son
    /// `enum` et ne s'ecrit en bloc 41 que si la liste de la version du fichier l'a (`relue`).
    liste: Option<Relue>,
}

/// D'ou vient une modalite, hors de la saisie du mois.
#[derive(Clone, Copy)]
enum Origine {
    /// Une case de la fiche du salarie, que son historique date.
    Salarie(CaseSalarie),
    /// Une case de la fiche Employeur, que son historique date.
    Entreprise(CaseEntreprise),
    /// Une case d'une piece de la fiche Employeur, que son historique date.
    PieceDeLEntreprise(CasePieceEntreprise),
    /// L'etablissement que la carte de l'engagement dit : il change par un avenant, que la saisie date.
    Etablissement,
    /// La ligne AT/MP de l'etablissement du salarie, que la notification de la CARSAT date (`codes_risque`).
    CodeRisque,
}

/// L'ancienne valeur d'une modalite a liste, relue dans son `enum`, et le code que le fichier de cette norme en ecrit.
type Relue = fn(&crate::norme::Norme, &str) -> R<&'static str>;

/// L'ancienne valeur `avant` (le bloc 40 declare) dans la liste `T` ; un code qu'elle n'a pas refuse, et le code ne
/// s'ecrit que si la liste de la version du fichier l'a (`dsn::code_admis`).
fn relue<T: droit::natures::ListeDeLaNorme>(norme: &crate::norme::Norme, avant: &str) -> R<&'static str> {
    let v = T::du_code_de_la_norme(avant).ok_or_else(|| {
        socle::refus!(
            "{} « {} » ({}), déclaré : ce n'est pas un code de sa liste dans la norme ; le bloc Changements contrat ne le \
recopie pas. Rien n'est écrit.",
            T::quoi(),
            avant,
            T::RUBRIQUE
        )
    })?;
    crate::dsn::code_admis(norme, v)
}

const fn m(r40: &'static str, r41: &'static str, saisie: bool, origines: &'static [Origine]) -> Modalite {
    Modalite { r40: RubriqueDeLaNorme::du_moteur(r40), r41: RubriqueDeLaNorme::du_moteur(r41), saisie, origines, annuelle: false, periodique: false, en_cours_de_mois: false, decoupable: false, alternance: false, liste: None }
}

/// `m`, une modalite que le decoupage de la paie porte en cours de mois.
const fn d(r40: &'static str, r41: &'static str, saisie: bool, origines: &'static [Origine]) -> Modalite {
    Modalite { decoupable: true, ..m(r40, r41, saisie, origines) }
}

/// Les modalites que le modele fait changer (fiche N8, « Les rubriques 41.0xx, une par une »), chacune avec sa jumelle
/// du bloc 40 (la liste des types, § 4.4.14.1, p. 101-103). Le reste du bloc 41 (fonction publique, regimes speciaux,
/// dispositifs absents du modele, rubriques 40 non ecrites ou fixees par la nature) n'a pas de jumelle qui bouge : rien
/// ne peut en changer.
const MODALITES: [Modalite; 20] = [
    d("S21.G00.40.002", "S21.G00.41.002", true, &[S(CaseSalarie::StatutConventionnel), S(CaseSalarie::StatutCategorielRc), S(CaseSalarie::CodeEmploiFt)]),
    d("S21.G00.40.003", "S21.G00.41.003", true, &[S(CaseSalarie::StatutCategorielRc), S(CaseSalarie::StatutConventionnel), S(CaseSalarie::CodeEmploiFt)]),
    d("S21.G00.40.004", "S21.G00.41.019", true, &[S(CaseSalarie::PcsEse), S(CaseSalarie::CodeEmploiFt)]),
    d("S21.G00.40.005", "S21.G00.41.020", true, &[S(CaseSalarie::CodeEmploiFt)]),
    m("S21.G00.40.007", "S21.G00.41.004", true, &[]),
    Modalite { alternance: true, ..d("S21.G00.40.008", "S21.G00.41.005", true, &[]) },
    m("S21.G00.40.011", "S21.G00.41.006", true, &[]),
    m("S21.G00.40.012", "S21.G00.41.022", true, &[]),
    d("S21.G00.40.013", "S21.G00.41.007", true, &[]),
    Modalite { liste: Some(relue::<droit::natures::ModaliteDuTempsDeTravail>), ..d("S21.G00.40.014", "S21.G00.41.008", true, &[]) },
    m("S21.G00.40.016", "S21.G00.41.010", false, &[Etablissement, E(CaseEntreprise::CodePostal), E(CaseEntreprise::Etablissements)]),
    m("S21.G00.40.017", "S21.G00.41.011", false, &[E(CaseEntreprise::Idcc)]),
    // Le lieu de travail est le SIRET de l'etablissement du salarie (`dsn::bloc_contrat`) : il change avec lui, a la
    // date de la mutation (le SIRET, identifiant, va en 41.012 dans un autre bloc, CCH-16).
    m("S21.G00.40.019", "S21.G00.41.013", false, &[Etablissement]),
    Modalite { liste: Some(relue::<droit::natures::MotifDeRecours>), ..m("S21.G00.40.021", "S21.G00.41.016", true, &[]) },
    m("S21.G00.40.022", "S21.G00.41.023", false, &[E(CaseEntreprise::CongesspectaclesAdherent)]),
    // Le taux de la deduction forfaitaire specifique vient du bareme de l'annee (arrete du 4 septembre 2025, art. 9, II :
    // reduit « au 1er janvier de chaque annee ») et de la fiche (profession, accord du salarie, option de l'employeur).
    Modalite {
        annuelle: true,
        ..m(
            "S21.G00.40.023",
            "S21.G00.41.017",
            false,
            &[
                S(CaseSalarie::DeductionForfaitaire),
                S(CaseSalarie::DeductionForfaitaireAccord),
                E(CaseEntreprise::DeductionForfaitaireOption),
            ],
        )
    },
    // Le code risque est celui de l'etablissement du salarie (`bareme::surcharger`) : il change au jour d'effet que sa
    // notification dit, au 1er janvier, ou avec une mutation. « Dès lors que le code risque a changé [...] il convient de
    // déclarer le changement en utilisant un bloc "Changements contrat" », date de cet effet (fiche net-entreprises 863,
    // `net-entreprises-base-connaissances/net-entreprises-fiche863-code-risque-taux-atmp-20250409.txt`, l. 73-94). La
    // paie d'un mois lit la ligne de son dernier jour : un effet en cours de mois ne la decoupe pas.
    Modalite { annuelle: true, en_cours_de_mois: true, ..m("S21.G00.40.040", "S21.G00.41.024", false, &[Origine::CodeRisque, Etablissement]) },
    // « emplois multiples », « au cours d'une meme periode de paie » (p. 199) : `dsn::emplois_multiples` le calcule
    // chaque mois ; 41.061 est une modalite (§ 4.4.14.1, p. 103).
    Modalite { periodique: true, ..m("S21.G00.40.036", "S21.G00.41.061", false, &[]) },
    Modalite { en_cours_de_mois: true, ..m("S21.G00.40.072", "S21.G00.41.048", false, &[S(CaseSalarie::StatutBoeth)]) },
    // Norme 2027 (P27V01) : « Ancienne application de la proratisation du Plafond de Securite Sociale a hauteur de la
    // quotite de travail » (cahier 2027.1.1, p. 242, `texte-2027/bloc-S21.G00.41.txt` l. 1439-1450 ; modalite, § 4.4.14.1,
    // `chapitre-4-controles.txt` l. 1047). 40.084 change avec le temps partiel (un avenant, date par la saisie), avec
    // la renonciation de l'etablissement (la fiche Employeur) ou avec le statut d'artiste, que la loi exclut de la
    // proratisation (`calcul::plafond_temps_partiel`). Absente des DSN de 2026 : rien de declare, pas de bloc 41.
    d("S21.G00.40.084", "S21.G00.41.066", true, &[S(CaseSalarie::Statut), PE(CasePieceEntreprise::PlafondTempsPartiel)]),
];

/// Le bloc 40 d'un contrat tel qu'une DSN partie l'a declare (`dsn::bloc_40_declare`).
pub struct Declare {
    /// Le mois de cette DSN.
    pub mois: Mois,
    /// Le NIC de l'etablissement qui l'a deposee, et son SIRET (06.001 + 11.001).
    pub nic: droit::fiche::Nic,
    pub siret: droit::fiche::Siret,
    pub bloc: Vec<(RubriqueDeLaNorme, String)>,
}

/// S21.G00.40.001, la date de debut du contrat : la premiere rubrique de son bloc 40.
pub const DEBUT_CONTRAT: RubriqueDeLaNorme = droit::rubrique!("S21.G00.40.001");
/// S21.G00.40.012, la quotite de reference de l'entreprise.
const REFERENCE: RubriqueDeLaNorme = droit::rubrique!("S21.G00.40.012");
/// S21.G00.41.001, la date de la modification : la premiere rubrique d'un bloc 41.
const DATE_41: RubriqueDeLaNorme = droit::rubrique!("S21.G00.41.001");
fn valeur(bloc: &[(RubriqueDeLaNorme, String)], r: RubriqueDeLaNorme) -> Option<&str> {
    bloc.iter().find(|(k, _)| *k == r).map(|(_, v)| v.as_str())
}

fn ddmmaaaa(v: &str) -> Option<Jour> {
    crate::dsn_lue::jour_dsn(v)
}

/// Les jours ou une case d'une fiche datee a change (`depuis` : les jours ou elle prend une valeur) : le `depuis` de
/// chaque valeur qui en suit une autre.
fn changements_dates(depuis: Vec<Option<Jour>>) -> impl Iterator<Item = Jour> {
    depuis.into_iter().skip(1).flatten()
}

/// LES JOURS OU LE CODE RISQUE DE L'ETABLISSEMENT `nic` A CHANGE : les lignes AT/MP datees de la fiche Employeur, celles du
/// siege ou celles que portent ses autres etablissements ; une ligne qui ne change que le taux n'y compte pas.
fn codes_risque(ctx: &Contexte, nic: &droit::fiche::Nic) -> Vec<Jour> {
    let fiche = ctx.entreprise_brute();
    let mut lignes: Vec<(Option<Jour>, Option<droit::bareme::CodeRisqueAt>)> = if ctx.entreprise.nic_principal() == Some(nic) {
        fiche.taux_atmp.iter().flatten().map(|l| (l.depuis, l.valeur.as_ref().and_then(|t| t.code_risque.clone()))).collect()
    } else {
        let du_nic = |l: &Vec<droit::fiche::Etablissement>| l.iter().find(|e| e.nic.as_ref() == Some(nic)).and_then(|e| e.taux_atmp.as_ref()?.code_risque.clone());
        fiche.etablissements.iter().flatten().map(|l| (l.depuis, l.valeur.as_ref().and_then(du_nic))).collect()
    };
    lignes.retain(|(_, code)| code.is_some());
    lignes.sort_by_key(|(depuis, _)| *depuis);
    lignes.windows(2).filter(|w| w[0].1 != w[1].1).filter_map(|w| w[1].0).collect()
}

/// « NOM Prénom, contrat <numéro> » : qui la phrase de refus désigne.
fn qui(p: &Paie) -> String {
    let nom = match p.salarie.nomme() {
        Some(n) => n,
        None => p.salarie.id.as_str().to_string(),
    };
    engagement::numeros::numero_dit(p.engagement.numero.as_ref(), &format!("{}, contrat ", nom), "", &format!("{}, contrat sans numéro", nom))
}

/// La date de la modification (41.001) du changement de `md`, declaree `avant` dans la DSN de `decl.mois`. Refus
/// quand elle ne se lit pas, ou qu'elle ne tombe pas dans le mois declare (voir l'en-tete du module).
fn date_du_changement(ctx: &Contexte, p: &Paie, md: &Modalite, decl: &Declare, mois: Mois, avant: &str, apres: Option<&str>) -> R<Jour> {
    let apres = match apres {
        Some(a) => a,
        None => "(rien)",
    };
    let (debut_m, fin_b) = (mois.premier_jour(), decl.mois.dernier_jour());
    let payee = p.engagement.periode_payee()?;
    let mut candidats: Vec<(Jour, String)> = Vec::new();
    if md.saisie {
        if let Some(j) = p.engagement.date_modification {
            candidats.push((j,"la date de modification de la saisie du mois (`date_modification`)".into()));
        }
    }
    let nic = droit::bareme::etablissement_de(&ctx.entreprise, &p.salarie)?;
    // Sans fiche datee, aucun changement date.
    for origine in md.origines {
        let (depuis, ou, c): (Vec<Option<Jour>>, &str, CaseDeFiche) = match *origine {
            S(c) => (ctx.salarie_brut(&p.salarie.id).into_iter().flat_map(|b| b.depuis(c.into())).collect(), "la fiche du salarié", c.into()),
            E(c) => (ctx.entreprise_brute().depuis(c.into()), "la fiche Employeur", c.into()),
            PE(c) => (ctx.entreprise_brute().depuis(c.into()), "la fiche Employeur", c.into()),
            // L'etablissement est de la carte : un avenant le change, que la saisie date (`date_modification`).
            Etablissement => {
                let mutation = p.engagement.date_modification.filter(|_| decl.nic != nic);
                candidats.extend(mutation.map(|j| (j, "le changement d'établissement de la carte".to_string())));
                continue;
            }
            // Un autre etablissement a sa propre ligne : c'est la mutation qui change le code, pas elle.
            Origine::CodeRisque => {
                let siens = if decl.nic == nic { codes_risque(ctx, &nic) } else { Vec::new() };
                candidats.extend(siens.into_iter().map(|j| (j, "la date d'effet du code risque, sur la fiche Employeur".to_string())));
                continue;
            }
        };
        candidats.extend(changements_dates(depuis).map(|j| (j, format!("{} (`{}`)", ou, c))));
    }
    // Le code risque se lit au dernier jour du mois, meme pour un contrat fini avant : son changement aussi. La date que
    // sa ligne dit vaut mieux que le 1er janvier.
    let du_code_risque = md.origines.iter().any(|o| matches!(o, Origine::CodeRisque));
    let borne = if du_code_risque { mois.dernier_jour() } else { payee.fin() };
    let ligne_datee = du_code_risque && candidats.iter().any(|(j, _)| *j > fin_b && *j <= borne);
    if md.annuelle && decl.mois.annee() < mois.annee() && !ligne_datee {
        candidats.push((debut_m.annee().premier_jour(),"le barème de l'année (il vaut du 1er janvier)".into()));
    }
    if md.periodique {
        // INFERENCE : une valeur qui se lit periode de paie par periode de paie (« emplois multiples »,
        // S21.G00.40.036) change au
        // premier jour de la periode
        // ou elle differe. Elle n'a pu changer qu'au mois declare suivant : sinon, le mois intermediaire, non depose,
        // l'a peut-etre deja changee, et le jour ne se lit plus.
        if decl.mois != mois.precedent() {
            return Err(socle::refus!(
                "{} : {} passe de '{}' (déclaré en {}) à '{}'. Cette valeur se lit période de paie par période de paie : le changement date du premier jour de la période où il a eu lieu, et les mois entre {} et {}, non déposés, ne le disent pas. Déposer d'abord la DSN du mois précédent.",
                qui(p),
                md.r40,
                avant,
                decl.mois.libelle(Graphie::Accentuee),
                apres,
                decl.mois.libelle(Graphie::Accentuee),
                mois.libelle(Graphie::Accentuee)
            ));
        }
        candidats.push((payee.debut(), "la période de paie (la valeur se lit période par période, p. 199)".into()));
    }
    if let Some(fin) = p.engagement.alternance_finie_le().filter(|f| md.alternance && *f < payee.fin()) {
        candidats = vec![(fin.lendemain()?, "la fin de l'apprentissage ou de la professionnalisation que dit la carte".into())];
    }
    candidats.retain(|(j, _)| *j <= borne);
    let mut apres_declare: Vec<&(Jour, String)> = candidats.iter().filter(|(j, _)| *j > fin_b).collect();
    apres_declare.sort_by_key(|(j, _)| *j);
    apres_declare.dedup_by_key(|(j, _)| *j);
    let quoi = format!("{} passe de '{}' (déclaré en {}) à '{}'", md.r40, avant, decl.mois.libelle(Graphie::Accentuee), apres);
    let ou_dater = {
        let mut o = Vec::new();
        if md.saisie {
            o.push("la date de l'avenant (à l'écran : ouvrir la carte de l'engagement, « Modifier l'engagement », puis le mois à \
partir duquel le changement vaut, que l'avertissement demande ; l'avenant prend effet le premier jour de ce mois)"
                .to_string());
        }
        if !md.origines.is_empty() {
            o.push("la date du changement sur la fiche (« à partir du » de l'écran)".to_string());
        }
        o.join(", ou ")
    };
    match apres_declare.as_slice() {
        [] => {
            if let Some((j, d)) = candidats.iter().filter(|(j, _)| *j <= fin_b).max_by_key(|(j, _)| *j) {
                return Err(socle::refus!(
                    "{} : {}. Le changement est daté du {} ({}), donc déjà en vigueur au mois {}, que la DSN déposée a \
déclaré avec l'ancienne valeur. Ce n'est plus un changement du mois mais une correction de mois déjà déclarés, \
avec la régularisation de leurs paies, que cette DSN ne porte pas. Vérifiez la date du changement.",
                    qui(p), quoi, j.jj_mm_aaaa(), d, socle::texte::de(&decl.mois.libelle(Graphie::Accentuee))
                ).selon(&droit::avis::textes()?.correction_dans_la_dsn_suivante));
            }
            Err(socle::refus!(
                "{} : {}, et rien ne dit depuis quand. La DSN déclare l'ancienne valeur et le jour du \
changement, et ce jour ne se devine pas. Datez-le : {}.",
                qui(p), quoi, ou_dater
            ).selon(&droit::avis::textes()?.changement_du_contrat))
        }
        [(j, d)] => {
            if *j < debut_m {
                return Err(socle::refus!(
                    "{} : {}. Le changement est daté du {} ({}), avant {} : il se déclare dans la DSN {}, qui n'est pas \
déposée. La déposer d'abord : elle porte le changement.",
                    qui(p), quoi, j.jj_mm_aaaa(), d, mois.libelle(Graphie::Accentuee), socle::texte::de(&j.mois_civil().libelle(Graphie::Accentuee))
                ));
            }
            // En cours de mois : la paie decoupee au jour du changement le porte (; norme, § 2.1.2.5 p. 22-23 :
            // 41.001 au jour, 41.028 au premier du mois), pour ce que le decoupage sait calculer.
            let sans_effet_sur_la_paie = md.en_cours_de_mois
                || md.alternance && p.engagement.est_ou_fut_une_professionnalisation();
            if *j > debut_m && !sans_effet_sur_la_paie && !(md.decoupable && p.decoupee_le(j)?) {
                let suivant = mois.suivant().premier_jour();
                let comment = if md.decoupable && md.saisie && md.origines.is_empty() {
                    " La paie se découpe au jour d'un avenant quand la saisie dit les termes du contrat d'avant (`avant` : \
`salaire_mensuel` et `quotite_contrat`) ; sinon, le"
                } else if md.decoupable {
                    " Ce changement ne découpe pas la paie : il vient d'ailleurs que de la fiche ou d'un avenant dont la saisie \
dit les termes d'avant (`avant`). Le"
                } else {
                    " Le logiciel ne découpe la paie qu'au jour d'un changement de statut, de catégorie, d'emploi ou de durée du \
travail. Le"
                };
                return Err(socle::refus!(
                    "{} : {}, le {} ({}), en cours de mois.{} dater au premier jour d'un mois : le {} ou le {}.",
                    qui(p), quoi, j.jj_mm_aaaa(), d, comment, debut_m.jj_mm_aaaa(), suivant.jj_mm_aaaa()
                ));
            }
            Ok(*j)
        }
        plusieurs => Err(socle::refus!(
            "{} : {}, et plusieurs changements sont datés depuis la DSN déposée {} ({}). La DSN les déclarerait en \
plusieurs blocs, chacun avec la valeur d'avant lui, que la fiche ne garde pas toutes. Refus : déposer les mois \
intermédiaires, ou ne garder qu'un changement.",
            qui(p),
            quoi,
            socle::texte::de(&decl.mois.libelle(Graphie::Accentuee)),
            plusieurs.iter().map(|(j, d)| format!("{} par {}", j.jj_mm_aaaa(), d)).collect::<Vec<_>>().join(" ; ")
        )),
    }
}

/// Les blocs S21.G00.41 du contrat de `p`, dont le bloc 40 vient d'etre ecrit (`ecrit`), dans la DSN mensuelle de
/// `mois` de l'etablissement `nics[0]`, en norme `norme` ; `decl` : son bloc 40 declare (`dsn::bloc_40_declare`). Vide au
/// premier mois du contrat.
fn blocs_41(ctx: &Contexte, p: &Paie, mois: Mois, norme: &crate::norme::Norme, nics: &[droit::fiche::Nic], ecrit: &[(RubriqueDeLaNorme, String)], decl: &Declare) -> R<Vec<Vec<(RubriqueDeLaNorme, String)>>> {
    let e = &p.engagement;
    // Un versement de rappels d'un contrat fini (`Engagement::fini_avant_son_mois`) ne change rien au contrat.
    if e.numero.is_none() || e.fini_avant_son_mois() {
        return Ok(Vec::new());
    }
    if let engagement::PlaceDuMois::Seul | engagement::PlaceDuMois::Premier = e.place_du_mois()? {
        return Ok(Vec::new());
    }
    let fin_m = mois.dernier_jour();
    let mut identifiants = Vec::new();
    // L'IDENTIFIANT : la date de debut. Il ne change jamais en silence : l'ancienne se declare dans un bloc Changements
    // contrat (41.021), sans quoi les organismes verraient un nouveau contrat (§ 2.1.2.3, p. 20-21). Ce bloc se date du
    // jour que la saisie du mois donne a son avenant ; sinon du dernier jour du mois declare : pour un identifiant autre
    // que le SIRET, « la date de modification du bloc changement peut correspondre a toute date » (§ 2.1.2.3.2, p. 21,
    // `chapitre-2-principes-de-constitution.txt`), au plus tard ce jour-la (CCH-15 de 41.001, p. 217).
    fn debut_declare<'a>(bloc: &'a [(RubriqueDeLaNorme, String)], ou: &str, p: &Paie) -> R<&'a str> {
        valeur(bloc, DEBUT_CONTRAT).ok_or_else(|| socle::refus!("{} : {} ne porte pas la date de début du contrat (S21.G00.40.001).", qui(p), ou))
    }
    let (avant, apres) = (debut_declare(&decl.bloc, "la DSN déposée", p)?, debut_declare(ecrit, "le bloc contrat écrit", p)?);
    if avant != apres {
        let date = match e.date_modification {
            Some(j) => j,
            // Sans avenant date : le dernier jour du mois declare (§ 2.1.2.3.2, ci-dessus).
            None => fin_m,
        };
        if date > fin_m {
            return Err(socle::echec::cle(socle::mots!(
                "{} : l'avenant prend effet le {}, après la fin du mois déclaré : il se déclare dans la DSN du mois où il arrive.",
                qui(p),
                date.jj_mm_aaaa()
            ), "date_modification").selon(&droit::avis::textes()?.changement_du_mois_declare));
        }
        identifiants.push(vec![(DATE_41, date.jjmmaaaa()), (droit::rubrique!("S21.G00.41.021"), avant.to_string())]);
    }
    // L'IDENTIFIANT : l'etablissement. Le contrat etait declare par un autre etablissement : son SIRET, date du jour de
    // la mutation (« la datation precise du changement de SIRET est impactante », p. 21).
    if decl.nic != nics[0] {
        let fin_b = decl.mois.dernier_jour();
        // L'etablissement est celui que l'engagement dit (`engagement::calcul::etablissement_du_contrat`) ; le jour ou il
        // change est celui de l'avenant (`date_modification`).
        let date = p.engagement.date_modification.filter(|j| *j > fin_b && *j <= fin_m);
        let Some(date) = date.as_ref() else {
            return Err(socle::refus!(
                "{} : le contrat était déclaré par l'établissement {} (DSN {}) et l'est maintenant par l'établissement {}. \
La DSN déclare l'ancien établissement et le jour où il change : ouvrez la carte de l'engagement, changez \
l'établissement, « Modifier l'engagement », et dites dans l'avertissement le mois et le jour où il change.",
                qui(p),
                decl.siret,
                socle::texte::de(&decl.mois.libelle(Graphie::Accentuee)),
                nics[0]
            ).selon(&droit::avis::textes()?.changement_d_etablissement));
        };
        identifiants.push(vec![(DATE_41, date.jjmmaaaa()), (droit::rubrique!("S21.G00.41.012"), decl.siret.to_string())]);
    }
    // LES MODALITES : une par bloc, l'ancienne valeur, sa date, la profondeur de recalcul.
    let mut modalites = Vec::new();
    for md in &MODALITES {
        let Some(avant) = valeur(&decl.bloc, md.r40) else {
            // Rien de declare : il n'y a pas d'ancienne valeur (41.048 : un statut BOETH « precedemment declare »,
            // p. 234), mots que la norme repete rubrique par rubrique.
            continue;
        };
        let ramenee;
        let avant = if md.r40 == REFERENCE {
            ramenee = crate::dsn::reference_deja_declaree(norme, p, avant)?;
            ramenee.as_str()
        } else {
            avant
        };
        let apres = valeur(ecrit, md.r40);
        // A la casse pres : « 353b » (le catalogue, la nomenclature de l'Insee) et « 353B » (une fiche) sont un meme code.
        if apres.is_some_and(|a| avant.eq_ignore_ascii_case(a)) {
            continue;
        }
        let date = date_du_changement(ctx, p, md, &decl, mois, avant, apres)?;
        let debut = ddmmaaaa(debut_declare(ecrit, "le bloc contrat écrit", p)?)
            .ok_or_else(|| socle::refus!("{} : la date de début du bloc contrat écrit (S21.G00.40.001) ne se lit pas.", qui(p)))?;
        let profondeur = date.mois_civil().premier_jour().max(debut);
        let ancienne = match md.liste {
            Some(relue) => relue(norme, avant)?.to_string(),
            None => avant.to_string(),
        };
        modalites.push((
            md.r41,
            vec![
                (DATE_41, date.jjmmaaaa()),
                (md.r41, ancienne),
                (droit::rubrique!("S21.G00.41.028"), profondeur.jjmmaaaa()),
            ],
        ));
    }
    modalites.sort_by_key(|(r, _)| *r);
    identifiants.extend(modalites.into_iter().map(|(_, b)| b));
    Ok(identifiants)
}

/// Une ligne ecrite : sa rubrique et sa valeur.
pub type Ligne = (RubriqueDeLaNorme, String);

/// CE QU'UNE PAIE DIT DU CONTRAT, DE PERIODE EN PERIODE : le premier jour de chacune et son bloc 40. Une paie d'un seul
/// tenant n'en a qu'une, du premier jour de son mois ; une paie que le contrat coupe, une par periode.
pub type PeriodesDuContrat = Vec<(Jour, Vec<Ligne>)>;

/// UN MOIS DECLARE QUE CETTE DSN CORRIGE, pour un contrat : ce que la paie declaree en disait, et ce que la paie corrigee
/// en dit, chacune avec le bareme de ce mois-la.
pub struct MoisCorrige {
    pub mois: Mois,
    /// Le bloc 40 de la paie corrigee, tel qu'a la fin de son mois.
    pub apres: Vec<Ligne>,
    pub declarees: PeriodesDuContrat,
    pub corrigees: PeriodesDuContrat,
}

/// LES VALEURS D'UNE MODALITE `r40` au fil des periodes, chacune au premier jour ou elle vaut ; deux periodes de suite a la
/// meme valeur n'en font qu'une. Une periode dont le bloc 40 ne la dit pas n'y ajoute rien.
fn serie<'a>(periodes: impl Iterator<Item = &'a (Jour, Vec<Ligne>)>, r40: RubriqueDeLaNorme) -> Vec<(Jour, &'a str)> {
    let mut out: Vec<(Jour, &str)> = Vec::new();
    for (jour, bloc) in periodes {
        let Some(v) = valeur(bloc, r40) else { continue };
        if !out.last().is_some_and(|(_, d)| d.eq_ignore_ascii_case(v)) {
            out.push((*jour, v));
        }
    }
    out
}

impl MoisCorrige {
    /// La modalite `r40` a-t-elle ete declaree a tort ce mois-la : une valeur, ou le jour d'un changement ? Un mois dont l'un
    /// des deux cotes ne la dit pas ne se compare pas.
    fn declaree_a_tort(&self, r40: RubriqueDeLaNorme) -> bool {
        let (d, c) = (serie(self.declarees.iter(), r40), serie(self.corrigees.iter(), r40));
        let pareil = d.len() == c.len() && d.iter().zip(&c).enumerate().all(|(i, ((jd, vd), (jc, vc)))| vd.eq_ignore_ascii_case(vc) && (i == 0 || jd == jc));
        !d.is_empty() && !c.is_empty() && !pareil
    }
}

/// LES MODALITES DECLAREES A TORT pour des mois que cette DSN corrige : chaque suite de mois mal declares sans interruption se
/// dit pour elle, de son premier mois.
///
/// UNE VALEUR FAUSSE du debut a la fin : un bloc 41, date du premier mois mal declare, ou du debut du contrat s'il commence
/// apres. « En cas de déclaration dans une DSN précédente d'une valeur
/// erronée pour une modalité de contrat, la valeur à renseigner dans le bloc " Changements Contrat " doit être celle qui
/// aurait dû être déclarée et non pas celle qui avait été déclarée précédemment de manière erronée »
/// (`chapitre-2-principes-de-constitution.txt`, § 2.1.2.5.2, p. 25 ; fiche net-entreprises 2956, un non-cadre declare 02 en
/// janvier 2024 : 41.001 et 41.028 au 01012024, 41.003 = 04).
///
/// UN CHANGEMENT EN COURS DE ROUTE, que la DSN ne disait pas ou disait a un autre jour ou a une autre valeur : il se declare
/// « dans la DSN du mois où le service prend connaissance de ces modifications, même si elles ont eu lieu antérieurement »
/// (meme §), un bloc par changement, a son jour, avec la valeur juste d'avant lui ; la profondeur de recalcul, le debut du
/// premier mois mal declare, sur le plus ancien seulement (p. 26).
///
/// `mois`, dans l'ordre du calendrier. Seules les modalites que l'engagement dit (`Modalite::saisie`) : lui seul se corrige par une regularisation.
fn modalites_corrigees(norme: &crate::norme::Norme, mois: &[MoisCorrige]) -> R<Vec<(RubriqueDeLaNorme, Vec<Ligne>)>> {
    let mut blocs = Vec::new();
    for md in MODALITES.iter().filter(|md| md.saisie) {
        let a_tort: Vec<&MoisCorrige> = mois.iter().filter(|m| m.declaree_a_tort(md.r40)).collect();
        let mut profondeur_de_recalcul = None;
        let mut dits: Vec<(Jour, &str)> = Vec::new();
        for suite in a_tort.chunk_by(|a, b| b.mois == a.mois.suivant()) {
            let premier = suite[0];
            let justes = serie(suite.iter().flat_map(|m| m.corrigees.iter()), md.r40);
            let debut = valeur(&premier.apres, DEBUT_CONTRAT)
                .and_then(ddmmaaaa)
                .ok_or_else(|| socle::refus!("La correction {} : la date de début du contrat (S21.G00.40.001) ne se lit pas.", socle::texte::de(&premier.mois.libelle(Graphie::Accentuee))))?;
            let profondeur = premier.mois.premier_jour().max(debut);
            // Chaque changement a son jour, avec la valeur d'avant ; aucun : la seule valeur juste, du debut.
            match justes.as_slice() {
                [(_, seule)] => dits.push((profondeur, *seule)),
                plusieurs => dits.extend(plusieurs.windows(2).map(|w| (w[1].0, w[0].1))),
            }
            profondeur_de_recalcul = profondeur_de_recalcul.or(Some(profondeur));
        }
        for (n, (date, dite)) in dits.into_iter().enumerate() {
            let ancienne = match md.liste {
                Some(relue) => relue(norme, dite)?.to_string(),
                None => dite.to_string(),
            };
            let mut bloc = vec![(DATE_41, date.jjmmaaaa()), (md.r41, ancienne)];
            if let (0, Some(profondeur)) = (n, profondeur_de_recalcul) {
                bloc.push((droit::rubrique!("S21.G00.41.028"), profondeur.jjmmaaaa()));
            }
            blocs.push((md.r41, bloc));
        }
    }
    blocs.sort_by_key(|(r, _)| *r);
    Ok(blocs)
}

/// Pose les blocs 41 des modalites que cette DSN corrige (`modalites_corrigees`) juste apres le bloc 40 d'un contrat que
/// seule sa correction porte, qui commence a la ligne `debut` du fichier `f`.
pub fn poser_les_corrections(f: &mut crate::dsn::Fichier, debut: usize, mois: &[MoisCorrige]) -> R<()> {
    let fin = fin_du_bloc_40(&f.lignes, debut);
    let neuves: Vec<Ligne> = modalites_corrigees(f.norme()?, mois)?.into_iter().flat_map(|(_, b)| b).collect();
    f.lignes.splice(fin..fin, neuves);
    Ok(())
}

/// Le bloc 40 declare, ses modalites remises a ce que la correction de son mois (`corriges`) redeclare : ce qui change
/// ensuite est un changement du mois, plus une erreur a corriger.
fn declare_corrige(d: &Declare, corriges: &[MoisCorrige]) -> Declare {
    let sienne = corriges.iter().find(|m| m.mois == d.mois);
    let bloc = d.bloc.iter().map(|(r, v)| {
        match sienne.filter(|_| MODALITES.iter().any(|md| md.saisie && md.r40 == *r)).and_then(|m| valeur(&m.apres, *r)) {
            Some(juste) => (*r, juste.to_string()),
            None => (*r, v.clone()),
        }
    });
    Declare { mois: d.mois, nic: d.nic.clone(), siret: d.siret.clone(), bloc: bloc.collect() }
}

/// Pose les blocs 41 du contrat de `p` juste apres son bloc 40, qui commence a la ligne `debut` du fichier `f` ;
/// `corriges` : ses mois que cette DSN corrige.
pub fn poser(f: &mut crate::dsn::Fichier, debut: usize, ctx: &Contexte, p: &Paie, mois: Mois, nics: &[droit::fiche::Nic], declare: Option<&Declare>, corriges: &[MoisCorrige]) -> R<()> {
    let fin = fin_du_bloc_40(&f.lignes, debut);
    // Rien de declare : aucun changement a declarer.
    let norme = f.norme()?;
    let du_mois: Vec<Vec<Ligne>> =
        declare.map(|d| blocs_41(ctx, p, mois, norme, nics, &f.lignes[debut..fin], &declare_corrige(d, corriges))).transpose()?.into_iter().flatten().collect();
    // La profondeur de recalcul ne se dit que sur le bloc le plus ancien d'une modalite (§ 2.1.2.5.2, p. 26) : celui de la
    // correction, quand la meme modalite change aussi ce mois-ci.
    let corrigees = modalites_corrigees(norme, corriges)?;
    let deja = |b: &[Ligne]| corrigees.iter().any(|(r, _)| valeur(b, *r).is_some());
    let du_mois = du_mois.into_iter().map(|b| if deja(&b) { b.into_iter().filter(|(k, _)| *k != droit::rubrique!("S21.G00.41.028")).collect() } else { b });
    let neuves: Vec<Ligne> = du_mois.chain(corrigees.iter().map(|(_, b)| b.clone())).flatten().collect();
    f.lignes.splice(fin..fin, neuves);
    Ok(())
}

/// La ligne qui suit le bloc 40 ecrit a partir de la ligne `debut` : la premiere qui n'est pas de son bloc.
fn fin_du_bloc_40(lignes: &[(RubriqueDeLaNorme, String)], debut: usize) -> usize {
    match lignes[debut..].iter().position(|(k, _)| !k.du_meme_bloc(DEBUT_CONTRAT)) {
        Some(n) => debut + n,
        None => lignes.len(),
    }
}

/// LA DATE DE DEBUT D'UN CONTRAT DECLARE, CORRIGEE APRES LA LIMITE DE L'ANNULE-ET-REMPLACE, par une
/// regularisation (`dsn::Regularisation`) : fiche net-entreprises 1952 (`atelier/reference/sources/
/// net-entreprises-base-connaissances/net-entreprises-fiche1952-correction-date-debut-contrat-20250326.txt`), « Cette
/// donnee peut etre corrigee via un bloc " Changements Contrat - S21.G00.41 " en remplissant les rubriques " Date de la
/// modification - S21.G00.41.001 " et " Ancienne date de debut du contrat - S21.G00.41.021 ". La nouvelle valeur est
/// renseignee au niveau du bloc " Contrat - S21.G00.40 " ». Le bloc 40 vient d'etre ecrit a partir de la ligne `debut`
/// de `lignes`, a la date corrigee ; le bloc 41 se pose juste apres lui.
///
/// - 41.021 : la date declaree, LUE dans la version declaree (`versement_declare`, `debut_contrat` : regle 4), pas celle
///   d'une saisie ;
/// - 41.001 : le jour ou la correction a ete ecrite (« Cette erreur a ete corrigee en paie le 7 fevrier 2018 » ->
///   41.001 = 07022018, l'exemple de la fiche), au plus tard le dernier jour du mois principal declare (CCH-15 de
///   41.001, `bloc-S21.G00.41.txt` p. 217) ; pour un identifiant, « la date de modification du bloc changement peut
///   correspondre a toute date » (§ 2.1.2.3.2, `chapitre-2-principes-de-constitution.txt` p. 21) ;
/// - un identifiant seul dans son bloc, sans profondeur de recalcul (CCH-16, principe d, p. 23 ; fiche 1952 : 41.021
///   « Il n'est pas possible de la declarer avec la rubrique " Profondeur de recalcul de la paie - S21.G00.41.028 " »).
///
/// `r` : la correction du dernier mois qui a declare le contrat (pour un contrat sur plusieurs mois, celle du dernier) ;
/// `nouveau` : la date de debut du bloc 40 ecrit.
///
/// Rien a poser quand la date n'a pas change, ou pour un contrat jamais declare (un contrat ajoute). Refus quand la
/// date declaree n'est pas dite, ou que le jour de la correction n'est pas connu : le bloc ne se devine pas (regle 1).
pub fn ancienne_date_de_debut(lignes: &mut Vec<(RubriqueDeLaNorme, String)>, debut: usize, r: &crate::dsn::Regularisation, nouveau: &Jour, fin_mois: Jour) -> R<()> {
    let e = &r.apres.engagement;
    let numero = engagement::numeros::numero_dit(e.numero.as_ref(), "", "", "sans numéro");
    if r.declare.lignes.is_empty() && r.declare.declaree.is_none() {
        return Ok(());
    }
    let Some(ancienne) = r.declare.debut_contrat else {
        if *nouveau == r.avant.engagement.contrat().debut() {
            return Ok(());
        }
        return Err(socle::echec::refus_avec(
            socle::mots!(
                "Correction de {} (contrat {}) : la date de début passe du {} au {}, et la DSN déposée ne dit pas la date \
déclarée (S21.G00.40.001 du contrat). Le bloc Changements contrat (S21.G00.41.021, fiche net-entreprises 1952) porte la \
date déclarée : elle se lit, elle ne se devine pas. Rien n'est écrit.",
                r.mois,
                numero,
                r.avant.engagement.contrat().debut().jj_mm_aaaa(),
                nouveau.jj_mm_aaaa()
            ),
            socle::echec::Lieu { detail: Some(r.declare.dit()), ..socle::echec::Lieu::default() },
        ));
    };
    if ancienne == *nouveau {
        return Ok(());
    }
    let Some(decidee) = r.decidee_le else {
        return Err(socle::echec::cle(socle::mots!(
            "Correction de {} (contrat {}) : la date de début passe du {} au {} ; le bloc Changements contrat se date du \
jour de la correction (S21.G00.41.001, fiche net-entreprises 1952), et la correction ne le dit pas. Rien \
n'est écrit.",
            r.mois,
            numero,
            ancienne.jj_mm_aaaa(),
            nouveau.jj_mm_aaaa()
        ), "decidee_le"));
    };
    let date = decidee.min(fin_mois);
    let fin = fin_du_bloc_40(lignes, debut);
    let bloc = [(DATE_41, date.jjmmaaaa()), (droit::rubrique!("S21.G00.41.021"), ancienne.jjmmaaaa())];
    lignes.splice(fin..fin, bloc);
    Ok(())
}
