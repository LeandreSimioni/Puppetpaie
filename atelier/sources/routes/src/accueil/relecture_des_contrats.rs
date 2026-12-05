//! LA RELECTURE DES CONTRATS (ticket #844, la page « Mon contrat » de puppetpaie.fr) : une personne depose un ou
//! plusieurs contrats dans `mes-contrats/`, a la racine de l'installation, et la route dit de chacun ce qui s'en lit
//! (`import::contrat_lu`, le seul lecteur de contrats : l'employeur, l'emploi, la convention, les dates, chaque sorte de
//! travail et son prix), puis, ligne par ligne, le minimum de sa convention, s'il est atteint, et l'article qui le fixe
//! (`engagement::minima::minimum_d_une_piece`, le chemin des bulletins de la page des droits : sans compagnie, la grille
//! qui lie au jour de la fin du contrat).
//!
//! Ce qui ne se lit pas se demande sur le contrat a qui il manque, et ne ferme rien d'autre : la convention, le metier,
//! le debut et la fin (une case faite de parties, `ContratDit`), et le prix d'une sorte de travail que le contrat
//! n'imprime pas (`PrixDit`). Un contrat d'une seule sorte de travail sans prix se partage : son brut total divise par
//! sa quantite (Leandre, 05/12/2026 : « 600 € pour 4 cachets, soit 150 € le cachet »). Seules les conventions dont le
//! logiciel envoie le texte entier se relisent (`droit::texte_de_convention::ENVOYEES`) : un contrat d'une autre le
//! dit, et rien ne s'y compte.
//!
//! Sous « Avancé », chaque metier des contrats relus, et tout ce que sa convention lui fixe : l'argent d'abord (le
//! minimum de chaque rubrique, au jour du contrat), puis chaque autre regle, chacune avec le lien vers son article
//! (`droit::source::TexteALire::l_article`). Les regles d'un metier se lisent sans compagnie : la table des minima
//! (`droit::minima::table`) et le releve du metier dans sa convention (`Convention::releve_du_metier`).

use std::path::{Path, PathBuf};

use serde::Serialize;

use droit::catalogue::{CodeDeRubrique, Unite};
use droit::emplois::{CodeEmploi, Metier};
use droit::fiche::Idcc;
use droit::source::TexteALire;
use engagement::ligne::PaiementDeLigne;
use import::contrat_lu::{ContratImprime, LecteurDeContrats, TravailImprime};
use socle::date::{Jour, Periode};
use socle::echec::{Classe, R};
use socle::fichiers::NomDeFichier;
use socle::grandeurs::{Cachets, Montant, MontantUnitaire, Unites};
use socle::texte::{euros, euros_du_taux};

use crate::catalogue::{Acte, Affiche, Ecran, Fiche, Forme, Partie, Refus, Route, OPERATION};
use crate::declaration::{charge, dit as legende};
use crate::enveloppe::{en_json, Charge, Dite, Phrase, Rendu};
use crate::fiches::{CaseDeLaFiche, PartieDeLaFiche};
use crate::ouverture::Choix;

/// Le dossier des contrats a relire, a la racine de l'installation.
pub const MES_CONTRATS: NomDeFichier = NomDeFichier::du_moteur("mes-contrats");

/// La route de ce module, et sa fiche.
pub const ROUTES: &[Fiche] = &[Fiche {
    route: Route::RelectureDesContrats,
    geste: "Relire des contrats déposés : ce qui s'en lit, et le minimum de leur convention.",
    charge: &ChargeRelectureDesContrats::CHARGE,
    exemple: r#"{}"#,
    rend: "phrase (la réponse), reponse : titre (combien de contrats sont sous le minimum, ou qu'ils l'atteignent), manque (ce qui manque sur chaque contrat sous le minimum, en euros, quand il y en a), attend (combien de contrats attendent une réponse, quand il y en a). depot : dossier (mes-contrats/, où poser les contrats), libelle, aide. contrats : titre, contrats (par le nom du fichier) [fichier, marque (sous, au_minimum, a_faire, sans_minimum, hors_convention ou non_lu), dit (les dates, l'employeur, le métier et la convention lus), lignes [marque (sous, au_minimum ou sans_minimum), phrase (le travail et son prix ; sous le minimum : le minimum et ce qui manque), lire (le lien vers l'article qui fixe le minimum : libelle, adresse)], demande (ce qu'il faut dire pour relire le contrat, ou pourquoi il ne se relit pas), cases (les questions : la case dits, ses parties à saisir, contrat prérempli ; la case prix, une par sorte de travail sans prix)], retirer. avance (quand un contrat se relit) : libelle, metiers [titre (le métier et sa convention), regles [dit, lire]] : l'argent d'abord (le minimum de chaque rubrique au jour du contrat), puis chaque autre règle que la convention fixe au métier.",
    refus: &[Refus { classe: Classe::Refuse, corriger: "ce que la phrase nomme ; rien n'est écrit" }, OPERATION],
    pendant_la_demande: crate::catalogue::PendantLaDemande::Servie,
    acte: Acte::Lit,
    phrase: 120,
    ecran: Ecran::Lecture,
}];

charge! {
    /// La charge de `relecture-des-contrats` : ce que la personne dit d'un contrat dont une chose ne se lit pas (aucune :
    /// les contrats tels qu'ils se lisent), et le prix des sortes de travail qu'un contrat n'imprime pas.
    #[derive(Debug)]
    struct ChargeRelectureDesContrats {
        dits: Option<Vec<ContratDit>> = legende("Ce que dit le contrat", "un contrat (le nom de son fichier, parmi ceux de mes-contrats/) et ce que la personne en dit quand il ne se lit pas : sa convention, son métier (parmi les choix de la case), son début et sa fin ; une valeur dite remplace la valeur lue ; absente : les contrats tels qu'ils se lisent"),
        prix: Option<Vec<PrixDit>> = legende("Prix d'une unité", "le prix d'une unité d'une sorte de travail (sa rubrique, parmi les choix de la case) qu'un contrat n'imprime pas, en euros ; absent : le prix se demande"),
    }
}

/// CE QUE LA PERSONNE DIT D'UN CONTRAT qui ne se lit pas entier : le contrat, par le nom de son fichier, et chaque chose
/// qui ne s'y lit pas. Une valeur dite remplace celle qui se lit ; vide, la valeur lue reste.
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct ContratDit {
    contrat: String,
    convention: Option<Idcc>,
    metier: Option<CodeEmploi>,
    du: Option<Jour>,
    au: Option<Jour>,
}

/// Les cases d'un contrat dit, chacune la forme de son type ; la convention et le metier se choisissent dans ce que la
/// route rend.
const PARTIES_DU_CONTRAT: &[Partie] = &[
    Partie { cle: "contrat", libelle: Affiche::new("Contrat"), forme: Forme::Texte, toujours: true },
    Partie { cle: "convention", libelle: Affiche::new("Convention"), forme: Forme::ChoixRendu, toujours: true },
    Partie { cle: "metier", libelle: Affiche::new("Métier"), forme: Forme::ChoixRendu, toujours: true },
    Partie { cle: "du", libelle: Affiche::new("Du"), forme: Forme::Date, toujours: true },
    Partie { cle: "au", libelle: Affiche::new("Au"), forme: Forme::Date, toujours: true },
];

impl crate::declaration::ValeurDeLaCharge<crate::declaration::ParSaForme> for ContratDit {
    const FORME: Forme = Forme::Parties(PARTIES_DU_CONTRAT);
}

/// LE PRIX D'UNE SORTE DE TRAVAIL que le contrat n'imprime pas, dit par la personne : le contrat, la rubrique du
/// travail, et ce que paie une unite.
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct PrixDit {
    contrat: String,
    travail: CodeDeRubrique,
    prix: Option<MontantUnitaire>,
}

/// Les cases d'un prix dit.
const PARTIES_DU_PRIX: &[Partie] = &[
    Partie { cle: "contrat", libelle: Affiche::new("Contrat"), forme: Forme::Texte, toujours: true },
    Partie { cle: "travail", libelle: Affiche::new("Travail"), forme: Forme::ChoixRendu, toujours: true },
    Partie { cle: "prix", libelle: Affiche::new("Prix"), forme: Forme::Montant, toujours: true },
];

impl crate::declaration::ValeurDeLaCharge<crate::declaration::ParSaForme> for PrixDit {
    const FORME: Forme = Forme::Parties(PARTIES_DU_PRIX);
}

pub fn route(inst: &Path, nom: Route, charge: &Charge) -> R<Rendu> {
    match nom {
        Route::RelectureDesContrats => en_json(relecture(inst, charge.lire()?)?),
        autre => Err(crate::enveloppe::route_inconnue(autre.nom())),
    }
}

// ------------------------------------------------------------------------------------------------ la reponse

/// CE QUE LA ROUTE REND : la reponse, le depot, les contrats, et sous « Avancé » les regles de leurs metiers.
#[derive(Debug, Serialize)]
struct RelectureDite {
    phrase: Phrase,
    reponse: ReponseDesContrats,
    depot: DepotDesContrats,
    contrats: ContratsDits,
    #[serde(skip_serializing_if = "Option::is_none")]
    avance: Option<AvanceDesContrats>,
}

impl Dite for RelectureDite {
    fn phrase(&self) -> &Phrase {
        &self.phrase
    }
}

/// LA REPONSE, en tete : combien de contrats sont sous le minimum, ce qui manque sur chacun, combien attendent.
#[derive(Debug, Serialize)]
struct ReponseDesContrats {
    titre: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    manque: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    attend: Option<String>,
}

/// LE DEPOT DES CONTRATS : le dossier ou ils se posent (`mes-contrats/`), son libelle et ce qu'on y fait.
#[derive(Debug, Serialize)]
struct DepotDesContrats {
    #[serde(serialize_with = "socle::fichiers::ecrire_chemin")]
    dossier: PathBuf,
    libelle: &'static str,
    aide: &'static str,
}

/// LES CONTRATS DEPOSES, une ligne par fichier pose, et le bouton qui en retire un.
#[derive(Debug, Serialize)]
struct ContratsDits {
    titre: &'static str,
    contrats: Vec<ContratRelu>,
    retirer: &'static str,
}

/// CE QUE DIT UN CONTRAT RELU : son fichier, sa marque, ce qui s'en lit, chaque ligne de travail, et ce qu'il demande.
#[derive(Debug, Serialize)]
struct ContratRelu {
    fichier: String,
    marque: MarqueDuContrat,
    #[serde(skip_serializing_if = "String::is_empty")]
    dit: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    lignes: Vec<LigneRelue>,
    #[serde(skip_serializing_if = "Option::is_none")]
    demande: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    cases: Vec<CaseDeLaFiche<&'static str>>,
}

/// Ou en est un contrat.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum MarqueDuContrat {
    /// Une ligne au moins est sous le minimum.
    Sous,
    /// Chaque ligne comparee atteint son minimum.
    AuMinimum,
    /// Une chose ne se lit pas : la personne la dit.
    AFaire,
    /// Rien ne s'y compare : aucune ligne n'a de minimum qui se lise.
    SansMinimum,
    /// Sa convention n'est pas l'une de celles qui se relisent.
    HorsConvention,
    /// Le fichier ne se lit pas.
    NonLu,
}

/// UNE LIGNE DE TRAVAIL D'UN CONTRAT RELU : sa marque, sa phrase, et le lien vers l'article qui fixe son minimum.
#[derive(Debug, Serialize)]
struct LigneRelue {
    marque: MarqueDUneLigne,
    phrase: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    lire: Option<TexteALire>,
}

/// Une ligne sous son minimum, au minimum, ou sans minimum qui se compare.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum MarqueDUneLigne {
    Sous,
    AuMinimum,
    SansMinimum,
}

/// SOUS « AVANCÉ » : chaque metier des contrats relus, et ce que sa convention lui fixe.
#[derive(Debug, Serialize)]
struct AvanceDesContrats {
    libelle: &'static str,
    metiers: Vec<MetierRelu>,
}

/// UN METIER ET SA CONVENTION, et chacune de ses regles, l'argent d'abord.
#[derive(Debug, Serialize)]
struct MetierRelu {
    titre: String,
    regles: Vec<RegleDite>,
}

/// UNE REGLE QU'UNE CONVENTION FIXE A UN METIER : ce qu'elle dit, et son article.
#[derive(Debug, Serialize)]
struct RegleDite {
    dit: String,
    lire: TexteALire,
}

// ------------------------------------------------------------------------------------------------ la relecture

/// Un contrat a relire : ce qui s'en lit, et ce que la personne en dit par-dessus.
struct ContratALire {
    lu: ContratImprime,
    idcc: Option<Idcc>,
    metier: Option<Metier>,
    periode: Option<Periode>,
    /// Le metier dit qui n'est pas parmi les choix.
    metier_hors_choix: bool,
}

/// Un metier relu sous « Avancé » : sa convention, le metier, le jour du contrat, et les representations qu'il compte.
struct MetierARelire {
    idcc: Idcc,
    metier: Metier,
    jour: Jour,
    representations: Cachets,
}

fn relecture(inst: &Path, charge: ChargeRelectureDesContrats) -> R<RelectureDite> {
    let dossier = inst.join(MES_CONTRATS.texte());
    if !dossier.exists() {
        std::fs::create_dir_all(&dossier).map_err(|e| socle::echec::du_disque(&dossier, &e).reclasser(Classe::Disque))?;
    }
    let mut fichiers: Vec<(String, PathBuf)> = Vec::new();
    for e in std::fs::read_dir(&dossier).map_err(|e| socle::echec::du_disque(&dossier, &e).reclasser(Classe::Disque))? {
        let e = e.map_err(|e| socle::echec::du_disque(&dossier, &e).reclasser(Classe::Disque))?;
        let chemin = e.path();
        let nom = e.file_name().to_string_lossy().into_owned();
        if chemin.is_file() && !nom.starts_with('.') {
            fichiers.push((nom, chemin));
        }
    }
    fichiers.sort();
    let lecteur = match fichiers.is_empty() {
        true => None,
        false => Some(LecteurDeContrats::livre()?),
    };
    let noms = droit::emplois::noms_des_conventions()?;
    let mut contrats = Vec::new();
    let mut a_relire: Vec<MetierARelire> = Vec::new();
    let mut manques: Vec<String> = Vec::new();
    for (nom, chemin) in &fichiers {
        let lecteur = lecteur.as_ref().expect("le lecteur se lit des qu'un fichier est pose");
        let (relu, manque) = relire(inst, nom, chemin, lecteur, &charge, &noms, &mut a_relire)?;
        manques.extend(manque);
        contrats.push(relu);
    }
    let sous = contrats.iter().filter(|c| c.marque == MarqueDuContrat::Sous).count();
    let au_minimum = contrats.iter().filter(|c| c.marque == MarqueDuContrat::AuMinimum).count();
    let attendent: Vec<&ContratRelu> = contrats.iter().filter(|c| c.marque == MarqueDuContrat::AFaire).collect();
    let titre = match (contrats.is_empty(), sous, au_minimum) {
        (true, _, _) => "Déposez vos contrats : chacun se compare au minimum de sa convention.".to_string(),
        (false, 0, 0) => "Aucun contrat ne se compare encore au minimum.".to_string(),
        (false, 0, 1) => "Le contrat est au minimum.".to_string(),
        (false, 0, _) => "Les contrats sont au minimum.".to_string(),
        (false, 1, _) => "1 contrat est sous le minimum".to_string(),
        (false, n, _) => format!("{} contrats sont sous le minimum", n),
    };
    let attend = match attendent.len() {
        0 => None,
        1 if attendent[0].demande.as_deref() == Some(DEMANDE_METIER) => Some("1 contrat attend son métier : choisissez-le.".to_string()),
        1 => Some("1 contrat attend une réponse : dites ce qui ne s'y lit pas.".to_string()),
        n => Some(format!("{} contrats attendent une réponse : dites ce qui ne s'y lit pas.", n)),
    };
    let avance = avance(a_relire, &noms)?;
    Ok(RelectureDite {
        phrase: socle::phrase!("{}", titre),
        reponse: ReponseDesContrats { titre, manque: (!manques.is_empty()).then(|| manques.join(" ")), attend },
        depot: DepotDesContrats { dossier, libelle: "Déposer mes contrats", aide: "Glissez-les ici, ou cliquez pour les choisir." },
        contrats: ContratsDits { titre: "Vos contrats", contrats, retirer: "Retirer" },
        avance,
    })
}

/// La valeur d'une case « Ce que dit le contrat » a l'ouverture : son contrat, nomme.
#[derive(Serialize)]
struct ContratNomme<'a> {
    contrat: &'a str,
}

/// La valeur d'une case « Prix d'une unité » a l'ouverture : son contrat et son travail, nommes.
#[derive(Serialize)]
struct PrixNomme<'a> {
    contrat: &'a str,
    travail: &'a CodeDeRubrique,
}

/// Ce qui se demande quand seul le metier manque.
const DEMANDE_METIER: &str = "Le métier ne se lit pas : choisissez-le.";

/// UN CONTRAT RELU, et ce qui manque sur lui quand il est sous le minimum (« Il vous manque 60,00 € sur le contrat du
/// 23 au 25/01/2026. »). Un fichier qui n'est pas un PDF, ou un PDF sans texte ou qui ne s'ouvre pas, ne se lit pas.
fn relire(
    inst: &Path,
    nom: &str,
    chemin: &Path,
    lecteur: &LecteurDeContrats,
    charge: &ChargeRelectureDesContrats,
    noms: &std::collections::BTreeMap<Idcc, String>,
    a_relire: &mut Vec<MetierARelire>,
) -> R<(ContratRelu, Option<String>)> {
    let non_lu = |demande: &str| ContratRelu { fichier: nom.to_string(), marque: MarqueDuContrat::NonLu, dit: String::new(), lignes: Vec::new(), demande: Some(demande.to_string()), cases: Vec::new() };
    let est_un_pdf = chemin.extension().is_some_and(|e| e.eq_ignore_ascii_case("pdf"));
    if !est_un_pdf {
        return Ok((non_lu("Ce fichier ne se lit pas : déposez le contrat en PDF."), None));
    }
    let releve = match import::releve::du_pdf(chemin) {
        Ok(r) => r,
        Err(r) => {
            let e = r.en_echec();
            return match e.classe {
                Some(Classe::Disque | Classe::DefautDuLogiciel) => Err(e),
                _ => Ok((non_lu("Ce PDF ne s'ouvre pas : déposez le contrat tel qu'il a été fait."), None)),
            };
        }
    };
    let Some(lu) = lecteur.lire_le_releve(&releve)? else {
        return Ok((non_lu("Ce PDF n'a pas de texte (un scan, une photo) : déposez le contrat tel qu'il a été fait, en PDF."), None));
    };
    let c = ce_que_dit_la_personne(inst, nom, lu, charge)?;
    let envoyees = droit::texte_de_convention::ENVOYEES;
    let convention_dite = |idcc: &Idcc| match noms.get(idcc) {
        Some(n) => format!("{} (IDCC {})", n, idcc),
        None => format!("IDCC {}", idcc),
    };
    // Ce qui se lit du contrat, en tete de sa ligne.
    let mut dit: Vec<String> = Vec::new();
    if let Some(p) = &c.periode {
        dit.push(periode_dite(p));
    }
    dit.extend(c.lu.employeur.clone());
    match (&c.metier, &c.idcc) {
        (Some(m), Some(i)) => dit.push(format!("{}, {}", minuscule(&m.libelle()), noms.get(i).cloned().unwrap_or_else(|| format!("IDCC {}", i)))),
        (Some(m), None) => dit.push(minuscule(&m.libelle())),
        (None, Some(i)) => dit.extend(noms.get(i).cloned()),
        (None, None) => {}
    }
    let dit = dit.join(" · ");
    // Une convention qui ne se relit pas : rien ne s'y compte.
    if let Some(i) = c.idcc.as_ref().filter(|i| !envoyees.contains(i)) {
        let demande = format!(
            "Ce contrat relève de la convention {} : seules se relisent ici les conventions {}.",
            convention_dite(i),
            envoyees.iter().map(convention_dite).collect::<Vec<_>>().join(" et ")
        );
        return Ok((ContratRelu { fichier: nom.to_string(), marque: MarqueDuContrat::HorsConvention, dit, lignes: Vec::new(), demande: Some(demande), cases: Vec::new() }, None));
    }
    // Le travail : ce qui se declare, chacun a son prix (imprime, dit, ou le brut partage quand il n'y en a qu'une sorte).
    let jour = c.periode.as_ref().map(Periode::fin);
    let mut travail: Vec<TravailImprime> = Vec::new();
    for t in &c.lu.travail {
        let r = droit::catalogue::rubrique(inst, &t.rubrique, &jour.unwrap_or(droit::contexte::aujourdhui()?))?;
        if r.declaree_en().is_some() {
            travail.push(t.clone());
        }
    }
    let partage = match (travail.as_slice(), c.lu.brut) {
        ([t], Some(brut)) if t.prix.is_none() => brut.par_unite(t.nombre.grandeur::<Unites>()).map(|p| (brut, p)),
        _ => None,
    };
    let prix_de = |t: &TravailImprime| -> Option<MontantUnitaire> {
        t.prix.or(partage.map(|(_, p)| p)).or_else(|| {
            charge.prix.iter().flatten().filter(|x| x.contrat == nom && x.travail == t.rubrique).filter_map(|x| x.prix).last()
        })
    };
    // Les questions : ce qui manque pour comparer, sur le contrat lui-meme.
    let mut parties: Vec<PartieDeLaFiche> = vec![PartieDeLaFiche::de(&PARTIES_DU_CONTRAT[0], None)];
    let mut demandes: Vec<&str> = Vec::new();
    if c.idcc.is_none() {
        let choix = envoyees.iter().map(|i| Choix::de(i, convention_dite(i))).collect();
        parties.push(PartieDeLaFiche::de(&PARTIES_DU_CONTRAT[1], Some(choix)));
        demandes.push("la convention");
    }
    if c.metier.is_none() {
        let conventions: Vec<&Idcc> = match &c.idcc {
            Some(i) => vec![i],
            None => envoyees.iter().collect(),
        };
        let mut choix = Vec::new();
        for i in conventions {
            for code in metiers_de_la_convention(i)? {
                let groupe = (c.idcc.is_none()).then(|| convention_dite(i));
                choix.push(Choix::de(&code, code.metier(inst)?.libelle()).sous(groupe));
            }
        }
        parties.push(PartieDeLaFiche::de(&PARTIES_DU_CONTRAT[2], Some(choix)));
        demandes.push("le métier");
    }
    if c.periode.is_none() {
        parties.push(PartieDeLaFiche::de(&PARTIES_DU_CONTRAT[3], None));
        parties.push(PartieDeLaFiche::de(&PARTIES_DU_CONTRAT[4], None));
        demandes.push("le début et la fin");
    }
    let mut cases: Vec<CaseDeLaFiche<&'static str>> = Vec::new();
    let mut demande: Option<String> = match demandes.as_slice() {
        [] => None,
        ["le métier"] if !c.metier_hors_choix => Some(DEMANDE_METIER.to_string()),
        ["le métier"] => Some("Ce métier n'est pas dans la liste : choisissez-le.".to_string()),
        d => Some(format!("{} ne se lisent pas : dites-les.", majuscule(&et(d)))),
    };
    if !demandes.is_empty() {
        let valeur = socle::ecriture::ValeurDeCase::de(&ContratNomme { contrat: nom });
        cases.push(CaseDeLaFiche::de_parties("dits", "Ce que dit le contrat".to_string(), valeur, parties, Vec::new(), None));
    }
    if travail.is_empty() {
        demande.get_or_insert_with(|| "Aucun travail ne s'y lit (des cachets, des heures, des services…) : rien ne se compare.".to_string());
    }
    let sans_prix: Vec<&TravailImprime> = travail.iter().filter(|t| prix_de(t).is_none()).collect();
    for t in &sans_prix {
        let valeur = socle::ecriture::ValeurDeCase::de(&PrixNomme { contrat: nom, travail: &t.rubrique });
        let choix = vec![Choix::de(&t.rubrique, &t.libelle)];
        let parties = vec![PartieDeLaFiche::de(&PARTIES_DU_PRIX[0], None), PartieDeLaFiche::de(&PARTIES_DU_PRIX[1], Some(choix)), PartieDeLaFiche::de(&PARTIES_DU_PRIX[2], None)];
        cases.push(CaseDeLaFiche::de_parties("prix", format!("Prix d'une unité : {}", quantite_dite(t)), valeur, parties, Vec::new(), None));
    }
    if !sans_prix.is_empty() && demande.is_none() {
        demande = Some("Le contrat n'imprime pas le prix de chaque sorte de travail : dites-le.".to_string());
    }
    // Chaque ligne, telle qu'elle se lit.
    let ligne_lue = |t: &TravailImprime| match (t.prix, partage) {
        (Some(p), _) => format!("{} à {}", quantite_dite(t), euros_du_taux(p)),
        (None, Some((brut, p))) => format!("{} pour {}, soit {} {}", euros(brut), quantite_dite(t), euros_du_taux(p), l_unite(t.unite)),
        (None, None) => match prix_de(t) {
            Some(p) => format!("{} à {}", quantite_dite(t), euros_du_taux(p)),
            None => quantite_dite(t),
        },
    };
    let (Some(idcc), Some(metier), Some(periode), None) = (c.idcc.clone(), c.metier.clone(), c.periode.clone(), demande.as_ref()) else {
        let lignes = travail.iter().map(|t| LigneRelue { marque: MarqueDUneLigne::SansMinimum, phrase: ligne_lue(t), lire: None }).collect();
        let marque = if cases.is_empty() { MarqueDuContrat::SansMinimum } else { MarqueDuContrat::AFaire };
        return Ok((ContratRelu { fichier: nom.to_string(), marque, dit, lignes, demande, cases }, None));
    };
    // La comparaison : chaque ligne a son prix, au jour de la fin du contrat.
    let jour = periode.fin();
    let mut representations = Cachets::ZERO;
    for t in &travail {
        if let engagement::ligne::QuantiteDeLigne::Cachets(q) = t.quantite {
            if engagement::minima::est_une_representation(&t.regle)? {
                representations = representations + q;
            }
        }
    }
    let lues: Vec<engagement::minima::LigneImprimee> = travail.iter().filter_map(|t| prix_de(t).map(|paye| engagement::minima::LigneImprimee { regle: t.regle.clone(), paye })).collect();
    let compare = engagement::minima::minimum_d_une_piece(&idcc, &metier, jour, Some(representations), &lues)?;
    let mut lignes = Vec::new();
    let mut manque_total = Montant::ZERO;
    for t in &travail {
        let Some(m) = compare.comparees.iter().find(|m| m.regle == t.regle) else {
            lignes.push(LigneRelue { marque: MarqueDUneLigne::SansMinimum, phrase: ligne_lue(t), lire: None });
            continue;
        };
        let lire = Some(TexteALire::l_article(&idcc, &m.sources));
        if m.sous() {
            let manque = PaiementDeLigne::de(t.quantite, m.minimum - m.paye).montant();
            manque_total = manque_total + manque;
            let phrase = format!("{} : le minimum est de {} {}. Il vous manque {}.", ligne_lue(t), euros_du_taux(m.minimum), par_unite(t.unite), euros(manque));
            lignes.push(LigneRelue { marque: MarqueDUneLigne::Sous, phrase, lire });
        } else {
            lignes.push(LigneRelue { marque: MarqueDUneLigne::AuMinimum, phrase: format!("{} : au minimum.", ligne_lue(t)), lire });
        }
    }
    a_relire.push(MetierARelire { idcc, metier, jour, representations });
    let marque = match (lignes.iter().any(|l| l.marque == MarqueDUneLigne::Sous), lignes.iter().any(|l| l.marque == MarqueDUneLigne::AuMinimum)) {
        (true, _) => MarqueDuContrat::Sous,
        (false, true) => MarqueDuContrat::AuMinimum,
        (false, false) => MarqueDuContrat::SansMinimum,
    };
    let manque = (marque == MarqueDuContrat::Sous).then(|| format!("Il vous manque {} sur le contrat {}.", euros(manque_total), minuscule(&periode_dite(&periode))));
    Ok((ContratRelu { fichier: nom.to_string(), marque, dit, lignes, demande: None, cases }, manque))
}

/// CE QUE LA PERSONNE DIT DU CONTRAT `nom` par-dessus ce qui s'en lit : la convention, le metier (parmi ceux des
/// conventions qui se relisent), le debut et la fin (les deux, dans l'ordre).
fn ce_que_dit_la_personne(inst: &Path, nom: &str, lu: ContratImprime, charge: &ChargeRelectureDesContrats) -> R<ContratALire> {
    let dit = charge.dits.iter().flatten().filter(|d| d.contrat == nom).last();
    let idcc = dit.and_then(|d| d.convention.clone()).or_else(|| lu.idcc.clone());
    let mut metier = lu.metier.clone();
    let mut metier_hors_choix = false;
    if let Some(code) = dit.and_then(|d| d.metier.as_ref()) {
        let mut offerts = Vec::new();
        for i in droit::texte_de_convention::ENVOYEES.iter() {
            offerts.extend(metiers_de_la_convention(i)?);
        }
        match offerts.contains(code) {
            true => metier = Some(code.metier(inst)?),
            false => {
                metier = None;
                metier_hors_choix = true;
            }
        }
    }
    let periode = match dit.map(|d| (d.du, d.au)) {
        Some((Some(du), Some(au))) => Periode::du_au(du, au).ok().or(lu.periode.clone()),
        _ => lu.periode.clone(),
    };
    Ok(ContratALire { lu, idcc, metier, periode, metier_hors_choix })
}

/// Les metiers que la convention `idcc` releve (`droit::minima::Convention::metiers`), dans l'ordre de la table.
fn metiers_de_la_convention(idcc: &Idcc) -> R<Vec<CodeEmploi>> {
    let t = droit::minima::table()?;
    let mut codes: Vec<CodeEmploi> = Vec::new();
    for m in t.convention(idcc).and_then(|c| c.metiers.as_ref()).into_iter().flatten() {
        for code in &m.metiers {
            if !codes.contains(code) {
                codes.push(code.clone());
            }
        }
    }
    Ok(codes)
}

/// SOUS « AVANCÉ » : chaque metier relu, une fois, et ce que sa convention lui fixe, l'argent d'abord.
fn avance(a_relire: Vec<MetierARelire>, noms: &std::collections::BTreeMap<Idcc, String>) -> R<Option<AvanceDesContrats>> {
    let t = droit::minima::table()?;
    let mut metiers: Vec<MetierRelu> = Vec::new();
    let mut vus: Vec<(Idcc, CodeEmploi)> = Vec::new();
    for x in a_relire {
        if vus.contains(&(x.idcc.clone(), x.metier.code.clone())) {
            continue;
        }
        vus.push((x.idcc.clone(), x.metier.code.clone()));
        let Some(convention) = t.convention(&x.idcc) else { continue };
        let classement = x.metier.cle_par_classement(&x.idcc)?;
        let Some(releve) = convention.releve_du_metier(&x.metier.code, x.metier.niveau_de_l_aide(None), classement.as_ref(), x.metier.personnel()) else { continue };
        let mut regles: Vec<RegleDite> = Vec::new();
        // L'argent : le minimum de chaque rubrique que la convention fixe au metier, au jour du contrat.
        let rubriques: Vec<engagement::minima::LigneImprimee> = releve
            .annexes
            .iter()
            .flat_map(|a| a.rubriques.iter())
            .map(|r| engagement::minima::LigneImprimee { regle: r.rubrique.clone(), paye: MontantUnitaire::ZERO })
            .fold(Vec::new(), |mut v, l| {
                if !v.iter().any(|x: &engagement::minima::LigneImprimee| x.regle == l.regle) {
                    v.push(l);
                }
                v
            });
        let minima = engagement::minima::minimum_d_une_piece(&x.idcc, &x.metier, x.jour, Some(x.representations), &rubriques)?;
        for m in &minima.comparees {
            let nom = releve.annexes.iter().flat_map(|a| a.rubriques.iter()).find(|r| r.rubrique == m.regle).map(|r| r.nom.clone()).unwrap_or_else(|| m.metier.clone());
            regles.push(RegleDite { dit: format!("{} : {} au minimum.", nom, euros_du_taux(m.minimum)), lire: TexteALire::l_article(&x.idcc, &m.sources) });
        }
        // Puis chaque autre regle : celles de la convention a tout le personnel du metier, puis celles de ses annexes.
        let mut autres: Vec<&droit::minima::RegleDeLAnnexe> = releve.generales.iter().flat_map(|g| g.regles.iter()).collect();
        for a in &releve.annexes {
            for r in &a.rubriques {
                autres.extend(r.regles.iter());
                autres.extend(r.du_personnel.iter().flat_map(|p| p.regles.iter()));
            }
        }
        for r in autres {
            if regles.iter().any(|x| x.dit == r.dit) {
                continue;
            }
            let sources: Vec<droit::source::Source> = r.source.sources().into_iter().cloned().collect();
            regles.push(RegleDite { dit: r.dit.clone(), lire: TexteALire::l_article(&x.idcc, &sources) });
        }
        let convention = match noms.get(&x.idcc) {
            Some(n) => format!("{} (IDCC {})", n, x.idcc),
            None => format!("IDCC {}", x.idcc),
        };
        metiers.push(MetierRelu { titre: format!("{}, {}", x.metier.libelle(), convention), regles });
    }
    Ok((!metiers.is_empty()).then_some(AvanceDesContrats { libelle: "Avancé", metiers }))
}

// ------------------------------------------------------------------------------------------------ les mots

/// « 3 cachets de représentation » : la quantite et le mot qui la suit (`engagement::calcul::mot_de_la_quantite`).
fn quantite_dite(t: &TravailImprime) -> String {
    format!("{} {}", t.quantite.dit(), engagement::calcul::mot_de_la_quantite(&t.libelle, t.unite, t.quantite))
}

/// « le cachet », « l'heure » : l'unite d'un prix partage.
fn l_unite(u: Unite) -> &'static str {
    match u {
        Unite::Cachet => "le cachet",
        Unite::Heure => "l'heure",
        Unite::Jour => "la journée",
        Unite::Service => "le service",
        Unite::Semaine => "la semaine",
        Unite::Mois => "le mois",
        Unite::Forfait | Unite::Pourcentage => "l'unité",
    }
}

/// « par cachet », « par heure » : l'unite d'un minimum.
fn par_unite(u: Unite) -> &'static str {
    match u {
        Unite::Cachet => "par cachet",
        Unite::Heure => "par heure",
        Unite::Jour => "par journée",
        Unite::Service => "par service",
        Unite::Semaine => "par semaine",
        Unite::Mois => "par mois",
        Unite::Forfait | Unite::Pourcentage => "par unité",
    }
}

/// « Du 23 au 25/01/2026 », « Du 30/01 au 02/02/2026 », « Le 23/01/2026 ».
fn periode_dite(p: &Periode) -> String {
    let (d, f) = (p.debut().jj_mm_aaaa(), p.fin().jj_mm_aaaa());
    if d == f {
        format!("Le {}", d)
    } else if d[3..] == f[3..] {
        format!("Du {} au {}", &d[..2], f)
    } else if d[6..] == f[6..] {
        format!("Du {} au {}", &d[..5], f)
    } else {
        format!("Du {} au {}", d, f)
    }
}

/// « a, b et c ».
fn et(mots: &[&str]) -> String {
    match mots {
        [] => String::new(),
        [un] => un.to_string(),
        [debut @ .., dernier] => format!("{} et {}", debut.join(", "), dernier),
    }
}

fn minuscule(t: &str) -> String {
    let mut c = t.chars();
    c.next().into_iter().flat_map(char::to_lowercase).chain(c).collect()
}

fn majuscule(t: &str) -> String {
    let mut c = t.chars();
    c.next().into_iter().flat_map(char::to_uppercase).chain(c).collect()
}
