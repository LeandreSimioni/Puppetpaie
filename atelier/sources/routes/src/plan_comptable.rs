//! Configuration › Plan comptable (sous « Avancé », Leandre, 21/11/2026, #520 : « une page de la configuration qui
//! puisse tout changer ») : chaque compte que l'export comptable ecrit, ce qu'il recoit, son compte de charge et son
//! compte de tiers, par sections. La lecture rend l'ecran tel qu'on le saisit (`ecran::EcranRendu`) ; « Enregistrer »
//! ecrit `config/plan-comptable.json` (ce qui differe du plan livre seulement), « Remettre les comptes livrés » en retire
//! les comptes. Le calcul vit dans `documents::plan_comptable`.

use serde::Serialize;

use crate::catalogue::{Acte, Affiche, Ecran, Fiche, Place, Route, FORME, ILLISIBLE, OPERATION};
use crate::declaration::{charge, dit};
use crate::ecran::{ColonneDeLaListe, EcranRendu, EnregistrerLEcran, ListeEnTableau};
use crate::enveloppe::{en_json, lu, Lu, Charge, Dite, Phrase, Porte, Rendu};
use crate::fiches::{creer_dossier, ecrire, CaseDeLaFiche};
use crate::imprevus::GesteDeRoute;
use crate::SansCharge;
use compagnie::avant::sauver_avant;
use documents::plan_comptable::{ancien_plan_non_repris, comptes_changes, lignes_du_plan, plan_livre_remis, plan_saisi, ComptesSaisis, LigneDuPlan, PlanDeLaCompagnie, PLAN_COMPTABLE};
use droit::contexte::Contexte;
use socle::echec::{ou_son_refus, R};

/// Le champ de la charge de `plan-comptable-enregistrer` ou vont les cases de l'ecran, une ligne du plan par cle.
const COMPTES: &str = "comptes";

const ENREGISTRER: Affiche = Affiche::new("Enregistrer");
const REMETTRE: Affiche = Affiche::new("Remettre les comptes livrés");
const POSTE: Affiche = Affiche::new("Poste");
/// Les deux colonnes du plan : la partie `charge`, le compte debite ; la partie `tiers`, le compte credite.
const DEBITE: ColonneDeLaListe = ColonneDeLaListe::de("charge", Affiche::new("Compte débité"));
const CREDITE: ColonneDeLaListe = ColonneDeLaListe::de("tiers", Affiche::new("Compte crédité"));

const REND: &str = "phrase, encarts, gestes (remettre les comptes livrés, quand un compte en diffère), disposition en_tableau (les postes sont une liste : un tableau, le poste puis le compte débité et le compte crédité), cases (une ligne du plan par case, sa clé : brut, frais, avantages_en_nature, net, pas, retenues.<rubrique>, lignes.<cotisation>, regroupements.<regroupement>, organismes.<organisme> (son identifiant dans la DSN : le SIRET de son versement, ou le code de l'organisme complémentaire), provision_conges.conges ou provision_conges.charges ; son libellé, ce que le compte reçoit ; son bloc, la section ; ses parties, charge et tiers, celles qu'elle porte), enregistrer (la route, la charge, le champ où vont les cases : chacune sous sa clé)";

/// Les routes de ce module, et leurs fiches.
pub const ROUTES: &[Fiche] = &[
    Fiche {
        route: Route::PlanComptable,
        geste: "Rendre le plan comptable : chaque compte que l'export écrit, et ce qu'il reçoit.",
        charge: &SansCharge::CHARGE,
        exemple: r#"{}"#,
        rend: REND,
        refus: &[OPERATION],
        acte: Acte::Lecture(lire),
        phrase: 0,
        ecran: Ecran::RenduAvance(Place::Configuration(droit::page::PageDeLaConfiguration::PlanComptable)),
    },
    Fiche {
        route: Route::PlanComptableEnregistrer,
        geste: "Écrire les comptes que la compagnie tient autrement que le plan livré.",
        charge: &ComptesAEcrire::CHARGE,
        exemple: r#"{"comptes":{"brut":{"charge":"641100"},"lignes.maladie":{"charge":"645100"},"organismes.78861779300013":{"tiers":"431000"}}}"#,
        rend: "ce que plan-comptable rend",
        refus: &[OPERATION, FORME, ILLISIBLE],
        acte: Acte::Ecrit,
        phrase: 0,
        ecran: Ecran::Geste(Place::Configuration(droit::page::PageDeLaConfiguration::PlanComptable)),
    },
    Fiche {
        route: Route::PlanComptableLivre,
        geste: "Remettre les comptes du plan comptable livré.",
        charge: &SansCharge::CHARGE,
        exemple: r#"{}"#,
        rend: "ce que plan-comptable rend",
        refus: &[OPERATION, ILLISIBLE],
        acte: Acte::Ecrit,
        phrase: 0,
        ecran: Ecran::Geste(Place::Configuration(droit::page::PageDeLaConfiguration::PlanComptable)),
    },
];

charge! {
    /// La charge de `plan-comptable-enregistrer` : les comptes de chaque ligne du plan, sous sa cle.
    #[derive(Debug)]
    struct ComptesAEcrire {
        comptes: ComptesSaisis = dit("Comptes", "{clé de la ligne du plan: {charge, tiers}}, les comptes qu'elle porte"),
    }
}

/// CE QUE RENDENT LES ROUTES DU PLAN COMPTABLE : la phrase, et l'ecran tel qu'on le saisit.
#[derive(Debug, Serialize)]
struct PlanDit {
    phrase: Phrase,
    #[serde(flatten)]
    ecran: EcranRendu<SansCharge, LigneDuPlan>,
}

impl Dite for PlanDit {
    fn phrase(&self) -> &Phrase {
        &self.phrase
    }
}

/// LE PLAN COMPTABLE LU : celui de la compagnie qui ne se lit pas se dit, avec son refus, a la place de ses comptes.
fn lire(porte: &Porte, charge: &Charge) -> Lu {
    let SansCharge {} = charge.pour_lire()?;
    lu(match ou_son_refus(dire(porte.ctx, None))? {
        Ok(plan) => plan,
        Err(e) => PlanDit {
            phrase: socle::phrase!("{}", e.phrase),
            ecran: EcranRendu { encarts: vec![crate::Encart::de(socle::ecran::EtatDEcran::Refuse, "", e.phrase)], ..EcranRendu::vide() },
        },
    })
}

/// Une route de ce module.
pub fn route(porte: &Porte, charge: &Charge) -> R<Rendu> {
    let ctx = porte.ctx;
    match porte.route {
        Route::PlanComptableEnregistrer => {
            let c: ComptesAEcrire = charge.lire()?;
            let fait = match plan_saisi(ctx, &c.comptes)? {
                Some(p) => {
                    ecrire_le_plan(ctx, &p)?;
                    "Enregistré : l'export comptable écrit ces comptes."
                }
                None => "Rien n'a changé.",
            };
            en_json(dire(ctx, Some(fait))?)
        }
        Route::PlanComptableLivre => {
            let SansCharge {} = charge.lire()?;
            let fait = match plan_livre_remis(ctx)? {
                Some(p) => {
                    ecrire_le_plan(ctx, &p)?;
                    "Les comptes du plan livré sont remis."
                }
                None => "Rien n'a changé.",
            };
            en_json(dire(ctx, Some(fait))?)
        }
        autre => Err(crate::enveloppe::route_inconnue(autre.nom())),
    }
}

/// LA SEULE ECRITURE de `config/plan-comptable.json` depuis une route, la version d'avant gardee.
fn ecrire_le_plan(ctx: &Contexte, p: &PlanDeLaCompagnie) -> R<()> {
    let chemin = PLAN_COMPTABLE.dans(&ctx.racine);
    if let Some(parent) = chemin.parent() {
        creer_dossier(parent)?;
    }
    sauver_avant(&chemin)?;
    ecrire(&chemin, p)
}

/// LES POSTES DU PLAN SONT UNE LISTE : un tableau, le compte debite (de charge) puis le compte credite (de tiers, ou de
/// produit pour ce qui se fournit en nature).
fn en_tableau() -> ListeEnTableau {
    ListeEnTableau { nom: POSTE.texte(), colonnes: vec![DEBITE, CREDITE] }
}

/// L'ECRAN DU PLAN COMPTABLE, la phrase `fait` (ce qu'un geste vient de faire) en tete : une case par ligne du plan, sous
/// le titre de sa section, ses parties les comptes qu'elle porte ; le geste qui remet les comptes livres quand l'un
/// d'eux en differe ; et celui qui enregistre.
fn dire(ctx: &Contexte, fait: Option<&str>) -> R<PlanDit> {
    let (lignes, a_faire) = lignes_du_plan(ctx)?;
    let changes = comptes_changes(ctx)?;
    let mut cases = Vec::new();
    for l in lignes {
        let (avec_charge, avec_tiers) = l.ligne.comptes();
        let mut parties = Vec::new();
        if avec_charge {
            parties.push(DEBITE.en_texte("Un compte de charge, de la classe 6.".to_string()));
        }
        // La valeur fournie en nature, qui ne se paie pas, est creditee a un produit (`Plan::avantages_en_nature`).
        if avec_tiers && l.ligne == LigneDuPlan::AvantagesEnNature {
            parties.push(CREDITE.en_texte("Un compte de produit : ce que la compagnie fournit en nature ne se paie pas.".to_string()));
        } else if avec_tiers {
            parties.push(CREDITE.en_texte("Un compte de tiers : le salarié, l'État ou l'organisme.".to_string()));
        }
        let valeur = socle::ecriture::ValeurDeCase::de(&l.comptes);
        cases.push(CaseDeLaFiche::de_parties(l.ligne.clone(), l.libelle, valeur, parties, Vec::new(), None).dans_le_bloc(l.ligne.section().titre()));
    }
    let gestes = if changes { vec![GesteDeRoute::avec_cases(Route::PlanComptableLivre, SansCharge {}, REMETTRE, Vec::new(), SansCharge {}, SansCharge {})] } else { Vec::new() };
    let mut encarts = vec![crate::Encart::de(socle::ecran::EtatDEcran::Information, "", "Les comptes que l'export comptable écrit. Ceux du plan comptable général sont posés d'office ; changez ceux que votre comptable tient autrement.")];
    // Ce que le plan de la compagnie ecrivait sous l'ancienne forme (un compte de tiers par ligne) et qui ne se reprend
    // pas en un compte par organisme : a ressaisir, organisme par organisme.
    for dit in ancien_plan_non_repris(ctx)? {
        encarts.push(crate::Encart::de(socle::ecran::EtatDEcran::AFaire, "", dit));
    }
    // Chaque organisme des adhesions de la compagnie qui n'a pas de compte de tiers (`lignes_du_plan`).
    for dit in a_faire {
        encarts.push(crate::Encart::de(socle::ecran::EtatDEcran::AFaire, "", dit));
    }
    let phrase = match fait {
        Some(f) => socle::phrase!("{}", f),
        None if changes => socle::phrase!("Plan comptable : des comptes diffèrent du plan livré."),
        None => socle::phrase!("Plan comptable : celui livré avec le logiciel."),
    };
    let enregistrer = Some(EnregistrerLEcran::de(Route::PlanComptableEnregistrer, SansCharge {}, COMPTES, ENREGISTRER));
    Ok(PlanDit { phrase, ecran: EcranRendu { encarts, gestes, cases, disposition: crate::ecran::DispositionDesCases::EnTableau(en_tableau()), enregistrer, ..EcranRendu::vide() } })
}
