//! L'ECRAN DES ORGANISMES ET DES CONTRATS DE LA DSN (Configuration › Organismes et contrats) : ses deux routes, qui
//! lisent et ecrivent par `compagnie::organismes`. La lecture rend l'ecran tel qu'on le saisit (`ecran::EcranRendu`) :
//! un contrat par case, ses parties que la compagnie saisit, et le geste qui l'enregistre.

use serde::Serialize;

use socle::date::Jour;
use socle::echec::R;
use socle::mois::Mois;
use compagnie::organismes::{enregistrer, lire, ChargeEnregistrer, Lus};
use droit::organismes::{CleDeContrat, IdentifiantDOrganisme};
use crate::enveloppe::{en_json, Charge, Dite, Phrase, Porte, Rendu};
use crate::ecran::{EcranRendu, EnregistrerLEcran, RangDeLEcran};
use crate::fiches::{CaseDeLaFiche, HistoireDUneCase, PartieDeLaFiche};
use crate::temps::TempsDeLaCase;
use crate::declaration::{charge, dit, ChampDuType, ChargeDuType};

use crate::catalogue::{Acte, Affiche, Fiche, Refus, ILLISIBLE, OPERATION};
use crate::catalogue::Route;
use crate::catalogue::{Ecran, Place};

/// Le champ de la charge d'`organismes-enregistrer` ou vont les cases de l'ecran, un contrat par cle.
const CONTRATS: &str = "contrats";

// La charge de `organismes-enregistrer`, champ par champ : sa structure est celle de `compagnie::organismes`
// (`ChargeEnregistrer`), d'une autre crate que `charge!`.
const CHARGE_ENREGISTRER: ChargeDuType = ChargeDuType {
    champs: &[
        ChampDuType::du_type::<_, Option<droit::organismes::Saisies>>(CONTRATS, dit("Contrats", "{clé du contrat: {libelle, organisme}}, ce qui est saisi ; un contrat nul ne dit rien")),
        ChampDuType::du_type::<_, Option<Mois>>("mois", dit("À partir de", "le mois à partir duquel ils valent, AAAA-MM ; le mois en cours sinon")),
    ],
};

/// Les parties d'un contrat que la compagnie saisit, et le bouton qui les enregistre.
const ORGANISME: Affiche = Affiche::new("Organisme");
const REFERENCE: Affiche = Affiche::new("Référence du contrat");
const ENREGISTRER: Affiche = Affiche::new("Enregistrer");

/// Les routes de ce module, et leurs fiches.
pub const ROUTES: &[Fiche] = &[
    Fiche {
        route: Route::OrganismesContrats,
        geste: "Rendre l'écran des contrats de la DSN (prévoyance, santé…) d'un mois.",
        charge: &ChargeOrganismes::CHARGE,
        exemple: r#"{"mois":"2026-11"}"#,
        rend: "mois, aide (les contrats de quel mois), encarts, rangs (les contrats dont les textes donnent tout : leur période, leurs bénéficiaires), cases (les autres, un par case, sa clé : ses parties à saisir, organisme et libelle ; dessous, sa période, ses bénéficiaires ; ses temps), historique (les valeurs datées de chaque contrat saisi), enregistrer, quand une partie au moins se saisit (la route, la charge, le champ où vont les cases : chacune sous sa clé)",
        refus: &[OPERATION, ILLISIBLE],
        acte: Acte::Lit,
        phrase: 0,
        // La porte de l'écran, sous « Avancé » de la barre.
        ecran: Ecran::RenduAvance(Place::Configuration(droit::page::PageDeLaConfiguration::Organismes)),
    },
    Fiche {
        route: Route::OrganismesEnregistrer,
        geste: "Écrire, à partir d'un mois, les contrats de la DSN que la compagnie dit.",
        charge: &CHARGE_ENREGISTRER,
        exemple: r#"{"mois":"2026-11","contrats":{"prevoyance_permanents":{"libelle":"PREVOYANCE","organisme":"P0983"},"sante_permanents":{"libelle":"SANTE","organisme":"P0983"}}}"#,
        rend: "ce que organismes-contrats rend",
        refus: &[Refus { classe: socle::echec::Classe::Refuse, corriger: "la référence du contrat que la phrase nomme ; rien n'est écrit" }, ILLISIBLE],
        acte: Acte::Ecrit,
        phrase: 0,
        ecran: Ecran::Geste(Place::Configuration(droit::page::PageDeLaConfiguration::Organismes)),
    },
];

charge! {
    /// La charge de `organismes-contrats` : le mois regarde (le mois en cours sans lui) ; celle que l'ecran rend pour
    /// l'enregistrer, le mois qu'il regarde.
    #[derive(Debug, Serialize)]
    pub(crate) struct ChargeOrganismes {
        #[serde(skip_serializing_if = "Option::is_none")]
        mois: Option<Mois> = dit("Mois", "le mois regardé, AAAA-MM ; le mois en cours sinon"),
    }
}

/// CE QUE RENDENT `organismes-contrats` ET `organismes-enregistrer` : la phrase, le mois regarde, et l'ecran tel qu'on le
/// saisit.
#[derive(Debug, Serialize)]
pub(crate) struct OrganismesDits {
    /// Ce qu'un geste vient de faire ; l'ecran qu'on lit n'en a pas.
    #[serde(skip_serializing_if = "Option::is_none")]
    phrase: Option<Phrase>,
    mois: Mois,
    #[serde(flatten)]
    ecran: EcranRendu<ChargeOrganismes, CleDeContrat>,
}

/// Ce que la compagnie a saisi d'un contrat, a une date : sa reference et son organisme (vide : non saisi, ou donne par
/// les textes).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub(crate) struct ContratSaisi {
    libelle: Option<String>,
    organisme: Option<IdentifiantDOrganisme>,
}

impl ContratSaisi {
    /// En mots, par les libelles des parties de l'ecran ; vide, un tiret.
    fn en_mots(v: Option<ContratSaisi>) -> String {
        let Some(v) = v else { return "—".to_string() };
        let mut dits = Vec::new();
        if let Some(l) = &v.libelle {
            dits.push(format!("{} : {}", REFERENCE.texte(), l));
        }
        if let Some(o) = &v.organisme {
            dits.push(format!("{} : {}", ORGANISME.texte(), o.as_str()));
        }
        if dits.is_empty() {
            return "—".to_string();
        }
        dits.join(" · ")
    }
}

/// LES TEMPS DE CHAQUE CONTRAT SAISI a la date du jour (`crate::temps::d_une_case`), par sa cle : la case datee
/// `adhesions_prevoyance` de `config/organismes.json`, lue contrat par contrat (sa valeur a chaque version, une fois tant
/// qu'elle ne change pas ; absent d'une version, il n'y est pas saisi).
fn temps_des_contrats(ctx: &droit::contexte::Contexte) -> R<Vec<TempsDeLaCase<ContratSaisi>>> {
    let fichier = mur::fichier_organismes(&ctx.racine)?;
    let mut par_cle: Vec<(CleDeContrat, Vec<droit::fiche::Datee<ContratSaisi>>)> = Vec::new();
    // Aucune adhesion saisie : aucun contrat.
    let versions = fichier.adhesions_prevoyance.as_deref().map(droit::fiche::valeurs_datees);
    for version in versions.into_iter().flatten() {
        for a in version.valeur.iter().flatten() {
            if !par_cle.iter().any(|(c, _)| *c == a.cle) {
                par_cle.push((a.cle.clone(), Vec::new()));
            }
        }
        for (cle, datees) in par_cle.iter_mut() {
            let valeur = version.valeur.iter().flatten().find(|a| a.cle == *cle).map(|a| ContratSaisi { libelle: Some(a.libelle.as_str().trim().to_string()), organisme: Some(a.delegataire.clone()) });
            if datees.last().is_some_and(|d| d.valeur == valeur) {
                continue;
            }
            datees.push(droit::fiche::Datee::dite(version.depuis, valeur, version.note.clone()));
        }
    }
    let mut out = Vec::new();
    for (cle, datees) in par_cle {
        out.extend(crate::temps::d_une_case(crate::temps::CaseDatee::Contrat(cle), &datees, &ctx.aujourdhui, |a, b| a == b)?);
    }
    Ok(out)
}

impl Dite for OrganismesDits {
    fn phrase(&self) -> Option<&Phrase> {
        self.phrase.as_ref()
    }
}

/// Une route de ce module.
pub fn route(porte: &Porte, charge: &Charge) -> R<Rendu> {
    let ctx = porte.ctx;
    match porte.route {
        Route::OrganismesContrats => {
            let c: ChargeOrganismes = charge.lire()?;
            let dits: OrganismesDits = dire(lire(ctx, c.mois)?, false, temps_des_contrats(ctx)?)?;
            en_json(dits)
        }
        // Les temps se lisent apres l'ecriture : ceux du contrat qui vient d'etre enregistre.
        Route::OrganismesEnregistrer => {
            let c: ChargeEnregistrer = charge.lire()?;
            let dits: OrganismesDits = dire(enregistrer(ctx, c)?, true, temps_des_contrats(ctx)?)?;
            en_json(dits)
        }
        autre => Err(crate::enveloppe::route_inconnue(autre.nom())),
    }
}

/// L'ecran des contrats tel qu'on le saisit : ce qu'un enregistrement vient de faire (`enregistre`), d'ou viennent les valeurs, les contrats de quel mois, ce qui manque ; un contrat
/// dont les textes donnent tout par rang, un autre par case, ses parties que la compagnie saisit, sa periode, ses beneficiaires,
/// ses temps ; l'historique de chaque contrat saisi ; et, quand une partie au moins se saisit, le geste qui enregistre, a
/// partir du mois regarde.
fn dire(lu: Lus, enregistre: bool, mut temps: Vec<TempsDeLaCase<ContratSaisi>>) -> R<OrganismesDits> {
    let n = lu.lignes.len();
    let reste = if lu.a_saisir { "il en reste à saisir" } else { "rien à saisir" };
    let phrase = enregistre.then(|| socle::phrase!("Enregistré. Contrats de la DSN : {} ; {}.", n, reste));
    let mois = lu.mois;
    let aide = Some(format!("Vos contrats de {}.", mois.libelle(socle::mois::Graphie::Accentuee)).into());
    let mut encarts = Vec::new();
    if lu.a_saisir {
        encarts.push(crate::Encart::de(socle::ecran::EtatDEcran::AFaire, "", "Une référence de contrat manque : la DSN refuse les salariés que ce contrat couvre tant qu'elle n'est pas enregistrée."));
    }
    let en_clair = |j: &Option<Jour>| -> Option<String> { j.map(|j| j.jj_mm_aaaa()) };
    let mut cases = Vec::new();
    let mut rangs = Vec::new();
    let mut historique = Vec::new();
    for ligne in lu.lignes {
        let mut dit = Vec::new();
        match (en_clair(&ligne.depuis), en_clair(&ligne.jusqu_a)) {
            (Some(de), Some(a)) => dit.push(format!("Du {} au {}.", de, a)),
            (Some(de), None) => dit.push(format!("Depuis le {}.", de)),
            (None, Some(a)) => dit.push(format!("Jusqu'au {}.", a)),
            (None, None) => {}
        }
        if let Some(note) = &ligne.note {
            dit.push(note.clone());
        }
        if let Some(demande) = &ligne.demande {
            dit.push(demande.clone());
        }
        dit.push(format!("Bénéficiaires : {}.", ligne.beneficiaires));
        // Ce que les textes donnent ne se saisit pas ; le reste est une partie a saisir.
        let mut parties = Vec::new();
        if !ligne.organisme_fixe {
            parties.push(PartieDeLaFiche::texte("organisme", ORGANISME, "De 5 à 9 caractères, sans espace : sur le certificat d'adhésion et la fiche de paramétrage DSN.".to_string(), Some("P0983".to_string())));
        }
        if !ligne.libelle_fixe {
            parties.push(PartieDeLaFiche::texte("libelle", REFERENCE, "De 1 à 30 caractères : sur la fiche de paramétrage DSN de l'organisme.".to_string(), None));
        }
        // La valeur de la case : ce qui se saisit, seul ; ce que les textes donnent ne repart pas.
        let saisi = ContratSaisi {
            libelle: if ligne.libelle_fixe { None } else { ligne.libelle.clone() },
            organisme: if ligne.organisme_fixe { None } else { ligne.organisme.clone() },
        };
        let valeur = socle::ecriture::ValeurDeCase::de(&saisi);
        let siens = temps.iter().position(|t| matches!(&t.champ, crate::temps::CaseDatee::Contrat(c) if *c == ligne.cle)).map(|i| temps.swap_remove(i));
        let siens = siens.map(|t| t.dits(&|v| Some(ContratSaisi::en_mots(v))));
        if let Some(t) = &siens {
            historique.push(HistoireDUneCase::de(ligne.quoi.clone(), t.clone()));
        }
        // Un contrat dont les textes donnent tout se lit : un rang, comme partout.
        if parties.is_empty() {
            rangs.push(RangDeLEcran::dit(ligne.quoi, dit));
            continue;
        }
        cases.push(CaseDeLaFiche::de_parties(ligne.cle, ligne.quoi, valeur, parties, dit, siens));
    }
    // Un ecran dont les textes donnent tout n'a rien a enregistrer : il n'a pas de geste.
    // Ce qu'on enregistre vaut a partir du mois regarde : cela se voit la ou l'on saisit.
    let se_saisit = !cases.is_empty();
    if se_saisit {
        encarts.push(crate::Encart::de(socle::ecran::EtatDEcran::Information, "", format!("Ce que vous saisissez vaut à partir de {}.", mois.libelle(socle::mois::Graphie::Accentuee))));
    }
    let enregistrer = se_saisit.then(|| EnregistrerLEcran::de(Route::OrganismesEnregistrer, ChargeOrganismes { mois: Some(mois) }, CONTRATS, ENREGISTRER));
    Ok(OrganismesDits { phrase, mois, ecran: EcranRendu { aide, encarts, rangs, cases, historique, enregistrer, ..EcranRendu::vide() } })
}
