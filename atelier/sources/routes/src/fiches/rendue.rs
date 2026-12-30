//! LA FICHE RENDUE (`fiche`) : une fiche telle qu'on la saisit, rendue comme la route d'une carte rend la sienne
//! (`routes::mois::CarteRendue`). Ses cases ouvertes, dans l'ordre de `champs-base.json` (bloc par bloc), chacune son bloc,
//! sa largeur, son libelle, sa forme (`catalogue::Forme`), sa place (de base ou sous « Avancé »,
//! `engagement::carte::PlaceDeLaCase`), son aide, son exemple, sa valeur, ses choix, ses parties (une case faite de cases,
//! des rangees), ce que le moteur dit sous elle, ses temps et sa faute ; l'en-tete de la fiche, l'encart de ses erreurs et
//! son historique, en mots. La page les dessine par le dessinateur commun (`js/avance.js`) et ne decide rien. L'ecriture
//! reste `enregistrer-fiche`.

use droit::cases_des_fiches;
use serde::{Deserialize, Serialize};

use crate::catalogue::Forme;
use crate::enveloppe::Dite;
use crate::ouverture::{Choix, DocumentMontre, SousUnRepli};
use crate::temps::{CaseDatee, TempsDeLaCase};
use declarations::champs::{self, Anomalie, Gravite};
use droit::cases_des_fiches::{Case, CategorieDeLEmployeur, Champ, CheminDeFiche, Condition, FicheAJuger, Largeur, Libelles};
use droit::contexte::{Contexte, IdSalarie, IdSpectacle};
use droit::fiche::{CaseDeFiche, CaseEntreprise, Changements, ChampsEntreprise, FauteDeCase, FicheEntrepriseDatee, FicheSaisie, FicheSalarieDatee, FicheSpectacleDatee, Lue as _, MotEcrit, NomDeFiche, SorteDeCase, ValeurDeCase};
use crate::ecran::{EcranRendu, LectureDessous};
use crate::explication::LeI;
use crate::imprevus::GesteDeRoute;
use crate::liste::{CaseALaListe, ListeLongue};
use crate::mois::ChoixDeLaCase;
use engagement::carte::PlaceDeLaCase;
use socle::echec::{Classe, R};

use super::ecriture::{anomalies_enregistrees, anomalies_saisies, comblee, SorteDeFiche, Tapee};

/// LA FICHE A RENDRE (`fiche`) : `{"nom": …}`, sa cle pour une fiche enregistree (aucune : une fiche neuve, ou
/// l'entreprise), et ce qui est saisi (`changements`, comme a l'ecriture `enregistrer-fiche` et comme la carte : chacun
/// lu seul dans le type de sa case, pose sur la fiche enregistree ; absents : la fiche telle qu'elle est enregistree), et
/// les cases que la saisie vient de changer (`changees`, de la plus ancienne a la plus recente : ce qu'une case decide
/// d'autres cases ne se fait que quand c'est elle qu'on vient de changer ; absentes : aucune). Elle s'ecrit aussi, sans
/// ses cases vides : la charge d'un geste qui ouvre une fiche (« Compléter la fiche » de l'import, `de_la_fiche`).
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(tag = "nom", deny_unknown_fields)]
pub(crate) enum FicheARendre {
    #[serde(rename = "entreprise")]
    Entreprise {
        #[serde(skip_serializing_if = "Option::is_none")]
        changements: Option<socle::forme::Liste>,
        #[serde(skip_serializing_if = "Option::is_none")]
        changees: Option<Vec<CaseDeFiche>>,
    },
    #[serde(rename = "salarie")]
    Salarie {
        #[serde(skip_serializing_if = "Option::is_none")]
        cle: Option<IdSalarie>,
        #[serde(skip_serializing_if = "Option::is_none")]
        changements: Option<socle::forme::Liste>,
        #[serde(skip_serializing_if = "Option::is_none")]
        changees: Option<Vec<CaseDeFiche>>,
    },
    #[serde(rename = "spectacle")]
    Spectacle {
        #[serde(skip_serializing_if = "Option::is_none")]
        cle: Option<IdSpectacle>,
        #[serde(skip_serializing_if = "Option::is_none")]
        changements: Option<socle::forme::Liste>,
        #[serde(skip_serializing_if = "Option::is_none")]
        changees: Option<Vec<CaseDeFiche>>,
    },
}

/// CE QU'UNE FICHE DIT D'ELLE, AU-DESSUS DE SES CASES (`SorteDeFiche::entete`) : son titre, ce qui suit le
/// titre, son ecran (`ecran`, sans ses cases encore) :
/// ce qu'il dit (une note ; la demande qui fait remplir la fiche d'un salarie neuf), ses gestes (supprimer un salarie que
/// rien ne lie, envoyer la demande), ce qu'il ouvre a cote (« Exporter ses documents » d'un salarie enregistre), et ce qui
/// se lit d'emblee (le cout de l'annee et de la precedente, les droits d'un salarie) ; et les gestes de son « Avancé »
/// (`avance` : demander le taux, l'effectif d'une annee, supprimer la compagnie), chacun dans la categorie ou il se range
/// (`CategorieDeLaFiche`). Une fiche peut n'en rien dire.
#[derive(Debug)]
pub(crate) struct EnteteDeLaFiche {
    titre: Option<String>,
    sous_titre: Option<String>,
    imprevus: Option<crate::ecran::LectureDUnePiece<crate::imprevus::ImprevusDUnSalarie>>,
    ecran: EcranDeLEntete,
    avance: Vec<(Option<CategorieDeLEmployeur>, GesteDeLEntete)>,
}

/// L'« Avancé » d'une fiche qui n'a aucun geste ne se rend pas.
fn sans_geste(e: &EcranDeLEntete) -> bool {
    e.gestes.is_empty()
}

/// L'ecran d'une fiche, ou celui de son « Avancé » ; les cases d'un geste montrent d'abord ce que la fiche dit deja.
pub(crate) type EcranDeLEntete = EcranRendu<ChargeDeLEntete, CaseDeFiche>;

/// Un geste de l'en-tete d'une fiche, ou de son « Avancé ».
type GesteDeLEntete = GesteDeRoute<ChargeDeLEntete>;

/// UNE CATEGORIE D'UNE FICHE RENDUE : son nom (aucun : la fiche est d'une seule piece), ses cases (leur cle, dans l'ordre ;
/// celle d'une valeur datee qui ne se montre plus y est aussi, pour son historique), et son « Avancé », un seul par
/// categorie (#986) : s'il s'ouvre de lui-meme (une de ses cases s'ecarte du cas ordinaire : `cases_des_fiches::Champ::ecart`), et
/// ses gestes, ranges avec ses cases avancees dans le meme tiroir. La fiche reste une : elle se saisit et s'enregistre
/// entiere, quelle que soit la categorie montree.
#[derive(Serialize)]
pub(crate) struct CategorieDeLaFiche {
    nom: Option<CategorieDeLEmployeur>,
    cases: Vec<CaseDeFiche>,
    avance_ouvert: bool,
    #[serde(skip_serializing_if = "sans_geste")]
    avance: EcranDeLEntete,
}

/// CE QUE DESIGNE UN GESTE OU UNE LECTURE DE L'EN-TETE D'UNE FICHE : le salarie a supprimer ou dont on demande le taux,
/// l'annee et la fiche d'un cout, le salarie dont on exporte le dossier, l'effectif d'une annee,
/// la compagnie a supprimer, ou rien.
#[derive(Debug, Clone, Serialize)]
#[serde(untagged)]
pub(crate) enum ChargeDeLEntete {
    Supprimer(super::ChargeSupprimerSalarie),
    Taux(super::ChargeDemanderTaux),
    Effectif(super::ChargeEffectif),
    Couts(super::ChargeCouts),
    SupprimerLaCompagnie(crate::accueil::suppression::ChargeSupprimer),
    Dossier(crate::archives::ChargeDossierFormes),
    Rien(crate::SansCharge),
}

/// Ce que la demande de fiche dit d'elle, en tete de l'en-tete d'un salarie neuf.
const A_FAIRE_REMPLIR: &str = "À faire remplir";
const A_FAIRE_REMPLIR_DIT: &str = "La personne répond par courriel, et sa fiche se crée à sa réponse. Ou remplissez-la vous-même ci-dessous : le matricule se donne à l'enregistrement.";
/// Ce que la boite de la demande en dit de plus.
const CE_QU_ELLE_RECOIT: &str = "Elle reçoit un courriel avec un bouton : une réponse s'ouvre avec les questions (identité, naissance, numéro de sécurité sociale, adresse, compte bancaire), elle y répond et l'envoie. Sa fiche se crée seule à l'arrivée de la réponse ; le métier se choisit ensuite à chaque engagement.";

/// Le libelle du geste qui supprime un salarie que rien ne lie.
const SUPPRIMER_LE_SALARIE: crate::catalogue::Affiche = crate::catalogue::Affiche::new("Supprimer ce salarié");

/// Le libelle du geste qui demande le taux de PAS d'un salarie, et ce que sa boite dit.
const DEMANDER_LE_TAUX: crate::catalogue::Affiche = crate::catalogue::Affiche::new("Demander son taux d'impôt à la source");
const DEMANDER_LE_TAUX_DIT: &str = "Normalement, la demande de taux part toute seule avec la DPAE : ce bouton ne sert que si elle n'est pas partie.";

/// Les gestes de l'« Avancé » de la fiche de l'employeur.
const SUPPRIMER_LA_COMPAGNIE: crate::catalogue::Affiche = crate::catalogue::Affiche::new("Supprimer la compagnie");
const SUPPRIMER_DEFINITIVEMENT: crate::catalogue::Affiche = crate::catalogue::Affiche::new("Supprimer définitivement");
const EFFECTIF_DE_L_ANNEE: crate::catalogue::Affiche = crate::catalogue::Affiche::new("Effectif moyen de l'année (Urssaf)");

/// OU UNE CASE RENVOIE, que la route rend sous elle (`renvoi`) : la page des metiers, ou la case d'une autre fiche
/// (l'option de la deduction forfaitaire, dans la fiche de l'employeur), chacun son libelle.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "vers", rename_all = "snake_case")]
pub(crate) enum RenvoiDeLaFiche {
    Metiers { libelle: &'static str },
    Case { libelle: &'static str, fiche: NomDeFiche, case: CaseDeFiche },
}

impl EnteteDeLaFiche {
    /// Un en-tete qui ne dit rien.
    pub(crate) fn aucun() -> EnteteDeLaFiche {
        EnteteDeLaFiche { titre: None, sous_titre: None, imprevus: None, ecran: EcranRendu::vide(), avance: Vec::new() }
    }

    /// Un titre, ce qui le suit, et sa note.
    pub(crate) fn de(titre: String, sous_titre: Option<String>, note: Option<&'static str>) -> EnteteDeLaFiche {
        let mut e = EnteteDeLaFiche { titre: Some(titre), sous_titre, ..EnteteDeLaFiche::aucun() };
        e.ecran.encarts.extend(note.map(|n| crate::Encart::de(socle::ecran::EtatDEcran::Information, "", n)));
        e
    }

    /// Le cout de l'annee du contexte et de la precedente, lu dessous (`couts`, la seule ligne de la fiche : son
    /// spectacle, par son titre, ou son salarie) ; ni l'un ni l'autre (un spectacle sans titre) : aucun.
    pub(crate) fn coutant(mut self, ctx: &Contexte, spectacle: Option<String>, salarie: Option<IdSalarie>) -> EnteteDeLaFiche {
        if spectacle.is_none() && salarie.is_none() {
            return self;
        }
        let an = ctx.aujourdhui.annee();
        for annee in [Some(an), an.precedente().ok()].into_iter().flatten() {
            let charge = super::ChargeCouts { annee, spectacle: spectacle.clone(), salarie: salarie.clone() };
            self.ecran.dessous.push(LectureDessous { route: crate::catalogue::Route::Couts, charge: ChargeDeLEntete::Couts(charge), a_faire: false });
        }
        self
    }
}

/// L'EN-TETE DE L'EMPLOYEUR : aucun titre ; dans l'« Avancé » de la fiche,
/// l'effectif moyen d'une annee (sous lui, l'effectif que la paie de l'annee lit et d'ou il vient ; sans valeur, il dit l'effectif de l'annee ; avec,
/// il le pose quand l'Urssaf ne l'a pas renvoye), l'annee finie la plus recente montree d'abord ; puis supprimer la
/// compagnie quand elle se supprime (une fictive livree se remet a zero, a l'accueil), sa boite disant ce qui s'efface et
/// demandant le mot de passe du logiciel d'une compagnie reelle.
pub(super) fn entete_de_l_employeur(ctx: &Contexte) -> R<EnteteDeLaFiche> {
    let mut e = EnteteDeLaFiche::aucun();
    let finie = ctx.aujourdhui.annee().precedente()?;
    // L'effectif que la paie de l'annee lit, et d'ou il vient, dit sous le geste. REGARDER N'EST JAMAIS REFUSE : un fichier
    // des effectifs qui ne se lit pas se dit a sa place, et la fiche s'ouvre.
    let (dit, avis) = match super::effectif(ctx, super::ChargeEffectif { annee: None, valeur: None }) {
        Ok(d) => (vec![d.phrase.to_string()], d.avis.into_iter().collect()),
        Err(m) => (vec![m.phrase], Vec::new()),
    };
    e.avance.push((
        Some(CategorieDeLEmployeur::ConventionEtSalaries),
        GesteDeRoute::de(crate::catalogue::Route::Effectif, ChargeDeLEntete::Effectif(super::ChargeEffectif { annee: None, valeur: None }), EFFECTIF_DE_L_ANNEE).parti_par(crate::ENREGISTRER).saisissant(vec![crate::declaration::case!(super::ChargeEffectif, annee).valant(&finie), crate::declaration::case!(super::ChargeEffectif, valeur)])
        .disant(dit)
        .avisant(avis),
    ));
    // REGARDER N'EST JAMAIS REFUSE : une question qui ne se lit pas ne ferme pas la fiche ; le geste n'est pas offert.
    if let Ok(Some(q)) = crate::accueil::suppression::ce_qu_on_supprime(&ctx.racine) {
        let charge = ChargeDeLEntete::SupprimerLaCompagnie(crate::accueil::suppression::ChargeSupprimer { confirme: Some(true) });
        let geste = GesteDeRoute::de(crate::catalogue::Route::CompagnieSupprimer, charge, SUPPRIMER_LA_COMPAGNIE)
            .disant(q.dit)
            .avisant(q.avis)
            .exigeant(q.demande)
            .parti_par(SUPPRIMER_DEFINITIVEMENT)
            ;
        e.avance.push((Some(CategorieDeLEmployeur::LaCompagnie), geste));
    }
    Ok(e)
}

/// L'EN-TETE DE LA FICHE D'UN SALARIE `p` (`cle` : enregistree ; aucune, neuve). Enregistree : son nom (le prenom puis le
/// nom tels qu'on les lit, sinon sa cle), son matricule, ses documents, ses gestes, et dessous le cout de son annee et
/// ses droits. Neuve : « Nouveau salarié », et la demande qui la fait remplir par la personne, par courriel
/// (`fiche-demander` : sa boite liee, sinon ce qui manque), sous le mot de passe du logiciel ; tant qu'une demande partie
/// de cette fiche est en cours d'envoi, elle prend la place du geste, chacune nommant sa personne.
pub(super) fn entete_du_salarie(ctx: &Contexte, cle: Option<&IdSalarie>, p: &droit::fiche::ChampsSalarie) -> R<EnteteDeLaFiche> {
    let Some(cle) = cle else {
        let mut e = EnteteDeLaFiche::de("Nouveau salarié".to_string(), None, None);
        e.ecran.encarts.push(crate::Encart::de(socle::ecran::EtatDEcran::Information, A_FAIRE_REMPLIR, A_FAIRE_REMPLIR_DIT));
        // UNE DEMANDE EN COURS PARTIE DE LA FICHE D'UN SALARIE NEUF prend la place de son geste, quelle que soit l'adresse
        // tapee dans ses cases : un second clic ne la refait pas partir.
        let en_cours = crate::envois_en_fond::fiches_en_cours(&ctx.racine, None);
        let lie = crate::ouverture::boite_liee(ctx)?;
        if !en_cours.is_empty() {
            e.ecran.encarts.extend(en_cours.into_iter().map(|p| crate::Encart::de(socle::ecran::EtatDEcran::EnAttente, "", p)));
        } else if lie {
            // La case adresse du geste montre d'abord le courriel que la fiche dit deja.
            let geste = GesteDeRoute::de(crate::catalogue::Route::FicheDemander, ChargeDeLEntete::Rien(crate::SansCharge {}), crate::catalogue::Affiche::new("Envoyer la demande"))
            .saisissant(vec![crate::declaration::case!(super::ChargeFicheDemander, adresse).valant(&p.email.dite()), crate::declaration::case!(super::ChargeFicheDemander, prenom)])
            .disant(vec![CE_QU_ELLE_RECOIT.to_string()])
            .principal()
            .exigeant(crate::coffre::demande_d_un_acte(&ctx.racine, super::GESTE_DEMANDER_FICHE)?)
            .montrant_les_courriels(crate::imprevus::CircuitDesCourriels::Fiche);
            e.ecran.gestes.push(geste);
        } else {
            e.ecran.encarts.push(crate::Encart::de(socle::ecran::EtatDEcran::AFaire, "", concat!("Il faut d'abord lier la boîte courriel de la compagnie (", droit::page!(MotsDePasse), ").")));
        }
        return Ok(e);
    };
    let titre = crate::nom_a_l_ecran(p, cle);
    let matricule = p.code_salarie.portee().map(str::trim).filter(|m| !m.is_empty()).map(|m| format!("matricule {}", m));
    let mut e = EnteteDeLaFiche::de(titre.clone(), matricule, None).coutant(ctx, None, Some(cle.clone()));
    let dossier = ChargeDeLEntete::Dossier(crate::archives::ChargeDossierFormes::du_salarie(cle.clone()));
    e.ecran.ouvrir.push(crate::ecran::Bouton::de("Exporter ses documents", crate::catalogue::Route::DossierFormes, dossier).au_rang(crate::ecran::RangDuGeste::Secondaire));
    e.imprevus = Some(crate::ecran::LectureDUnePiece { route: crate::catalogue::Route::Imprevus, charge: crate::imprevus::ImprevusDUnSalarie { salarie: cle.clone() } });
    // REGARDER N'EST JAMAIS REFUSE : un fichier que la recherche des liens ne lit pas (le stock, les imprevus, le journal)
    // ne ferme pas la fiche ; le geste n'est alors pas offert, et seule la route `supprimer-salarie`, appelee, le refuse
    // en le disant.
    let offerte = ctx.fiche_de(cle).and_then(|f| super::suppression_offerte(ctx, cle, &titre, &f.champs));
    if let Ok(Some(disparait)) = offerte {
        let charge = ChargeDeLEntete::Supprimer(super::ChargeSupprimerSalarie { cle: cle.clone() });
        e.ecran.gestes.push(GesteDeRoute::de(crate::catalogue::Route::SupprimerSalarie, charge, SUPPRIMER_LE_SALARIE).disant(disparait).secondaire());
    }
    // De meme, une demande du mot de passe qui ne se lit pas ne ferme pas la fiche : le geste n'est pas offert.
    if let Ok(demande) = crate::coffre::demande_d_un_acte(&ctx.racine, super::GESTE_DEMANDER_TAUX) {
        let charge = ChargeDeLEntete::Taux(super::ChargeDemanderTaux { salarie: cle.clone(), mode: socle::mode::Mode::Reel, forcer: None });
        e.avance.push((
            None,
            GesteDeRoute::de(crate::catalogue::Route::DemanderTaux, charge, DEMANDER_LE_TAUX)
                .disant(vec![DEMANDER_LE_TAUX_DIT.to_string()])
                .exigeant(demande)
                ,
        ));
    }
    Ok(e)
}

/// UNE CASE OUVERTE D'UNE FICHE, telle que la page la dessine : sa cle, son bloc (le titre sous lequel elle se range,
/// `""` : aucun) et sa largeur, son libelle, sa forme, sa place, son aide (la bulle au survol), l'exemple d'une case vide,
/// sa valeur (celle de la fiche, ou ce que le moteur propose d'y ecrire : « Pour démarrer »), ce que le moteur prend pour
/// elle vide (`prerempli`), les choix d'une case qui se choisit (code et libelle, et le
/// document qui le montre quand il en a un : le modele du bulletin), ses parties (une case faite de cases,
/// ou chaque rangee d'une liste), le bouton qui ajoute une rangee et celui qui en retire une (`retirer`, quand la route
/// le nomme), ce que le moteur dit sous elle (`dit`) et ou elle renvoie (`renvoi`), ses temps (la valeur d'avant et
/// celle a venir, en mots), sa faute. Sa cle est celle d'une case
/// de fiche, ou d'une case d'un ecran qu'une route rend (`EcranRendu` : un contrat de la DSN, par sa cle).
#[derive(Debug, Clone, Serialize)]
pub(crate) struct CaseDeLaFiche<K = CaseDeFiche> {
    cle: K,
    bloc: String,
    largeur: Largeur,
    libelle: String,
    forme: Forme,
    place: PlaceDeLaCase,
    /// Vide : aucune, elle ne se rend pas.
    #[serde(skip_serializing_if = "String::is_empty")]
    aide: String,
    valeur: Option<ValeurDeCase>,
    #[serde(skip_serializing_if = "Option::is_none")]
    exemple: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    prerempli: Option<ValeurDeCase>,
    #[serde(skip_serializing_if = "Option::is_none")]
    choix: Option<ChoixDeLaCase>,
    #[serde(skip_serializing_if = "Option::is_none")]
    parties: Option<Vec<PartieDeLaFiche>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    ajouter: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    retirer: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    dit: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    renvoi: Option<RenvoiDeLaFiche>,
    #[serde(skip_serializing_if = "Option::is_none")]
    temps: Option<TempsDeLaCase<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    anomalie: Option<Anomalie>,
    /// LE « i » DE LA CASE (`explication::LeI`) : ou lire tout ce qu'il y a a savoir pour la remplir ; son texte ne vient
    /// que demande. Aucun : son aide dit tout.
    #[serde(skip_serializing_if = "Option::is_none")]
    i: Option<LeI>,
    /// CE QUE DIT UNE CASE DE CAPTURES (`catalogue::Forme::Captures`) : ses limites et les mots de ses gestes.
    #[serde(skip_serializing_if = "Option::is_none")]
    captures: Option<crate::filet::CaseDesCaptures>,
    /// CE QUE LA CASE FAIT LIRE AVEC LES CASES DE SON ECRAN (ce qui part avec un message) : un lien sous elle, qui appelle
    /// la route avec sa charge et ce que les cases de l'ecran disent, et pose dessous l'ecran qu'elle rend.
    #[serde(skip_serializing_if = "Option::is_none")]
    voir: Option<LectureDeLaCase>,
    /// LES PAGES QUE CE QUE LA CASE DIT OU SON AIDE FAIT LIRE (`dit`, `aide`), en liens sous elle : la page de l'INSEE ou lire le code APE
    /// en NAF 2025 (`droit::naf::SIRENE`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    lire: Vec<droit::source::TexteALire>,
    /// LA ROUTE EXIGE LA CASE (son type n'est pas `Option`) : vide, elle retient le geste, et le dit sur elle.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    obligatoire: bool,
    /// VIDEE, ELLE LE DIT : la page envoie `null` (`declaration::ou_videe`), et ce que la case disait s'efface.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    se_vide: bool,
    /// Les types de media qu'une case de fichier prend (`catalogue::Forme::Fichier`).
    #[serde(skip_serializing_if = "Option::is_none")]
    admis: Option<&'static [&'static str]>,
    /// CE QUI S'INSERE DANS SES TEXTES (`ecran::AInserer` : les paragraphes d'un modele de contrat), dans l'ordre ; ses
    /// rangees se lisent alors l'une sous l'autre, chacune son titre et son texte, et se deplacent. Vide : rien.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    a_inserer: Vec<crate::ecran::AInserer>,
}

/// UNE LECTURE QU'UNE CASE FAIT AVEC LES CASES DE SON ECRAN (`CaseDeLaFiche::faisant_lire`) : son libelle (le lien), sa
/// route et sa charge, a laquelle s'ajoute ce que disent les cases de l'ecran, sous leurs cles ; la route rend un ecran.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct LectureDeLaCase {
    pub(crate) libelle: &'static str,
    pub(crate) route: crate::catalogue::Route,
    pub(crate) charge: crate::enveloppe::Charge,
}

/// UNE PARTIE D'UNE CASE FAITE DE CASES (le signataire, le compte bancaire, le taux AT/MP, une rangee d'un autre
/// etablissement) : son chemin dans la valeur (`taux.t1_cadre`), son libelle, sa forme, son aide, son exemple, ce que le
/// moteur prend pour elle vide, ses choix, et si elle
/// est ouverte (une partie fermee est vide : elle n'a pas de sens pour ce qu'on saisit). Une cle de la valeur que la
/// route ne rend pas en partie (une forme declaree qui se deduit, une note, d'ou vient un taux) se garde telle quelle.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct PartieDeLaFiche {
    cle: String,
    libelle: String,
    forme: Forme,
    #[serde(skip_serializing_if = "Option::is_none")]
    aide: Option<String>,
    /// Son « i », comme celui d'une case (`CaseDeLaFiche::i`).
    #[serde(skip_serializing_if = "Option::is_none")]
    i: Option<LeI>,
    #[serde(skip_serializing_if = "Option::is_none")]
    exemple: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    prerempli: Option<ValeurDeCase>,
    #[serde(skip_serializing_if = "Option::is_none")]
    choix: Option<ChoixDeLaCase>,
    ouverte: bool,
}

impl<K> CaseDeLaFiche<K> {
    /// La meme, avec son « i ».
    pub(crate) fn avec_i(self, i: Option<LeI>) -> CaseDeLaFiche<K> {
        CaseDeLaFiche { i, ..self }
    }

    /// UNE CASE FAITE DE CASES QU'UN ECRAN OU UNE BOITE DE SAISIE REND HORS D'UNE FICHE (`EcranRendu` : un contrat de la
    /// DSN ; `imprevus::SaisieDUnImprevu` : le jour et l'heure ou l'on a su l'accident) : sa cle, son libelle, sa valeur,
    /// celles de ses parties qui se saisissent, ce que le moteur dit sous elle et ses temps en mots ; de base, sur toute
    /// la ligne, sans bloc ni aide.
    pub(crate) fn de_parties(cle: K, libelle: String, valeur: Option<ValeurDeCase>, parties: Vec<PartieDeLaFiche>, dit: Vec<String>, temps: Option<TempsDeLaCase<String>>) -> CaseDeLaFiche<K> {
        CaseDeLaFiche {
            cle,
            bloc: String::new(),
            largeur: Largeur::Pleine,
            libelle,
            forme: Forme::Parties(&[]),
            place: PlaceDeLaCase::Base,
            aide: String::new(),
            valeur,
            exemple: None,
            prerempli: None,
            choix: None,
            parties: Some(parties),
            ajouter: None,
            retirer: None,
            dit,
            renvoi: None,
            temps,
            anomalie: None,
            i: None,
            captures: None,
            voir: None,
            lire: Vec::new(),
            obligatoire: false,
            se_vide: false,
            admis: None,
            a_inserer: Vec::new(),
        }
    }

    /// La meme case, sous le titre de bloc `bloc` (la section d'une ligne du plan comptable).
    pub(crate) fn dans_le_bloc(self, bloc: &str) -> CaseDeLaFiche<K> {
        CaseDeLaFiche { bloc: bloc.to_string(), ..self }
    }
}

impl<K> CaseDeLaFiche<K> {
    /// UNE CASE QU'UNE BOITE DE SAISIE REND (`imprevus::SaisieDUnImprevu`) : sa cle (le champ de la charge du geste qui
    /// l'enregistre), son libelle, sa forme, son aide (la bulle au survol, vide : aucune) et sa valeur (ce qui est deja
    /// saisi) ; de base, sur sa demi-largeur, sans bloc.
    pub(crate) fn de_la_boite(cle: K, libelle: crate::catalogue::Affiche, forme: Forme, aide: &str, valeur: Option<ValeurDeCase>) -> CaseDeLaFiche<K> {
        CaseDeLaFiche::de_ses_mots(cle, libelle.texte().to_string(), forme, aide.to_string(), valeur)
    }

    /// La meme, son libelle et son aide deja dits (ceux d'une chose de la compagnie, un metier, une rubrique).
    fn de_ses_mots(cle: K, libelle: String, forme: Forme, aide: String, valeur: Option<ValeurDeCase>) -> CaseDeLaFiche<K> {
        CaseDeLaFiche {
            cle,
            bloc: String::new(),
            largeur: Largeur::Demie,
            libelle,
            forme,
            place: PlaceDeLaCase::Base,
            aide,
            valeur,
            exemple: None,
            prerempli: None,
            choix: None,
            parties: None,
            ajouter: None,
            retirer: None,
            dit: Vec::new(),
            renvoi: None,
            temps: None,
            anomalie: None,
            i: None,
            captures: None,
            voir: None,
            lire: Vec::new(),
            obligatoire: false,
            se_vide: false,
            admis: None,
            a_inserer: Vec::new(),
        }
    }

    /// UNE CASE D'UNE SEULE VALEUR QU'UN ECRAN REND HORS D'UNE FICHE (le titre d'un paragraphe d'un modele de contrat) : sa
    /// cle, son libelle, sa forme et sa valeur ; de base, sur toute la ligne, sans bloc ni aide.
    pub(crate) fn simple(cle: K, libelle: crate::catalogue::Affiche, forme: Forme, valeur: Option<ValeurDeCase>) -> CaseDeLaFiche<K> {
        CaseDeLaFiche { largeur: Largeur::Pleine, ..CaseDeLaFiche::de_la_boite(cle, libelle, forme, "", valeur) }
    }

    /// UNE CASE D'UNE SEULE VALEUR QU'UN ECRAN REND HORS D'UNE FICHE, SON LIBELLE DIT PAR LA COMPAGNIE (le libelle trop long
    /// d'un export comptable) : sa cle, son libelle, sa forme et sa valeur ; de base, sur toute la ligne, sans bloc ni aide.
    pub(crate) fn de_son_libelle(cle: K, libelle: String, forme: Forme, valeur: Option<ValeurDeCase>) -> CaseDeLaFiche<K> {
        CaseDeLaFiche { largeur: Largeur::Pleine, ..CaseDeLaFiche::de_ses_mots(cle, libelle, forme, String::new(), valeur) }
    }

    /// UNE COCHE QU'UN ECRAN REND HORS D'UNE FICHE (« par défaut », d'un modele de contrat) : sa cle, son libelle et si elle est
    /// cochee ; de base, sur sa demi-largeur, sans bloc.
    pub(crate) fn coche(cle: K, libelle: String, cochee: bool) -> CaseDeLaFiche<K> {
        CaseDeLaFiche::de_ses_mots(cle, libelle, Forme::OuiNon, String::new(), ValeurDeCase::de(&cochee))
    }

    /// La meme case, qui montre `valeur` d'abord (une valeur nulle : rien).
    pub(crate) fn valant<T: Serialize + ?Sized>(self, valeur: &T) -> CaseDeLaFiche<K> {
        CaseDeLaFiche { valeur: ValeurDeCase::de(valeur), ..self }
    }

    /// La meme case, qui montre d'abord la grandeur `g` (un montant, une duree, un poids) dans l'ecriture d'une case
    /// (`socle::ecriture::EcritureDeCase`) ; `None` : rien.
    pub(crate) fn chiffree<G: socle::ecriture::EcritureDeCase>(self, g: Option<G>) -> CaseDeLaFiche<K> {
        self.valant(&socle::ecriture::CaseEcrite(&g))
    }

    /// La meme case, qui s'efface quand on la vide (`se_vide`).
    pub(crate) fn qui_se_vide(self) -> CaseDeLaFiche<K> {
        CaseDeLaFiche { se_vide: true, ..self }
    }

    /// La meme case, faite des parties `parties`.
    pub(crate) fn en_parties(self, parties: Vec<PartieDeLaFiche>) -> CaseDeLaFiche<K> {
        CaseDeLaFiche { parties: Some(parties), ..self }
    }

    /// La meme case, offrant ce que dit `choix` (une liste courte, ou une longue qui se lit quand on l'ouvre).
    pub(crate) fn a_choisir(self, choix: ChoixDeLaCase) -> CaseDeLaFiche<K> {
        CaseDeLaFiche { choix: Some(choix), ..self }
    }

    /// La meme case, ce que le moteur prend pour elle vide (`prerempli` : la valeur que la route propose) ; `None` : rien.
    pub(crate) fn proposant(self, prerempli: Option<ValeurDeCase>) -> CaseDeLaFiche<K> {
        CaseDeLaFiche { prerempli, ..self }
    }

    /// La meme case, offrant `choix` (une case qui se choisit).
    pub(crate) fn offrant(self, choix: Vec<Choix>) -> CaseDeLaFiche<K> {
        CaseDeLaFiche { choix: Some(ChoixDeLaCase::Liste(choix)), ..self }
    }

    /// Les memes rangees, que le bouton `ajouter` allonge d'une rangee (et que chacune peut quitter).
    pub(crate) fn ajoutant(self, ajouter: crate::catalogue::Affiche) -> CaseDeLaFiche<K> {
        CaseDeLaFiche { ajouter: Some(ajouter.texte().to_string()), ..self }
    }

    /// Les memes rangees, chacune quittee par le bouton `retirer` (son libelle, que la route dit comme celui de l'ajout).
    pub(crate) fn retirant(self, retirer: crate::catalogue::Affiche) -> CaseDeLaFiche<K> {
        CaseDeLaFiche { retirer: Some(retirer.texte().to_string()), ..self }
    }

    /// La meme case, rangee sous « Avancé » (repliee tant qu'on ne l'ouvre pas).
    pub(crate) fn avancee(self) -> CaseDeLaFiche<K> {
        CaseDeLaFiche { place: PlaceDeLaCase::Avance, ..self }
    }

    /// La meme case, le moteur disant `dit` sous elle (une ligne chacune).
    pub(crate) fn disant(self, dit: Vec<String>) -> CaseDeLaFiche<K> {
        CaseDeLaFiche { dit, ..self }
    }

    /// La meme case, d'une autre forme : une liste qui n'a encore rien a offrir s'ecrit en texte.
    pub(crate) fn de_forme(self, forme: Forme) -> CaseDeLaFiche<K> {
        CaseDeLaFiche { forme, ..self }
    }

    /// La meme case, dont l'aide (au survol) est `aide` : une phrase courte.
    pub(crate) fn aidant(self, aide: impl Into<String>) -> CaseDeLaFiche<K> {
        CaseDeLaFiche { aide: aide.into(), ..self }
    }

    /// La meme case, dont l'aide renvoie a `textes`.
    pub(crate) fn lisant(self, textes: Vec<droit::source::TexteALire>) -> CaseDeLaFiche<K> {
        CaseDeLaFiche { lire: textes, ..self }
    }

    /// La meme case, qui fait lire `voir` avec les cases de son ecran.
    pub(crate) fn faisant_lire(self, voir: LectureDeLaCase) -> CaseDeLaFiche<K> {
        CaseDeLaFiche { voir: Some(voir), ..self }
    }

    /// La meme case de captures, avec ses limites.
    pub(crate) fn limitee(self, captures: crate::filet::CaseDesCaptures) -> CaseDeLaFiche<K> {
        CaseDeLaFiche { captures: Some(captures), ..self }
    }

    /// Les memes rangees, dans les textes desquelles `a_inserer` s'insere.
    pub(crate) fn inserant(self, a_inserer: Vec<crate::ecran::AInserer>) -> CaseDeLaFiche<K> {
        CaseDeLaFiche { a_inserer, ..self }
    }

    /// DES RANGEES QU'UN ECRAN REND HORS D'UNE FICHE : sa cle, son libelle, sa valeur (la liste de ses rangees) et les
    /// parties de chaque rangee. Elles ne s'ajoutent ni ne se retirent (l'avenant que son envoi fait partir : seules leurs
    /// parties se saisissent), sauf `ajoutant` (les paragraphes d'un modele de contrat).
    pub(crate) fn de_rangees(cle: K, libelle: crate::catalogue::Affiche, valeur: Option<ValeurDeCase>, parties: Vec<PartieDeLaFiche>) -> CaseDeLaFiche<K> {
        CaseDeLaFiche { parties: Some(parties), ..CaseDeLaFiche::simple(cle, libelle, Forme::Rangees, valeur) }
    }
}

impl CaseDeLaFiche<engagement::saisie::Champ> {
    /// LA CASE `c` DE LA CARTE D'UN ENGAGEMENT, a sa place : son libelle, sa forme, son aide et ses parties, tels que le
    /// type de la carte les declare ; vide. Une carte a toujours une nature : sa liste n'offre pas le vide.
    pub(crate) fn de_la_carte(c: engagement::saisie::Champ, place: PlaceDeLaCase) -> CaseDeLaFiche<engagement::saisie::Champ> {
        let forme = Forme::de_la_case(c);
        let aide = crate::ouverture::aide_de_la_case(c);
        CaseDeLaFiche { place, i: LeI::de_la_carte(c), obligatoire: c == engagement::saisie::Champ::Nature, ..CaseDeLaFiche::de_ses_mots(c, engagement::carte::libelle(c).to_string(), forme, aide, None) }
    }
}

impl CaseDeLaFiche<&'static str> {
    /// LA CASE OU SE SAISIT LE CHAMP `c` DE LA CHARGE D'UNE ROUTE (`declaration::case`) : son nom pour cle, son libelle, sa
    /// forme, les choix de son type et s'il est exige, tels que la charge les declare ; vide.
    pub(crate) fn du_champ(c: crate::declaration::ChampDuType) -> CaseDeLaFiche<&'static str> {
        let crate::declaration::ChampDuType { champ, obligatoire, .. } = c;
        let choix = match champ.forme {
            Forme::Choix(l) | Forme::PlusieursChoix(l) => Some(ChoixDeLaCase::DuType(l)),
            _ => None,
        };
        CaseDeLaFiche { choix, obligatoire, admis: champ.forme.admis(), ..CaseDeLaFiche::de_la_boite(champ.nom, champ.libelle, champ.forme, "", None) }
    }

    /// La meme, exigee si le champ de la charge de `route` que sa cle nomme l'est.
    pub(crate) fn exigee_par(self, route: crate::Route) -> CaseDeLaFiche<&'static str> {
        let obligatoire = crate::champ_de_la_charge(route, self.cle).is_some_and(|c| c.obligatoire);
        CaseDeLaFiche { obligatoire, ..self }
    }

    /// La meme case, vide, montrant l'exemple que `exemples` donne sous sa cle.
    pub(crate) fn exemplifiee(self, exemples: &std::collections::BTreeMap<String, String>) -> CaseDeLaFiche<&'static str> {
        CaseDeLaFiche { exemple: exemples.get(self.cle).cloned(), ..self }
    }
}

impl PartieDeLaFiche {
    /// LA PARTIE QUE DECLARE UNE VALEUR FAITE DE PARTIES (`catalogue::Partie`, celles d'une charge) : son chemin, son
    /// libelle et sa forme tels qu'elle les dit, ouverte quand elle est de toujours ; `choix` : ce qu'elle offre quand elle
    /// se choisit dans ce que la route rend.
    pub(crate) fn de(p: &crate::catalogue::Partie, choix: Option<Vec<Choix>>) -> PartieDeLaFiche {
        PartieDeLaFiche { cle: p.cle.to_string(), libelle: p.libelle.texte().to_string(), forme: p.forme, aide: None, i: None, exemple: None, prerempli: None, choix: choix.map(ChoixDeLaCase::Liste), ouverte: p.toujours }
    }

    /// UNE PARTIE OUVERTE QUE LA ROUTE COMPOSE, d'une case qu'une boite de saisie rend (`CaseDeLaFiche::de_parties`) ou
    /// qu'un geste fait saisir (`imprevus::GesteDeRoute::en_parties`) : son chemin dans la valeur, son libelle (la suite du
    /// libelle de sa case, « à » ; le jour du virement d'une annee de la CASC-SVP ; vide, rien), sa forme et ce que le
    /// moteur prend pour elle vide (`prerempli` : il le propose, la case le montre sans l'ecrire).
    pub(crate) fn ouverte(cle: String, libelle: String, forme: Forme, prerempli: Option<ValeurDeCase>) -> PartieDeLaFiche {
        PartieDeLaFiche { cle, libelle, forme, aide: None, i: None, exemple: None, prerempli, choix: None, ouverte: true }
    }

    /// Une partie texte ouverte d'une case qu'un ecran rend (`CaseDeLaFiche::de_parties`) : son chemin, son libelle, son
    /// aide et l'exemple d'une partie vide.
    pub(crate) fn texte(cle: &str, libelle: crate::catalogue::Affiche, aide: String, exemple: Option<String>) -> PartieDeLaFiche {
        PartieDeLaFiche { cle: cle.to_string(), libelle: libelle.texte().to_string(), forme: Forme::Texte, aide: Some(aide), i: None, exemple, prerempli: None, choix: None, ouverte: true }
    }
}

/// LES VALEURS D'UNE CASE DATEE, en mots, pour l'historique replie de la fiche ou d'un ecran rendu : son libelle et ses
/// temps.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct HistoireDUneCase {
    libelle: String,
    #[serde(flatten)]
    temps: TempsDeLaCase<String>,
}

impl HistoireDUneCase {
    /// Les valeurs de la case `libelle`, en mots.
    pub(crate) fn de(libelle: String, temps: TempsDeLaCase<String>) -> HistoireDUneCase {
        HistoireDUneCase { libelle, temps }
    }
}

/// CE QUE REND `fiche` : UN ECRAN COMME LES AUTRES (`EcranRendu` : ce qu'il dit en tete, ses erreurs comprises, ses
/// gestes, ses cases ouvertes dans l'ordre, l'historique de ses cases datees, ce qu'il ouvre a cote et ce qui s'y lit
/// d'emblee), et ce qu'une fiche seule a : son titre et ce qui le suit, le dossier des
/// imprevus d'un salarie, ses categories, et les cases dont la route a recrit la valeur saisie (le numero de securite
/// sociale colle d'un coup, ce que le metier choisi remplit : la page les montre telles que la route les rend).
#[derive(Serialize)]
pub(crate) struct FicheRendue {
    #[serde(skip_serializing_if = "Option::is_none")]
    titre: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    sous_titre: Option<String>,
    #[serde(flatten)]
    ecran: EcranDeLEntete,
    /// LE DOSSIER DES IMPREVUS d'un salarie enregistre : la lecture qui le rend ; aucun : la fiche n'en a pas.
    #[serde(skip_serializing_if = "Option::is_none")]
    imprevus: Option<crate::ecran::LectureDUnePiece<crate::imprevus::ImprevusDUnSalarie>>,
    /// Ce qui l'enregistre (`enregistrer-fiche`, sa fiche et sa cle) : ses cases partent dans ses changements, et ce qui
    /// change se date.
    enregistrer: crate::redire::EnregistrerLaCase,
    categories: Vec<CategorieDeLaFiche>,
    reecrites: Vec<CaseDeFiche>,
}

impl Dite for FicheRendue {}

/// `fiche` : la fiche nommee, rendue (`rendre`). Une lecture : elle ne refuse que ce qui ne se lit pas (une cle
/// inconnue) ; une case que son type refuse est sa faute, et le reste se rend.
pub(crate) fn fiche(ctx: &Contexte, charge: FicheARendre) -> R<FicheRendue> {
    match charge {
        FicheARendre::Entreprise { changements, changees } => rendre::<FicheEntrepriseDatee>(ctx, None, changements, changees),
        FicheARendre::Salarie { cle, changements, changees } => rendre::<FicheSalarieDatee>(ctx, cle, changements, changees),
        FicheARendre::Spectacle { cle, changements, changees } => rendre::<FicheSpectacleDatee>(ctx, cle, changements, changees),
    }
}

/// LA FICHE `cle` RENDUE : l'enregistree (neuve sans cle), sa forme lisible comblee (`comblee`), et ce qui est saisi pose
/// dessus (`changements`, comme a l'ecriture : une case qu'on ne nomme pas garde sa valeur, une case videe est vide) ;
/// ses anomalies (sans saisie, la verification de sa pastille dans la liste, `anomalies_enregistrees` ; avec, comme a
/// l'ecriture, `anomalies_saisies`), les cases que la fiche montre au jour de l'ecran (`fiches::montres`), dans l'ordre
/// de la table, et ses temps. Ce que la route recrit de la saisie suit les cases qui viennent de changer (`changees`).
fn rendre<F: SorteDeFiche>(ctx: &Contexte, cle: Option<F::Cle>, changements: Option<socle::forme::Liste>, changees: Option<Vec<CaseDeFiche>>) -> R<FicheRendue> {
    let jour = ctx.aujourdhui;
    let enregistree = match (F::montree(ctx, cle.as_ref()), &cle) {
        (Some(p), _) => p,
        (None, None) => F::retenue(F::Plate::default()),
        (None, Some(c)) => return Err(socle::echec::erreur(Classe::Manque, socle::mots!("Aucune fiche {} « {} ».", F::NOM, F::cle_dite(c)))),
    };
    let depart = comblee::<F>(&enregistree)?;
    let mut plate = depart.clone();
    let (mut reecrites, fautes, saisie) = match &changements {
        None => (Vec::new(), Vec::new(), false),
        Some(liste) => {
            let (lus, mut fautes, coupees) = Changements::<F::Changement>::lire(liste, Some(&depart)).map_err(|e| e.reclasser(Classe::MalFormee))?;
            for ch in lus.0 {
                F::appliquer(&mut plate, ch);
            }
            // Aucune case nommee : aucune ne vient de changer.
            let changees: &[CaseDeFiche] = match &changees {
                Some(l) => l,
                None => &[],
            };
            // Une saisie coupee en deux cases (`droit::fiche::SaisieCollee`) les recrit toutes deux.
            let mut reecrites: Vec<CaseDeFiche> = coupees.iter().flat_map(|s| [s.case, s.suite]).collect();
            reecrites.extend(F::reprendre_la_saisie(ctx, changees, &mut plate, &mut fautes)?);
            (reecrites, fautes, true)
        }
    };
    // A l'ouverture, aucune liste ; a une relecture, les cases qui viennent de changer (aucune nommee : aucune).
    let venues: Option<&[CaseDeFiche]> = match (&changements, &changees) {
        (None, _) => None,
        (Some(_), Some(l)) => Some(l),
        (Some(_), None) => Some(&[]),
    };
    reecrites.extend(F::proposer(&mut plate, venues)?);
    // CE QUI EST TAPE ET QUE SON TYPE REFUSE, OU QUI ATTEND SA SUITE, SE MONTRE TEL QUEL, a cote de ce qu'il faut dire : la
    // fiche ne revient pas a la valeur d'avant, et une partie s'ouvre sur ce que la personne vient de choisir.
    let refusees: Vec<(CaseDeFiche, ValeurDeCase)> = fautes.iter().filter_map(|f| f.tapee.clone().map(|v| (f.case, v))).collect();
    // Sans saisie ni proposition, la verification de la pastille ; sinon celle de la fiche telle qu'elle se montre.
    let anomalies = if saisie || !reecrites.is_empty() {
        let tapee = Tapee { fiche: plate, fautes };
        let anomalies = anomalies_saisies::<F>(ctx, &tapee)?;
        plate = tapee.fiche;
        anomalies
    } else {
        anomalies_enregistrees::<F>(&enregistree)?
    };
    // Une valeur que le fichier porte et qui ne se lit plus se montre sur sa case, sa seule anomalie.
    let anomalies = super::ecriture::avec_les_illisibles::<F>(ctx, cle.as_ref(), anomalies);
    // L'entreprise d'une fiche de salarie ou de spectacle est celle de la compagnie ; celle de la fiche Employeur, la
    // fiche elle-meme, telle qu'on la saisit.
    let entreprise: &ChampsEntreprise = match F::a_juger(&plate) {
        FicheAJuger::Entreprise(e) => e,
        FicheAJuger::Salarie(_) | FicheAJuger::Spectacle(_) => &ctx.entreprise,
    };
    // Les permanents du jour ne se lisent que pour la fiche qui en a l'usage (`fiches::montres`).
    let dus = || Ok(!engagement::permanents::Permanents::de(ctx, &socle::date::Periode::du_jour(jour))?.dus.is_empty());
    let super::Montres { cases: montres, .. } = super::montres(ctx, F::a_juger(&plate), cle.as_ref().and_then(F::salarie), entreprise, &dus)?;
    let table = cases_des_fiches::fiche(F::NOM)?;
    let historique = historique::<F>(ctx, cle.as_ref(), &table, &jour)?;
    // LES TEMPS DES AUTRES ETABLISSEMENTS, rangee par rangee, sous leur case (la page les dit sous chaque rangee) : la
    // valeur d'avant et celle a venir de chacune de leurs parties, telle qu'elle s'ecrit.
    let des_etablissements = match F::NOM {
        NomDeFiche::Entreprise => crate::ouverture::temps_des_etablissements(ctx, &jour)?.map(|t| t.dits(&|v| v.map(|v| v.en_mots()))),
        NomDeFiche::Salarie | NomDeFiche::Spectacle => None,
    };
    // L'organisme Urssaf que le code postal de la compagnie donne : le cas ordinaire du code Urssaf (`Avance::DuCodePostal`).
    let du_code_postal = match entreprise.code_postal.portee() {
        Some(cp) => droit::urssaf::base()?.du_code_postal(cp),
        None => None,
    };
    let listes = std::cell::OnceCell::new();
    let completer = Completer::de(ctx, F::a_juger(&plate), cle.as_ref().and_then(F::salarie), &|k| montres.contains(&k), &listes, &reecrites)?;
    let mut cases = Vec::new();
    let mut avancees = Vec::new();
    for c in table.iter().filter(|c| montres.contains(&c.cle)) {
        let refusee = refusees.iter().find(|(k, _)| *k == c.cle).map(|(_, v)| v);
        let ecrite = |chemin: &[&str]| match refusee {
            Some(v) => v.ecrite_au_chemin(chemin),
            None => plate.ecrite_au_chemin(c.cle, chemin),
        };
        let valeur = refusee.cloned().or_else(|| plate.valeur_ecrite(c.cle));
        let Some(mut case) = case_du_champ(ctx, F::NOM, c, valeur, &ecrite)? else { continue };
        if !completer.case(ctx, &mut case)? {
            continue;
        }
        if case.place == PlaceDeLaCase::Avance {
            avancees.push((c.cle, match () {
                _ if c.ecart(&plate, du_code_postal.as_ref().map(|c| c.as_str())) => SousUnRepli::Dite,
                _ if case.prerempli.is_some() || reecrites.contains(&c.cle) => SousUnRepli::RemplieParLeLogiciel,
                _ => SousUnRepli::Vide,
            }));
        }
        case.anomalie = anomalies.iter().find(|a| a_l_ecran(&table, a.champ) == c.cle).cloned();
        case.temps = match historique.iter().find(|h| h.temps.champ == CaseDatee::Case(c.cle)) {
            Some(h) => Some(h.temps.clone()),
            None => des_etablissements.clone().filter(|t| t.champ == CaseDatee::Case(c.cle)),
        };
        cases.push(case);
    }
    let (erreurs_titre, erreurs_note) = crate::ouverture::erreurs_dites(anomalies.iter().filter(|a| a.gravite == Gravite::Erreur).count());
    let enregistrer = match &cle {
        Some(c) => crate::redire::EnregistrerLaCase::de(&F::nommee(c.clone())),
        None => crate::redire::EnregistrerLaCase::de_la_neuve(F::NOM),
    };
    let EnteteDeLaFiche { titre, sous_titre, imprevus, mut ecran, avance } = F::entete(ctx, cle.as_ref(), &enregistree)?;
    let a_montrer: Vec<CaseDeFiche> = {
        let datees = historique.iter().filter_map(|h| match &h.temps.champ {
            CaseDatee::Case(k) if !cases.iter().any(|c| c.cle == *k) => Some(*k),
            CaseDatee::Case(_) | CaseDatee::Contrat(_) => None,
        });
        cases.iter().map(|c| c.cle).chain(datees).collect()
    };
    let categories = ranger_par_categorie(F::NOM, &table, &a_montrer, &avancees, avance)?;
    // OU SONT SES ERREURS : dans une fiche rangee par categorie, chacune de celles qui en tiennent, par son nom.
    let en_faute = |c: &CategorieDeLaFiche| cases.iter().any(|k| c.cases.contains(&k.cle) && k.anomalie.as_ref().is_some_and(|a| a.gravite == Gravite::Erreur));
    let nommees: Vec<String> = categories.iter().filter(|c| en_faute(c)).filter_map(|c| c.nom).map(|n| format!("« {} »", n)).collect();
    let erreurs_note = if nommees.is_empty() { erreurs_note.to_string() } else { format!("dans {}", nommees.join(", ")) };
    ecran.encarts.extend(erreurs_titre.map(|t| crate::Encart::de(socle::ecran::EtatDEcran::Refuse, &t, erreurs_note)));
    ecran.cases = cases;
    ecran.historique = historique;
    Ok(FicheRendue { titre, sous_titre, ecran, imprevus, enregistrer, categories, reecrites })
}

/// LES CATEGORIES DE LA FICHE `nom` (`CategorieDeLaFiche`) : celles de l'employeur, dans l'ordre du menu
/// (`cases_des_fiches::categories_de_l_employeur`), chacune les cases de ses blocs ; un salarie ou un spectacle, une seule, sans nom.
/// Une valeur datee d'une case que la table ne connait plus va dans la premiere.
fn ranger_par_categorie(nom: NomDeFiche, table: &[Champ], cases: &[CaseDeFiche], avancees: &[(CaseDeFiche, SousUnRepli)], gestes: Vec<(Option<CategorieDeLEmployeur>, GesteDeLEntete)>) -> R<Vec<CategorieDeLaFiche>> {
    let neuve = |nom| CategorieDeLaFiche { nom, cases: Vec::new(), avance_ouvert: false, avance: EcranRendu::vide() };
    let rangees = match nom {
        NomDeFiche::Entreprise => cases_des_fiches::categories_de_l_employeur()?,
        NomDeFiche::Salarie | NomDeFiche::Spectacle => &[],
    };
    let mut categories: Vec<CategorieDeLaFiche> = if rangees.is_empty() { vec![neuve(None)] } else { rangees.iter().map(|c| neuve(Some(c.categorie))).collect() };
    for k in cases {
        let bloc = table.iter().find(|c| c.cle == *k).map(|c| c.bloc.as_str());
        let i = match rangees.iter().position(|r| bloc.is_some_and(|b| r.blocs.iter().any(|x| x == b))) {
            Some(i) => i,
            None => 0,
        };
        categories[i].avance_ouvert |= SousUnRepli::ouvre(avancees.iter().filter(|(c, _)| c == k).map(|(_, x)| *x));
        categories[i].cases.push(*k);
    }
    for (dans, geste) in gestes {
        match categories.iter_mut().find(|c| c.nom == dans) {
            Some(c) => c.avance.gestes.push(geste),
            None => return Err(socle::echec::erreur(socle::echec::Classe::DefautDuLogiciel, socle::du_logiciel!("Un geste de la fiche n'a pas sa catégorie."))),
        }
    }
    Ok(categories)
}

/// CE QUE LE MOTEUR SAIT DE PLUS SUR LES CASES D'UNE FICHE, telle qu'on la saisit, qu'il rend avec elles : celles de
/// l'entreprise (`completer_l_entreprise`), celles d'un salarie (`completer_le_salarie`, avec les listes lues une fois
/// par reponse, et sa complementaire sante quand sa case s'ouvre) ; un spectacle n'en a pas.
enum Completer<'a> {
    Entreprise(&'a ChampsEntreprise),
    Salarie(CeQuiCompleteUnSalarie<'a>),
    Rien,
}

/// CE QUI COMPLETE LA FICHE D'UN SALARIE.
struct CeQuiCompleteUnSalarie<'a> {
    fiche: &'a droit::fiche::ChampsSalarie,
    listes: &'a ListesDuSalarie,
    sante: Option<SanteDuSalarie>,
    /// La commune de naissance vient d'etre proposee (`proposer_au_salarie`).
    naissance_proposee: bool,
    /// Sa cle ; aucune : une fiche neuve.
    qui: Option<&'a IdSalarie>,
}

impl<'a> Completer<'a> {
    /// Pour la fiche `fiche`, dont les cases `montree` s'ouvrent ; `listes` : celles d'un salarie, lues a la premiere
    /// fiche de salarie de la reponse qui les demande, puis gardees.
    /// `qui` : le salarie enregistre dont c'est la fiche.
    fn de(ctx: &Contexte, fiche: FicheAJuger<'a>, qui: Option<&'a IdSalarie>, montree: &dyn Fn(CaseDeFiche) -> bool, listes: &'a std::cell::OnceCell<ListesDuSalarie>, proposees: &[CaseDeFiche]) -> R<Completer<'a>> {
        Ok(match fiche {
            FicheAJuger::Entreprise(e) => Completer::Entreprise(e),
            FicheAJuger::Salarie(s) => {
                let lues = match listes.get() {
                    Some(l) => l,
                    None => {
                        let l = ListesDuSalarie::lire(ctx)?;
                        listes.get_or_init(|| l)
                    }
                };
                let sante = if montree(droit::fiche::CasePieceSalarie::SanteSvp.into()) { Some(SanteDuSalarie::lire(ctx)?) } else { None };
                let naissance_proposee = proposees.contains(&droit::fiche::CaseSalarie::LieuNaissanceAffichage.into());
                Completer::Salarie(CeQuiCompleteUnSalarie { fiche: s, listes: lues, sante, naissance_proposee, qui })
            }
            FicheAJuger::Spectacle(_) => Completer::Rien,
        })
    }

    /// La case completee ; faux : la route ne l'ouvre pas (`completer_le_salarie`).
    fn case(&self, ctx: &Contexte, case: &mut CaseDeLaFiche) -> R<bool> {
        match self {
            Completer::Entreprise(e) => completer_l_entreprise(ctx, e, case).map(|_| true),
            Completer::Salarie(de_quoi) => completer_le_salarie(ctx, de_quoi, case),
            Completer::Rien => Ok(true),
        }
    }
}

impl CaseDeLaFiche {
    /// La case d'une fiche montree parmi celles d'autres fiches : son libelle dit aussi a qui elle est (`qui`).
    pub(crate) fn a_qui(self, qui: &str) -> CaseDeLaFiche {
        CaseDeLaFiche { libelle: format!("{} — {}", self.libelle, qui), ..self }
    }
}

/// LA CASE QUE LE MOTEUR PROPOSE DE REMPLIR (« Pour démarrer » : `routes::rappels`), sur la fiche `fiche`, de valeur
/// `valeur` (`ecrite` : ce qu'ecrit la fiche, case et chemin) : dessinee comme dans sa fiche. La case d'une structure
/// n'a que la partie qui manque (les autres se gardent, la route ne les rendant pas). Aucune pour une case qui ne se
/// saisit pas, que la fiche n'ouvre pas, ou une cle que la table ne connait pas. `listes` : celles d'un salarie, lues
/// une fois pour toutes les lignes de la reponse.
pub(crate) fn case_a_remplir(
    ctx: &Contexte,
    listes: &std::cell::OnceCell<ListesDuSalarie>,
    fiche: FicheAJuger<'_>,
    chemin: &CheminDeFiche,
    valeur: Option<ValeurDeCase>,
    ecrite: &dyn Fn(CaseDeFiche, &[&str]) -> MotEcrit,
) -> R<Option<CaseDeLaFiche>> {
    let Some(c) = cases_des_fiches::champ(fiche.nom(), chemin.champ)?.filter(|c| c.ecran && !c.calcule()) else { return Ok(None) };
    let Some(mut case) = case_du_champ(ctx, fiche.nom(), &c, valeur, &|ch: &[&str]| ecrite(c.cle, ch))? else { return Ok(None) };
    if !Completer::de(ctx, fiche, None, &|k| k == c.cle, listes, &[])?.case(ctx, &mut case)? {
        return Ok(None);
    }
    if let (Some(dans), Some(parties)) = (&chemin.dans, case.parties.as_mut()) {
        let voulue = dans.to_string();
        parties.retain(|p| p.cle == voulue);
        parties.iter_mut().for_each(|p| p.ouverte = true);
    }
    Ok(Some(case))
}

/// LA CASE D'UNE FICHE A CREER, de valeur `valeur` (`import::geste_nommer`) : dessinee comme dans sa fiche, sans rien
/// juger de ce qui manque. Aucune pour une case qui ne se saisit pas, ou une cle que la table ne connait pas.
pub(crate) fn case_de_la_neuve(ctx: &Contexte, nom: NomDeFiche, k: CaseDeFiche, valeur: Option<ValeurDeCase>) -> R<Option<CaseDeLaFiche>> {
    let Some(c) = cases_des_fiches::champ(nom, k)?.filter(|c| c.ecran && !c.calcule()) else { return Ok(None) };
    case_du_champ(ctx, nom, &c, valeur, &|_: &[&str]| MotEcrit::Vide)
}

/// LA CASE A SAISIR DE NOUVEAU (`crate::redire`) : la case `k` de la fiche `nom`, dessinee comme dans sa fiche, vide.
/// Aucune pour une cle que la table ne connait pas, ou pour la ligne de l'histoire.
pub(crate) fn case_a_redire(ctx: &Contexte, nom: NomDeFiche, k: CaseDeFiche) -> R<Option<CaseDeLaFiche>> {
    let Some(c) = cases_des_fiches::champ(nom, k)? else { return Ok(None) };
    case_du_champ(ctx, nom, &c, None, &|_: &[&str]| MotEcrit::Vide)
}

/// LA CASE A REMPLIR TELLE QUE LA ROUTE LA REND (`droit::fiche::CaseARemplir`), sous un refus (`enveloppe::APart`) ou
/// sur la carte (`mois::ACompleter`) : ou elle vit (`ou`, par la cle de la page qui l'ouvre), la case que la fiche
/// montre (`case`), et l'endroit complet en mots, compose depuis la place de la case dans sa fiche (`champs-base.json` :
/// son libelle, « Avancé ») et le nom de la fiche. La page en fait un lien, sous la phrase ; la ligne de commande le
/// lit tel quel.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct CaseARemplirVue {
    ou: droit::fiche::OuRemplir,
    #[serde(skip_serializing_if = "Option::is_none")]
    case: Option<CaseDeFiche>,
    /// La case de sa structure qui manque, quand le refus la connait (`droit::fiche::CaseARemplir::dans`) : le lien y
    /// porte le curseur.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    dans: Option<droit::fiche::NomDeCase>,
    endroit: String,
    /// Les autres cases que la meme phrase nomme.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    autres: Vec<CaseARemplirVue>,
}

impl CaseARemplirVue {
    /// La case `c`, rendue : la case que sa fiche montre (la forme lisible dont elle se deduit), sa case qui manque
    /// quand le refus la connait, et l'endroit en mots. Une case que la table de sa fiche ne connait pas est un defaut
    /// du logiciel.
    pub(crate) fn de(c: &droit::fiche::CaseARemplir) -> R<CaseARemplirVue> {
        let nom = c.ou.fiche().map(|f| f.nom());
        let mut endroit = vec![c.ou.endroit()];
        let mut case = None;
        let mut dans = None;
        if let (Some(nom), Some(k)) = (nom, c.case) {
            let defaut = |k: &dyn std::fmt::Display| {
                socle::echec::erreur(Classe::DefautDuLogiciel, format!(socle::du_logiciel!("La case « {} » n'est pas dans la fiche {}."), k, nom))
            };
            let champ = cases_des_fiches::champ(nom, k)?.ok_or_else(|| defaut(&k))?;
            let montre = cases_des_fiches::champ(nom, champ.a_l_ecran())?.ok_or_else(|| defaut(&k))?;
            if montre.avance.is_some() {
                endroit.push("Avancé".to_string());
            }
            endroit.push(montre.libelle.clone());
            if let Some(d) = c.dans {
                // La case de la structure que l'ecran montre : la forme lisible dont elle se deduit, ou elle-meme.
                let parties = montre.champs.as_deref().ok_or_else(|| defaut(&format!("{}.{}", k, d)))?;
                let de = |n: droit::fiche::NomDeCase| parties.iter().find(|p| p.cle.seul() == Some(n));
                let partie = de(d).ok_or_else(|| defaut(&format!("{}.{}", k, d)))?;
                let partie = match partie.derive_de.as_ref().and_then(|x| x.seul()) {
                    Some(lisible) => de(lisible).ok_or_else(|| defaut(&format!("{}.{}", k, lisible)))?,
                    None => partie,
                };
                endroit.push(partie.libelle.clone());
                dans = partie.cle.seul();
            }
            case = Some(montre.cle);
        }
        let autres = c.autres.iter().map(CaseARemplirVue::de).collect::<R<_>>()?;
        Ok(CaseARemplirVue { ou: c.ou.clone(), case, dans, endroit: endroit.join(" › "), autres })
    }

    /// La case a remplir que le refus `e` porte a part, rendue ; aucune s'il n'en porte pas.
    pub(crate) fn du_refus(e: &socle::echec::Echec) -> R<Option<CaseARemplirVue>> {
        e.forme_a_part::<droit::fiche::CaseARemplir>().map(CaseARemplirVue::de).transpose()
    }
}

/// La case que la fiche montre pour la cle `k` : la forme lisible dont elle se deduit, ou elle-meme.
fn a_l_ecran(table: &[Champ], k: CaseDeFiche) -> CaseDeFiche {
    match table.iter().find(|c| c.cle == k) {
        Some(c) => c.a_l_ecran(),
        None => k,
    }
}

/// LA CASE DU CHAMP `c` de valeur `valeur`, sans temps ni faute (`ecrite` : ce qu'ecrit la fiche au bout d'un chemin
/// dans la case) ; aucune pour la ligne de
/// l'histoire, qui n'est pas une case. Une case faite de cases rend ses parties ; une liste de cases, ses rangees.
fn case_du_champ(ctx: &Contexte, nom: NomDeFiche, c: &Champ, valeur: Option<ValeurDeCase>, ecrite: &dyn Fn(&[&str]) -> MotEcrit) -> R<Option<CaseDeLaFiche>> {
    let parties_decrites = c.champs.as_deref().filter(|l| !l.is_empty());
    // UNE LISTE DE VALEURS D'UNE LISTE FERMEE (les jours travailles) : sa forme les declare (`Declaree::valeurs`), elle se
    // coche valeur par valeur.
    // La ligne de l'histoire n'est pas une case.
    if c.cle == CaseDeFiche::Case(droit::fiche::NomDeCase::HISTORIQUE) {
        return Ok(None);
    }
    // Une case fermee pour l'instant ne se montre pas : elle promettrait ce qui n'est pas encore (AGENTS, « Ce que
    // voit la personne »). Ouverte (une fictive), elle se montre comme les autres.
    if super::ecriture::fermee(ctx, c)?.is_some() {
        return Ok(None);
    }
    let sorte = sorte_de_la_case(c)?;
    let valeurs = c.declaree.as_ref().map(|d| d.valeurs).filter(|v| !v.is_empty());
    let forme = match (sorte, parties_decrites, &c.ligne, valeurs) {
        (SorteDeCase::Structure, Some(_), Some(_), _) => Forme::Rangees,
        (SorteDeCase::Structure, Some(_), None, _) => Forme::Parties(&[]),
        (SorteDeCase::Structure, None, _, Some(_)) => Forme::Liste,
        (s, _, _, _) => forme_de(s),
    };
    let choix = match (sorte, valeurs) {
        (SorteDeCase::Choix, _) => Some(choix_de(&c.choix, c.libelles.as_ref())),
        (SorteDeCase::Structure, Some(v)) if parties_decrites.is_none() => Some(v.iter().map(|x| Choix::de(x, x)).collect()),
        _ => None,
    };
    let montrees: Vec<&Case> = parties_decrites.into_iter().flatten().filter(|s| s.ecran && !s.calcule()).collect();
    let parties = match parties_decrites {
        Some(_) => {
            let mut parties = montrees.iter().map(|s| partie_de(ctx, nom, c.cle, s, ecrite)).collect::<R<Vec<_>>>()?;
            ouvrir_par_les_choix(&montrees, &mut parties);
            Some(parties)
        }
        None => None,
    };
    let place = match c.avance {
        Some(_) => PlaceDeLaCase::Avance,
        None => PlaceDeLaCase::Base,
    };
    // Du HTML colle se rend nettoye, comme il s'ecrit et comme il part (`envois::signature_courriel::nettoyer`).
    let valeur = match (sorte, valeur) {
        (SorteDeCase::Html, Some(v)) => match v.ecrite() {
            MotEcrit::Mot(t) => Some(ValeurDeCase::texte(envois::signature_courriel::nettoyer(&t))),
            _ => Some(v),
        },
        (_, v) => v,
    };
    let valeur = match valeur {
        Some(v) => Some(a_la_francaise(c, sorte, v)?),
        None => None,
    };
    // Une liste plus longue qu'une liste courte se lit quand on l'ouvre (AGENTS, « On ne charge que ce qu'on ouvre ») :
    // la case ne porte que ce qui y est choisi.
    let longue = choix.as_ref().filter(|l| l.len() > CHOIX_D_UNE_LISTE_COURTE).cloned();
    let mut case = CaseDeLaFiche {
        cle: c.cle,
        bloc: c.bloc.clone(),
        largeur: c.largeur,
        libelle: c.libelle.clone(),
        forme,
        place,
        aide: c.aide.clone(),
        valeur,
        exemple: Some(c.exemple.clone()).filter(|e| !e.is_empty()),
        prerempli: None,
        choix: choix.map(ChoixDeLaCase::Liste),
        parties,
        ajouter: c.ligne.as_ref().map(|l| format!("+ Ajouter un {}", l)),
        retirer: None,
        dit: Vec::new(),
        renvoi: None,
        temps: None,
        anomalie: None,
        i: LeI::de_la_fiche(nom, c.cle, c.i.as_ref()),
        captures: None,
        voir: None,
        lire: Vec::new(),
        obligatoire: false,
        se_vide: false,
        admis: None,
        a_inserer: Vec::new(),
    };
    if let Some(choix) = longue {
        a_la_liste(&mut case, ListeLongue::DeLaFiche { fiche: nom, case: c.cle }, &choix, &|code: &str| Ok(code.to_string()))?;
    }
    Ok(Some(case))
}

/// Les choix d'une liste courte viennent avec sa case ; au-dela, la liste se lit quand on l'ouvre (`a_la_liste`).
const CHOIX_D_UNE_LISTE_COURTE: usize = 50;

/// LES CHOIX DE LA CASE `case` DE LA FICHE `nom`, tels que la table les offre (`choix_de`), sans la ligne vide
/// (`liste::ListeLongue::DeLaFiche`) ; aucun pour une case que la table ne connait pas.
pub(crate) fn choix_de_la_case(nom: NomDeFiche, case: CaseDeFiche) -> R<Vec<Choix>> {
    Ok(match cases_des_fiches::champ(nom, case)? {
        Some(c) => choix_de(&c.choix, c.libelles.as_ref()).into_iter().filter(|x| !x.code().is_empty()).collect(),
        None => Vec::new(),
    })
}

/// LA PARTIE `s` D'UNE CASE FAITE DE CASES : ouverte quand les autres cases de sa structure l'ouvrent (`si`, sur ce que la
/// fiche ecrit dans la structure) et que la compagnie en a l'usage (`si_configuration` : le versement mobilite des autres
/// etablissements).
fn partie_de(ctx: &Contexte, nom: NomDeFiche, cle: CaseDeFiche, s: &Case, ecrite: &dyn Fn(&[&str]) -> MotEcrit) -> R<PartieDeLaFiche> {
    let configuration = match s.si_configuration.as_deref() {
        None => true,
        Some("versement_mobilite_des_etablissements") => crate::ouverture::versement_mobilite_des_etablissements(ctx)?,
        Some(autre) => return Err(socle::echec::livree(&cases_des_fiches::BASE, &format!("{} : la configuration ne dit pas « {} »", s.cle, autre))),
    };
    let ouverte = configuration && s.si.as_ref().is_none_or(|si| si.remplie_par(&|n| ecrite(&[n.nom()])));
    let forme = match s.sorte() {
        Some(x) => forme_de(x),
        None => return Err(socle::echec::livree(&cases_des_fiches::BASE, &format!("{} : la case de la structure n'a pas de sorte", s.cle))),
    };
    Ok(PartieDeLaFiche {
        cle: s.cle.to_string(),
        libelle: s.libelle.clone(),
        forme,
        aide: s.aide.clone().filter(|a| !a.is_empty()),
        i: s.i.as_ref().map(|_| LeI::d_une_partie(nom, cle, &s.cle)),
        exemple: s.exemple.clone().filter(|e| !e.is_empty()),
        prerempli: None,
        choix: s.choix.as_deref().map(|l| ChoixDeLaCase::Liste(choix_de(l, s.libelles.as_ref()))),
        ouverte,
    })
}

/// CHAQUE CHOIX DIT LES PARTIES QU'IL OUVRE (`Choix::ouvrant`), telles que leur condition (`si`) le declare : « un jour du
/// mois » ouvre le numero du jour des qu'on le prend, avant que rien ne soit ecrit ; un autre choix la ferme. Une condition
/// sur une case qui n'a pas de choix rendus (un pays) ouvre sa partie une fois la fiche ecrite (`partie_de`).
fn ouvrir_par_les_choix(cases: &[&Case], parties: &mut [PartieDeLaFiche]) {
    for case in cases.iter().filter(|s| s.cle.devant.is_empty()) {
        let Some(Condition::Toutes(l)) = &case.si else { continue };
        let [(de, admises)] = &l[..] else { continue };
        let Some(p) = parties.iter_mut().find(|p| p.cle == de.nom()) else { continue };
        let Some(ChoixDeLaCase::Liste(choix)) = p.choix.as_mut() else { continue };
        for c in choix.iter_mut().filter(|c| admises.iter().any(|a| a == c.code())) {
            *c = c.clone().ouvrant_aussi(case.cle.nom.nom());
        }
    }
}

/// LA FORME QU'ON SAISIT D'UNE CASE SIMPLE DE FICHE, tiree de sa sorte (`droit::fiche::SorteDeCase`, celle de son type) :
/// un texte (de toute ecriture, un code risque, un pays par son code ISO, un moment), un jour, un mois, un montant ou un
/// taux (deux decimales au moins, `nombre_dit`), un nombre, une valeur d'une liste fermee que la route rend a cote
/// (`choix`), un oui-non, du HTML colle, une valeur composee que la table ne decrit pas case par case (en lecture).
fn forme_de(s: SorteDeCase) -> Forme {
    use SorteDeCase as S;
    match s {
        S::Texte | S::Officiel | S::Chiffres | S::Courriel | S::CodeRisque | S::Pays | S::Moment => Forme::Texte,
        S::Jour => Forme::Date,
        S::Mois => Forme::Mois,
        S::Montant => Forme::Montant,
        S::Taux => Forme::Taux,
        S::Nombre => Forme::Nombre,
        S::Choix => Forme::ChoixRendu,
        S::OuiNon => Forme::OuiNon,
        S::Html => Forme::Html,
        S::Structure => Forme::Objet,
    }
}

/// LA VALEUR `v` D'UNE CASE, LA GRANDEUR AU BOUT DE `chemin` DE SORTE `sorte` ECRITE A LA FRANCAISE (`texte::dans_sa_case`),
/// telle que la personne la lit et la retape : un montant et un taux a deux decimales au moins (« 29 848,68 », « 1,50 »),
/// un nombre sans zero inutile (« 17,5 »). Une autre sorte reste telle qu'elle s'ecrit.
/// LA SORTE DE LA CASE `c` (`Champ::sorte`) : toute case de la table en a une, que `ranger` pose ; sinon la table livree
/// est fausse.
fn sorte_de_la_case(c: &Champ) -> R<SorteDeCase> {
    c.sorte().ok_or_else(|| socle::echec::livree(&cases_des_fiches::BASE, &format!("{} : la case n'a pas de sorte", c.cle)))
}

/// UNE VALEUR DE LA CASE `c`, DE SORTE `sorte`, ECRITE A LA FRANCAISE (`nombre_dit`) : la case elle-meme, ou chaque partie
/// montree qui est une grandeur. La case la rend ainsi, et son historique la dit ainsi (`en_mots`).
fn a_la_francaise(c: &Champ, sorte: SorteDeCase, v: ValeurDeCase) -> R<ValeurDeCase> {
    Ok(ALaFrancaise::de(c, sorte)?.dire(v))
}

/// CE QUI ECRIT A LA FRANCAISE UNE VALEUR D'UNE CASE (`a_la_francaise`) : sa sorte, et celle de chaque partie montree,
/// lues une fois (une partie sans sorte refuse : la table livree est fausse).
struct ALaFrancaise {
    sorte: SorteDeCase,
    parties: Vec<(String, SorteDeCase)>,
}

impl ALaFrancaise {
    fn de(c: &Champ, sorte: SorteDeCase) -> R<ALaFrancaise> {
        let mut parties = Vec::new();
        for s in c.champs.iter().flatten().filter(|s| s.ecran && !s.calcule()) {
            let x = s.sorte().ok_or_else(|| socle::echec::livree(&cases_des_fiches::BASE, &format!("{} : la case de la structure n'a pas de sorte", s.cle)))?;
            parties.push((s.cle.to_string(), x));
        }
        Ok(ALaFrancaise { sorte, parties })
    }

    fn dire(&self, v: ValeurDeCase) -> ValeurDeCase {
        let mut v = nombre_dit(v, &[], self.sorte);
        for (cle, x) in &self.parties {
            v = nombre_dit(v, &cle.split('.').collect::<Vec<_>>(), *x);
        }
        v
    }
}

fn nombre_dit(v: ValeurDeCase, chemin: &[&str], sorte: SorteDeCase) -> ValeurDeCase {
    use SorteDeCase as S;
    let decimales = match sorte {
        S::Montant | S::Taux => 2,
        S::Nombre => 0,
        S::Texte | S::Officiel | S::Chiffres | S::Courriel | S::Html | S::Jour | S::Mois | S::Moment | S::Choix | S::Pays | S::CodeRisque | S::OuiNon | S::Structure => return v,
    };
    v.nombre_dit_au_chemin(chemin, &|d| socle::texte::dans_sa_case(d, decimales))
}

/// Le choix vide d'une liste qui n'en dit pas : rien n'est choisi.
pub(crate) const A_CHOISIR: &str = "— à choisir —";

/// CE QU'OFFRE UNE CASE QUI SE CHOISIT : chacune de ses valeurs (`choix` de `champs-base.json`), dans l'ordre de la table,
/// avec le libelle que la table lui donne (`libelles`), ou telle qu'elle s'ecrit ; la ligne vide en tete, avec le libelle
/// que la table lui donne (ce que vaut le vide), sinon « — à choisir — ».
fn choix_de(choix: &[String], libelles: Option<&Libelles>) -> Vec<Choix> {
    let libelle = |code: &str| match libelles.and_then(|l| l.de(code)) {
        Some(l) => l.to_string(),
        None => code.to_string(),
    };
    let vide = match libelles.and_then(|l| l.de("")) {
        Some(l) => l.to_string(),
        None => A_CHOISIR.to_string(),
    };
    let tete = (!choix.iter().any(String::is_empty)).then(|| Choix::de("", &vide));
    tete.into_iter().chain(choix.iter().map(|code| Choix::de(code, if code.is_empty() { vide.clone() } else { libelle(code) }))).collect()
}

/// CE QUE LA FICHE D'UN SALARIE LIT AILLEURS, lu une fois par reponse (la fiche rendue, ou toutes les lignes de
/// « Pour démarrer ») : les pays de naissance (la table « Pays » de la DSN), les pays de nationalite (le COG de l'INSEE)
/// et les metiers qu'une fiche choisit (`metiers::metiers_d_une_fiche`), pour nommer ce qui y est choisi (leurs choix se
/// lisent par la route `liste`, quand on ouvre la case), et ce que la fiche de l'employeur dit de la deduction
/// forfaitaire specifique (sa phrase, quand la compagnie l'exerce).
pub(crate) struct ListesDuSalarie {
    pays_naissance: Vec<Choix>,
    pays: Vec<Choix>,
    metiers: Vec<Choix>,
    deduction_forfaitaire: Option<String>,
}

/// LES PAYS DE NAISSANCE, la table « Pays » de la DSN (`liste::ListeLongue::PaysDeNaissance`).
pub(crate) fn pays_de_naissance() -> R<Vec<Choix>> {
    Ok(socle::pays::servir_naissance()?.into_iter().map(|p| Choix::de(&p.code, &p.nom)).collect())
}

/// LES COMMUNES DU CODE POSTAL `code_postal`, la base officielle de La Poste (`droit::communes`,
/// `liste::ListeLongue::Communes`) : chacune son acheminement, ce que l'adresse ecrit, et ce que la liste en montre
/// (`CommuneDeLaPoste::libelle`).
pub(crate) fn communes_du_code_postal(code_postal: &str) -> R<Vec<Choix>> {
    Ok(droit::communes::du_code_postal(code_postal)?.into_iter().map(|c| Choix::de(&c.acheminement, c.libelle())).collect())
}

/// LA COMMUNE D'UNE ADRESSE SE CHOISIT PARMI CELLES DE SON CODE POSTAL (`communes_du_code_postal`) : quand La Poste le
/// connait, la case est la liste de ses communes. Un nom ecrit autrement (« Marseille », « Saint-Éloi », une fiche d'avant
/// la liste) qui est l'une d'elles (`droit::communes::du_nom`) se montre tel que La Poste l'ecrit, et « Enregistrer »
/// l'ecrit ainsi ; un nom qui n'en est aucune se garde, et se dit tel. Un code postal qu'elle n'a pas (un CEDEX) laisse la
/// commune s'ecrire.
fn commune_a_la_liste(case: &mut CaseDeLaFiche, code_postal: Option<&str>) -> R<()> {
    let Some(cp) = code_postal else { return Ok(()) };
    let choix = communes_du_code_postal(cp)?;
    if choix.is_empty() {
        return Ok(());
    }
    case.forme = Forme::ChoixRendu;
    if let Some(MotEcrit::Mot(ecrit)) = case.valeur.as_ref().map(ValeurDeCase::ecrite) {
        if !choix.iter().any(|c| c.code() == ecrit.as_str()) {
            if let Some(c) = droit::communes::du_nom(cp, &ecrit)? {
                case.valeur = Some(ValeurDeCase::texte(c.acheminement));
            }
        }
    }
    let cp: String = cp.chars().filter(|c| !c.is_whitespace()).collect();
    a_la_liste(case, ListeLongue::Communes { code_postal: cp }, &choix, &|nom: &str| Ok(format!("{} — hors de la liste de La Poste", nom)))
}

/// LA SEULE COMMUNE DU CODE POSTAL `code_postal` qu'on vient de taper (`changees` le nomme ; `None` : a l'ouverture, rien),
/// quand la commune ecrite n'est pas la sienne : la route propose son acheminement, et « Enregistrer » l'ecrit.
pub(super) fn proposer_la_commune(code_postal: Option<&str>, commune: &mut Option<String>, changees: Option<&[CaseDeFiche]>, case_du_code: CaseDeFiche) -> R<bool> {
    let (Some(cp), Some(l)) = (code_postal, changees) else { return Ok(false) };
    if !l.contains(&case_du_code) {
        return Ok(false);
    }
    let communes = droit::communes::du_code_postal(cp)?;
    let [seule] = communes.as_slice() else { return Ok(false) };
    // Le meme nom, ecrit autrement, n'est pas une commune qui change.
    if commune.as_deref().is_some_and(|c| droit::communes::meme_nom(c, &seule.acheminement) || droit::communes::meme_nom(c, &seule.nom)) {
        return Ok(false);
    }
    *commune = Some(seule.acheminement.clone());
    Ok(true)
}

/// LES PAYS DE NATIONALITE, le COG de l'INSEE (`liste::ListeLongue::PaysDeNationalite`).
pub(crate) fn pays_de_nationalite() -> R<Vec<Choix>> {
    Ok(droit::nationalite::servir()?.into_iter().map(|p| Choix::de(&p.code, &p.nom)).collect())
}

/// LES METIERS QU'UNE FICHE DE SALARIE CHOISIT (`metiers::metiers_d_une_fiche`), sous leur famille, « (cadre) » a ceux qui
/// le sont de base (`liste::ListeLongue::MetiersDUneFiche`).
pub(crate) fn metiers_d_une_fiche(ctx: &Contexte) -> R<Vec<Choix>> {
    Ok(crate::metiers::metiers_d_une_fiche(&crate::metiers::metiers(ctx)?)
        .into_iter()
        .map(|m| Choix::de(&m.code, format!("{}{}", m.libelle, if m.cadre_par_defaut { " (cadre)" } else { "" })).sous(Some(m.famille.to_string())))
        .collect())
}

/// LA COMPLEMENTAIRE SANTE D'UN SALARIE AU MOIS, telle que la fiche la fait dire : la convention ne la fait pas choisir
/// sur la fiche (d'ou elle vient : `bareme::sante_hors_fiche`), le bareme du jour ne se compose pas (ce qui manque), ou
/// les niveaux de garantie du bareme, ou l'on choisit. Elle ne se lit que quand sa case s'ouvre : elle compose le bareme
/// du jour.
enum SanteDuSalarie {
    HorsFiche(String),
    PourPayer(String),
    Niveaux(Vec<Choix>),
}

impl SanteDuSalarie {
    fn lire(ctx: &Contexte) -> R<SanteDuSalarie> {
        Ok(match droit::bareme::sante_hors_fiche(&ctx.entreprise)? {
            Some(d) => SanteDuSalarie::HorsFiche(d),
            None => match crate::ouverture::niveaux_sante(ctx)? {
                Ok(niveaux) => SanteDuSalarie::Niveaux(std::iter::once(Choix::de("", "— pas encore dite —")).chain(niveaux.iter().map(|n| Choix::de(&n.niveau, &n.libelle))).collect()),
                Err(manque) => SanteDuSalarie::PourPayer(manque),
            },
        })
    }
}

/// Ce que dit une case que le moteur remplit depuis le numero de securite sociale, tant qu'elle est vide.
const LU_DANS_LE_NIR: &str = "Rempli pour vous — lu dans le numéro de sécurité sociale.";

/// Ce que dit le pays de naissance d'une personne que le numero de securite sociale dit nee en metropole.
const NE_EN_METROPOLE: &str = "Le numéro de sécurité sociale dit une naissance en France métropolitaine.";

/// LE NUMERO DE SECURITE SOCIALE DE `s` DIT-IL UNE NAISSANCE EN FRANCE METROPOLITAINE ? Son lieu de naissance (6e et 7e
/// caracteres, `champs::departement_du_nir`) est, pour une personne nee en metropole, le departement du code officiel
/// geographique, 2A et 2B pour la Corse depuis 1976 ; trois chiffres en 97 pour les DOM ; 99 a l'etranger
/// (`atelier/reference/sources/insee-nir-siret/insee-schema-nir-20261028.txt`, l. 125). Le departement de naissance de
/// la DSN admet 20 avant 1976, 98 pour les TOM, 96 avant 1968 seulement
/// (`atelier/reference/norme-dsn/texte-2027/bloc-S21.G00.30.txt`, S21.G00.30.014). Les departements de metropole du COG
/// sont 01 a 19, 2A, 2B, 21 a 95 (`atelier/reference/sources/insee-cog-2015-departements.zip`). Oui donc pour 01 a 90,
/// 2A, 2B, et 20 (la Corse d'avant 1976) ; pour 91 a 95, seulement d'une personne nee a partir de 1968, la date de
/// naissance de la fiche le disant (la DSN date de 1968 le changement de 96) ; non pour 96, 97, 98, 99. La table « Pays » de la DSN a ses propres codes pour les DOM et
/// les TOM (`logiciel/donnees/pays-dsn-base.json`) : un 97 ou un 98 ne dit donc pas FR.
fn ne_en_metropole(s: &droit::fiche::ChampsSalarie) -> bool {
    let Some(dep) = s.nir.dite().and_then(|n| champs::departement_du_nir(n.as_ref())) else { return false };
    match dep.as_str() {
        "2A" | "2B" => true,
        d => match d.parse::<u8>() {
            Ok(1..=90) => true,
            Ok(91..=95) => s.date_naissance.dite().is_some_and(|j| socle::mois::Annee::du_jour(j) >= socle::annee!("1968")),
            _ => false,
        },
    }
}

/// LA CASE `case` SE CHOISIT DANS LA LISTE LONGUE `liste` (`choix` : ses choix, pour nommer ce qui est choisi) : elle ne
/// porte que ce qui y est choisi, et ses choix se lisent par la route `liste` quand on l'ouvre. Vide, elle dit « à
/// choisir », ou ce que la liste dit de son vide. UNE VALEUR QUE LA LISTE N'OFFRE PAS (une fiche d'avant la liste, une
/// piece reprise) se garde, nommee par `hors_liste`.
fn a_la_liste(case: &mut CaseDeLaFiche, liste: ListeLongue, choix: &[Choix], hors_liste: &dyn Fn(&str) -> R<String>) -> R<()> {
    let choisi = match case.valeur.as_ref().map(ValeurDeCase::ecrite) {
        Some(MotEcrit::Mot(code)) => match choix.iter().find(|x| x.code() == code.as_str()) {
            Some(c) => c.clone(),
            None => Choix::de(&code, hors_liste(&code)?),
        },
        _ => match choix.iter().find(|x| x.code().is_empty()) {
            Some(vide) => vide.clone(),
            None => Choix::de("", A_CHOISIR),
        },
    };
    case.choix = Some(ChoixDeLaCase::ALaListe(CaseALaListe { liste, choisi: Some(choisi) }));
    Ok(())
}

/// Un pays que la liste n'offre pas, nomme par son code.
fn pays_hors_liste(code: &str) -> R<String> {
    Ok(format!("{} — inconnu de la liste", code))
}

/// CE QUE LA ROUTE PROPOSE DANS LA FICHE D'UN SALARIE `plate` (`SorteDeFiche::proposer`) : France dans un pays de
/// naissance vide quand le numero de securite sociale dit une naissance en metropole (`ne_en_metropole`), « FR » de la
/// table « Pays » de la DSN, a l'ouverture de la fiche et quand on vient de taper le numero (`changees` le nomme) : un
/// pays qu'on vide ensuite reste vide. Et France dans la nationalite, a l'ouverture, d'une fiche qui ne dit que la
/// nationalite DSN francaise (01), sans pays : la France est le seul pays qui se declare 01 (`droit::nationalite`).
/// Et la commune de naissance vide, que le numero dit (`commune_de_naissance_du_nir`), a l'ouverture et quand on vient
/// de taper le numero ou la date de naissance. Rien ne l'ecrit d'autre que « Enregistrer ».
pub(super) fn proposer_au_salarie(plate: &mut droit::fiche::ChampsSalarie, changees: Option<&[CaseDeFiche]>) -> R<Vec<CaseDeFiche>> {
    use droit::fiche::CaseSalarie as S;
    let mut proposees = Vec::new();
    let a_l_instant = changees.is_none_or(|l| l.contains(&S::Nir.into()));
    if a_l_instant && plate.pays_naissance.is_none() && ne_en_metropole(plate) {
        plate.pays_naissance = Some(socle::pays::CodePays::france());
        proposees.push(S::PaysNaissance.into());
    }
    let francaise_sans_pays = plate.code_nationalite_dsn == Some(droit::fiche::CodeNationalite::Francaise)
        && plate.pays_nationalite.is_none()
        && plate.pays_nationalite_hors_liste.remplie().is_none();
    if changees.is_none() && francaise_sans_pays {
        plate.pays_nationalite = Some(socle::pays::CodePays::france());
        proposees.push(S::PaysNationalite.into());
    }
    let cp = plate.code_postal.clone();
    if proposer_la_commune(cp.as_ref().map(|c| c.as_ref()), &mut plate.commune_affichage, changees, S::CodePostal.into())? {
        proposees.push(S::CommuneAffichage.into());
    }
    // La commune de naissance vide, a l'ouverture et quand on vient de taper le numero ou la date de naissance.
    let nir_ou_date = changees.is_none_or(|l| l.contains(&S::Nir.into()) || l.contains(&S::DateNaissance.into()));
    if nir_ou_date && plate.lieu_naissance_affichage.remplie().is_none() {
        if let Some(nom) = commune_de_naissance_du_nir(plate)? {
            plate.lieu_naissance_affichage = Some(nom);
            proposees.push(S::LieuNaissanceAffichage.into());
        }
    }
    Ok(proposees)
}

/// LA COMMUNE DE NAISSANCE QUE LE NUMERO DE SECURITE SOCIALE DE `s` DIT : le code de ses caracteres 6 a 10
/// (`champs::commune_du_nir`), nomme comme la commune s'appelait le jour de la naissance (la DSN l'attend « tel
/// qu'enregistré à l'état civil » : `droit::communes_de_naissance`). Sans date de naissance, le seul nom que le code a
/// porte depuis 1943. Aucune : le numero ne se lit pas, la personne est nee a l'etranger (le code est celui d'un pays),
/// ou la table ne tranche pas.
fn commune_de_naissance_du_nir(s: &droit::fiche::ChampsSalarie) -> R<Option<String>> {
    let Some(code) = s.nir.dite().and_then(|n| champs::commune_du_nir(n.as_ref())) else { return Ok(None) };
    match s.date_naissance.dite() {
        Some(jour) => droit::communes_de_naissance::au_jour(&code, jour),
        None => droit::communes_de_naissance::seul_nom(&code),
    }
}

impl ListesDuSalarie {
    fn lire(ctx: &Contexte) -> R<ListesDuSalarie> {
        Ok(ListesDuSalarie {
            pays_naissance: pays_de_naissance()?,
            pays: pays_de_nationalite()?,
            metiers: metiers_d_une_fiche(ctx)?,
            deduction_forfaitaire: crate::ouverture::deduction_forfaitaire_dite(ctx)?,
        })
    }
}

/// CE QUE LE MOTEUR SAIT DE PLUS SUR UNE CASE DE LA FICHE D'UN SALARIE `s` (telle qu'on la saisit), qu'il rend avec elle ;
/// faux : il ne l'ouvre pas. Les pays se choisissent dans leurs listes ; le departement de naissance qu'une case vide
/// prend du numero de securite sociale (le moteur l'ecrit a l'enregistrement, `SorteDeFiche::deriver`) ; sous le pays de
/// naissance, ce que le numero dit d'une naissance en metropole (la route y propose France : `proposer_au_salarie`) ; la
/// nationalite DSN ne s'ouvre que pour un pays absent de la liste ; le metier se choisit dans les metiers d'une fiche et renvoie a l'onglet ou l'on en ajoute ; la complementaire
/// sante dit ses niveaux, ou pourquoi elle ne se choisit pas ici (ses cases ne s'ouvrent pas, sa valeur se garde) ; la
/// deduction forfaitaire dit ce qu'en dit la fiche de l'employeur, et y renvoie.
fn completer_le_salarie(ctx: &Contexte, de_quoi: &CeQuiCompleteUnSalarie<'_>, case: &mut CaseDeLaFiche) -> R<bool> {
    let CeQuiCompleteUnSalarie { fiche: s, listes, sante, naissance_proposee, qui } = de_quoi;
    use droit::fiche::CaseSalarie as S;
    let est = |k: S| case.cle == CaseDeFiche::from(k);
    let du_nir = s.nir.dite().and_then(|n| champs::departement_du_nir(n.as_ref()));
    let vide = case.valeur.is_none();
    if est(S::CommuneAffichage) {
        commune_a_la_liste(case, s.code_postal.portee().map(|c| c.as_ref()))?;
    } else if est(S::PaysNaissance) {
        case.forme = Forme::ChoixRendu;
        a_la_liste(case, ListeLongue::PaysDeNaissance, &listes.pays_naissance, &pays_hors_liste)?;
        if ne_en_metropole(s) {
            case.dit.push(NE_EN_METROPOLE.to_string());
        }
    } else if est(S::LieuNaissanceAffichage) {
        if *naissance_proposee {
            case.dit.push(LU_DANS_LE_NIR.to_string());
        }
    } else if est(S::DepartementNaissance) {
        if let (true, Some(dep)) = (vide, du_nir) {
            case.prerempli = Some(ValeurDeCase::texte(dep));
            case.dit.push(LU_DANS_LE_NIR.to_string());
        }
    } else if est(S::PaysNationalite) {
        case.forme = Forme::ChoixRendu;
        a_la_liste(case, ListeLongue::PaysDeNationalite, &listes.pays, &pays_hors_liste)?;
    } else if est(S::CodeNationaliteDsn) {
        // Elle ne se choisit que pour un pays absent de la liste ; sinon elle se deduit du pays, ou se lit telle qu'une
        // fiche plus ancienne l'ecrit (`droit::nationalite`).
        return Ok(s.pays_nationalite.is_none() && s.pays_nationalite_hors_liste.remplie().is_some());
    } else if est(S::CodeEmploiFt) {
        // Un code que la liste n'offre pas (le metier d'une autre convention) se garde, nomme par son metier.
        let hors_liste = |code: &str| -> R<String> {
            let emploi = match s.code_emploi_ft.as_ref() {
                Some(c) => droit::emplois::CodeEmploi::du_code_declare(c)?,
                None => None,
            };
            Ok(match emploi {
                Some(emploi) => emploi.metier(&ctx.lu)?.libelle().to_string(),
                None => code.to_string(),
            })
        };
        case.forme = Forme::ChoixRendu;
        a_la_liste(case, ListeLongue::MetiersDUneFiche, &listes.metiers, &hors_liste)?;
        case.renvoi = Some(RenvoiDeLaFiche::Metiers { libelle: "Ajouter un métier" });
    } else if case.cle == CaseDeFiche::from(droit::fiche::CasePieceSalarie::CongesReprise) {
        // Le salaire du mois, vide, est celui du dernier mois repris avant la date que la reprise dit.
        if let (Some(qui), Some(p)) = (qui, case.parties.iter_mut().flatten().find(|p| p.cle == "salaire_du_mois")) {
            let au_mois = engagement::permanents::cle_du_salarie(ctx, qui)?;
            if let Some(date) = au_mois.and_then(|a| s.permanent.ouvrir(&a).conges_reprise.dite().and_then(|r| r.date.dite()).copied()) {
                let salaire = socle::echec::de_cote(engagement::conges::salaire_a_la_reprise(ctx, qui, &date))?.flatten();
                p.prerempli = ValeurDeCase::de(&socle::ecriture::CaseEcrite(&salaire));
            }
        }
    } else if case.cle == CaseDeFiche::from(droit::fiche::CasePieceSalarie::SanteSvp) {
        match sante {
            None => {}
            Some(SanteDuSalarie::Niveaux(niveaux)) => {
                if let Some(p) = case.parties.iter_mut().flatten().find(|p| p.cle == "niveau") {
                    p.choix = Some(ChoixDeLaCase::Liste(niveaux.clone()));
                }
                case.dit.push("Obligatoire pour un salarié au mois, et la paie la demande. Elle se lit sur son bulletin d'adhésion.".to_string());
                case.lire.extend(droit::avis::Selon::from(&droit::avis::textes()?.sante_obligatoire).liens());
            }
            Some(SanteDuSalarie::HorsFiche(dit) | SanteDuSalarie::PourPayer(dit)) => {
                // Rien a y choisir ici : la valeur de la fiche se lit et se garde telle quelle.
                case.forme = Forme::Objet;
                case.parties = None;
                case.dit.push(dit.clone());
            }
        }
    } else if est(S::PuissanceVehicule) {
        // LA PUISSANCE DU VEHICULE se choisit parmi celles de son vehicule (`droit::kilometrique::puissances_de`) ; avant
        // qu'un vehicule soit choisi, et pour un cyclomoteur, qui n'en a pas, la case ne s'ouvre pas.
        let Some(vehicule) = s.vehicule_personnel else { return Ok(false) };
        let siennes = droit::kilometrique::puissances_de(vehicule);
        if siennes.is_empty() {
            return Ok(false);
        }
        if let Some(ChoixDeLaCase::Liste(choix)) = case.choix.as_mut() {
            choix.retain(|c| c.code().is_empty() || siennes.iter().any(|p| p.as_str() == c.code()));
        }
    } else if est(S::DeductionForfaitaire) {
        case.dit.extend(listes.deduction_forfaitaire.clone());
        case.renvoi = Some(RenvoiDeLaFiche::Case { libelle: "Fiche de l'employeur", fiche: NomDeFiche::Entreprise, case: CaseEntreprise::DeductionForfaitaireOption.into() });
    }
    Ok(true)
}

/// CE QUE LA ROUTE RECRIT DE LA SAISIE D'UN SALARIE (`fiche`, a chaque relecture), posee sur `plate` ; les cases recrites.
/// LE METIER QU'ON VIENT DE CHOISIR (le code
/// de la nomenclature est dans `changees`) remplit les cases que le metier decide (`emplois::ChampsDuMetier::CASES`) :
/// l'intitule de l'emploi, le PCS-ESE, le statut et les classements, comme sur la carte (`emplois::resoudre`, le cadre
/// du metier dans la convention de la compagnie), au feminin pour une salariee ; une case changee apres lui dans la meme
/// saisie garde ce qu'on y a tape, et une case que le metier ne dit pas (pas de PCS-ESE, pas de classement) se vide :
/// vide, la DSN lit le metier du catalogue, ou refuse en le nommant. Sans metier choisi a l'instant, ces cases gardent ce qu'elles disent. Un metier que le moteur ne resout pas le
/// dit sur sa case.
pub(super) fn reprendre_le_salarie(
    ctx: &Contexte,
    changees: &[CaseDeFiche],
    plate: &mut droit::fiche::ChampsSalarie,
    fautes: &mut Vec<FauteDeCase>,
) -> R<Vec<CaseDeFiche>> {
    use droit::fiche::CaseSalarie as S;
    let mut reecrites: Vec<CaseDeFiche> = Vec::new();
    let Some(rang) = changees.iter().rposition(|k| *k == CaseDeFiche::from(S::CodeEmploiFt)) else { return Ok(reecrites) };
    let tapees_apres = &changees[rang + 1..];
    let Some(code) = plate.code_emploi_ft.clone() else { return Ok(reecrites) };
    let Some(emploi) = droit::emplois::CodeEmploi::du_code_declare(&code)? else { return Ok(reecrites) };
    let feminin = declarations::ntt::sexe_de(plate.nir.dite().and_then(|n| droit::fiche::Sexe::du_nir(n.as_ref())), plate.sexe.code()) == Some("2");
    let m = match droit::emplois::resoudre(&emploi.metier(&ctx.lu)?, None, feminin, ctx.entreprise.idcc.dite(), None) {
        Ok(m) => m,
        Err(e) => {
            fautes.push(FauteDeCase { case: S::CodeEmploiFt.into(), chemin: None, phrase: e.phrase, tapee: None });
            return Ok(reecrites);
        }
    };
    macro_rules! remplir {
        ($champ:ident, $k:expr, $v:expr) => {
            let k: CaseDeFiche = $k.into();
            let v = $v;
            if !tapees_apres.contains(&k) && plate.$champ != v {
                plate.$champ = v;
                reecrites.push(k);
            }
        };
    }
    remplir!(emploi_affichage, S::EmploiAffichage, Some(m.emploi_affichage));
    remplir!(pcs_ese, S::PcsEse, m.pcs_ese);
    remplir!(statut, S::Statut, Some(m.statut));
    remplir!(statut_conventionnel, S::StatutConventionnel, m.statut_conventionnel);
    remplir!(statut_categoriel_rc, S::StatutCategorielRc, Some(m.statut_categoriel_rc));
    Ok(reecrites)
}

/// CE QUE LE MOTEUR SAIT DE PLUS SUR UNE CASE DE LA FICHE ENTREPRISE `e` (telle qu'on la saisit), qu'il rend avec elle :
/// les conventions qu'il sait servir (l'IDCC se choisit dans leur liste) ; les organismes Urssaf (le code se choisit, et
/// le vide dit celui que le code postal tape donne) ; sous le taux AT/MP et dans son « i », ce que `atmp::dit_de_la_case` dit, et la date qu'une ligne
/// neuve propose ; sous un service de sante au travail sorti de la liste de l'Urssaf, qu'il faut le changer
/// (`droit::spst::a_changer`) ; sous un code APE de l'ancienne nomenclature, ce qu'il faut en faire et la page de l'INSEE ou lire le
/// nouveau (`droit::naf::a_changer`) ; pour la taxe sur les salaires, les questions que sa conclusion ouvre,
/// l'aide et les reponses de la franchise chiffrees au bareme de l'annee, et ce qui en decoule (`fiches::regime_de_la_taxe`, CGI art. 231, 1) ; les
/// deux modeles du bulletin, chacun avec son bulletin d'exemple, et sans choix ecrit celui que le moteur
/// applique.
fn completer_l_entreprise(ctx: &Contexte, e: &ChampsEntreprise, case: &mut CaseDeLaFiche) -> R<()> {
    let est = |k: CaseEntreprise| case.cle == CaseDeFiche::from(k);
    if est(CaseEntreprise::CommuneAffichage) {
        commune_a_la_liste(case, e.code_postal.portee().map(|c| c.as_ref()))?;
    } else if est(CaseEntreprise::Idcc) {
        case.forme = Forme::ChoixRendu;
        let servies = ctx.conventions_servies()?;
        let liste = servies.into_iter().map(|(idcc, c)| {
            Choix::de(&idcc, format!("IDCC {} — {}", idcc, c.libelle))
        });
        case.choix = Some(ChoixDeLaCase::Liste(std::iter::once(Choix::de("", A_CHOISIR)).chain(liste).collect()));
    } else if est(CaseEntreprise::CodeUrssaf) {
        case.forme = Forme::ChoixRendu;
        let urssaf = droit::urssaf::base()?;
        let deduit = e.code_postal.portee().and_then(|cp| urssaf.du_code_postal(cp));
        let vide = match deduit.as_ref().and_then(|d| urssaf.organismes.iter().find(|o| o.code == *d)) {
            Some(o) => format!("— selon le code postal : {} — {} —", o.code, o.nom),
            None => "— code postal : aucun organisme ne s'en déduit —".to_string(),
        };
        let liste = urssaf.organismes.iter().map(|o| Choix::de(&o.code, format!("{} — {}", o.code, o.nom)));
        case.choix = Some(ChoixDeLaCase::Liste(std::iter::once(Choix::de("", vide)).chain(liste).collect()));
    } else if est(CaseEntreprise::TauxAtmp) {
        let d = crate::atmp::dit_de_la_case(ctx)?;
        case.dit = d.dit;
        if let Some(p) = case.parties.iter_mut().flatten().find(|p| p.cle == DATE_D_UNE_VALEUR_DATEE) {
            p.prerempli = ValeurDeCase::de(&d.propose_depuis);
        }
    } else if est(CaseEntreprise::MedecineTravail) {
        if let Some(dit) = e.medecine_travail.portee().map(droit::spst::a_changer).transpose()?.flatten() {
            case.dit.push(dit);
            case.lire.push(droit::source::TexteALire::page(droit::spst::PAGE_LIBELLE, &droit::spst::PAGE));
        }
    } else if est(CaseEntreprise::Naf) {
        // Le code que la fiche portera en dernier, une valeur a venir comprise : un code NAF 2025 deja saisi pour plus
        // tard ne se signale plus.
        let dernier = ctx.entreprise_brute().naf.iter().flatten().filter(|d| !d.est_illisible()).max_by_key(|d| d.depuis).and_then(|d| d.valeur.as_ref());
        if let Some(dit) = dernier.map(|c| droit::naf::a_changer(c, &ctx.aujourdhui)).transpose()?.flatten() {
            case.dit.push(dit);
            case.lire.push(droit::source::TexteALire::page(droit::naf::SIRENE_LIBELLE, &droit::naf::SIRENE));
        }
    } else if est(CaseEntreprise::TaxeSurLesSalaires) {
        let (q, r) = super::regime_de_la_taxe(ctx, e, ctx.aujourdhui.annee())?;
        use documents::taxe_sur_les_salaires::CaseDeLaTaxe;
        let nom = |c: CaseDeLaTaxe| droit::fiche::NomDeCase::from(c).nom();
        for p in case.parties.iter_mut().flatten() {
            p.ouverte = r.champs.iter().any(|&c| nom(c) == p.cle);
            // Assujettie, la compagnie dit la part de ses recettes soumise a la TVA : le choix ouvre sa case, la ou
            // on la saisit (la fiche, la boite « Remplir »), avant que rien ne soit ecrit ; exoneree, il la ferme.
            if p.cle == nom(CaseDeLaTaxe::Tva) {
                if let Some(ChoixDeLaCase::Liste(choix)) = p.choix.as_mut() {
                    let assujettie = droit::fiche::Tva::Assujettie.as_str();
                    for c in choix.iter_mut().filter(|c| c.code() == assujettie) {
                        *c = c.clone().ouvrant(vec![nom(CaseDeLaTaxe::PartTva)]);
                    }
                }
            }
            if p.cle == nom(CaseDeLaTaxe::SousFranchise) {
                p.choix = Some(ChoixDeLaCase::Liste(vec![Choix::de("true", &q.sous), Choix::de("false", &q.dessus)]));
                if let Some(survol) = &q.survol {
                    p.aide = Some(survol.clone());
                }
            }
        }
        case.dit = std::iter::once(r.consequence.texte()).chain(r.consequence.detail().lines()).map(str::to_string).collect();
        case.lire = r.consequence.liens().to_vec();
    } else if est(CaseEntreprise::AnnexeConvention) {
        // LES ANNEXES DE SA CONVENTION, et elles seules : celles que sa table des minima porte (les six de la 3090, les six
        // de la 3252), l'annexe deja ecrite restant offerte telle qu'elle est.
        let siennes = droit::minima::table()?.annexes_de(e.idcc.dite());
        let ecrite = e.annexe_convention.dite().copied();
        if let Some(ChoixDeLaCase::Liste(choix)) = case.choix.as_mut() {
            choix.retain(|c| c.code().is_empty() || siennes.iter().chain(ecrite.as_ref()).any(|a| a.as_str() == c.code()));
        }
    } else if est(CaseEntreprise::ModeleBulletin) {
        // Les deux modeles, chacun avec son bulletin d'exemple ; sans choix ecrit, celui que le moteur applique
        // (`documents::bulletin::modele_de_la_compagnie`) se montre choisi, et rien ne s'ecrit tant qu'on n'en change pas.
        case.choix = Some(ChoixDeLaCase::Liste(
            droit::fiche::ModeleBulletin::TOUS
                .iter()
                .map(|m| Choix::de(m, m.nom()).montre_par(DocumentMontre::du_modele(*m)))
                .collect(),
        ));
        if e.modele_bulletin.dite().is_none() {
            case.prerempli = Some(ValeurDeCase::texte(documents::bulletin::modele_de_la_compagnie(e).to_string()));
        }
    } else if est(CaseEntreprise::PagesDuContrat) && e.pages_du_contrat.dite().is_none() {
        case.prerempli = Some(ValeurDeCase::texte(documents::contrat::pages_du_contrat(e).to_string()));
    } else if est(CaseEntreprise::HeureEmbauche) && e.heure_embauche.dite().is_none() {
        case.prerempli = Some(ValeurDeCase::texte(declarations::dpae::heure_d_embauche(e).to_string()));
    }
    Ok(())
}

/// La partie qui date une valeur faite de cases (le taux AT/MP : `depuis`) : la ligne de son historique la dit deja (« du
/// 01/01/2025 au 31/12/2025 »), ses mots la taisent.
const DATE_D_UNE_VALEUR_DATEE: &str = "depuis";

/// L'HISTORIQUE DE LA FICHE `cle` a `jour` : chaque case datee qui a plus d'une valeur (`ouverture::temps_de`), nommee par
/// son libelle, chaque valeur en mots (`en_mots`).
fn historique<F: SorteDeFiche>(ctx: &Contexte, cle: Option<&F::Cle>, table: &[Champ], jour: &socle::date::Jour) -> R<Vec<HistoireDUneCase>> {
    let mut out = Vec::new();
    for t in crate::ouverture::temps_de(F::brute(ctx, cle), jour)? {
        let CaseDatee::Case(k) = t.champ else { continue };
        let champ = table.iter().find(|c| c.cle == k);
        let libelle = match champ {
            Some(c) => c.libelle.clone(),
            None => k.to_string(),
        };
        // Une grandeur s'y dit comme la case la rend, a la francaise.
        let francaise = match champ {
            Some(c) => Some(ALaFrancaise::de(c, sorte_de_la_case(c)?)?),
            None => None,
        };
        out.push(HistoireDUneCase { libelle, temps: t.dits(&|v| Some(en_mots(champ, francaise.as_ref(), v, &[DATE_D_UNE_VALEUR_DATEE]))) });
    }
    Ok(out)
}

/// UNE VALEUR DE LA CASE `champ` DANS UNE PHRASE (`ecriture::avertissement_en_phrases`) : en mots, comme son historique
/// la dit (`en_mots`), entre guillemets ; vide, « vide ».
pub(super) fn valeur_dite(champ: &Champ, v: Option<ValeurDeCase>) -> R<String> {
    if v.is_none() {
        return Ok("vide".to_string());
    }
    let francaise = ALaFrancaise::de(champ, sorte_de_la_case(champ)?)?;
    Ok(format!("« {} »", en_mots(Some(champ), Some(&francaise), v, &[])))
}

/// LA VALEUR `v` DE LA CASE `champ` (aucune : une case hors de la table), en mots (`en_mots`) ; vide, aucune.
pub(crate) fn valeur_en_mots(champ: Option<&Champ>, v: Option<ValeurDeCase>) -> R<Option<String>> {
    if v.is_none() {
        return Ok(None);
    }
    let francaise = match champ {
        Some(c) => Some(ALaFrancaise::de(c, sorte_de_la_case(c)?)?),
        None => None,
    };
    Ok(Some(en_mots(champ, francaise.as_ref(), v, &[])))
}

/// UNE VALEUR D'UNE CASE, EN MOTS : le libelle d'une valeur d'une liste de choix, « oui » ou « non » d'une case a
/// cocher, une grandeur a la francaise (`francaise`), le texte tel qu'il s'ecrit (`ValeurDeCase::en_mots`) ; une case
/// vide, un tiret.
fn en_mots(champ: Option<&Champ>, francaise: Option<&ALaFrancaise>, v: Option<ValeurDeCase>, taire: &[&str]) -> String {
    let Some(v) = v else { return "—".to_string() };
    let v = match francaise {
        Some(f) => f.dire(v),
        None => v,
    };
    if let (Some(libelles), MotEcrit::Mot(code)) = (champ.and_then(|c| c.libelles.as_ref()), v.ecrite()) {
        if let Some(l) = libelles.de(&code) {
            return l.to_string();
        }
    }
    // Une case faite de cases se dit par les libelles de celles que la fiche montre, jamais par leurs cles ; celles
    // qu'elle ne montre pas (la provenance d'un taux) ne se disent pas.
    if let (Some(cases), Some(valeurs)) = (champ.and_then(|c| c.champs.as_ref()), v.cases()) {
        let mut dits = Vec::new();
        for c in cases.iter().filter(|c| c.ecran && !taire.contains(&c.cle.to_string().as_str())) {
            let cle = c.cle.to_string();
            let Some((_, Some(x))) = valeurs.iter().find(|(k, _)| *k == cle) else { continue };
            let mot = match (c.libelles.as_ref(), x.ecrite()) {
                (Some(libelles), MotEcrit::Mot(code)) => match libelles.de(&code) {
                    Some(l) => l.to_string(),
                    None => x.en_mots(),
                },
                _ => x.en_mots(),
            };
            // L'unite que porte le libelle se dit avec le nombre : « Taux : 1,65 % ».
            dits.push(match c.libelle.strip_suffix(" (%)") {
                Some(nom) => format!("{} : {} %", nom, mot),
                None => format!("{} : {}", c.libelle, mot),
            });
        }
        return dits.join(" · ");
    }
    v.en_mots()
}
