//! LE « i » D'UNE CASE (`explication`). Une case dit au survol ce qu'elle demande, en une phrase courte (`aide`), que toute
//! reponse porte. Ce qu'il y a de plus a savoir (la regle, l'exemple, ses cas) ne vient pas avec elle : la case dit
//! seulement ou le lire (`i` : cette route et sa charge). On l'ouvre, a la souris ou en ligne de commande, et lui seul se
//! lit ; demande en ligne de commande pendant que la fenetre est ouverte, il s'y ouvre en boite (Leandre, 24/12/2026).
//!
//! Le texte est celui de la table des fiches (`champs-base.json`, `i`), ou de la carte d'un engagement
//! (`ouverture::LES_I`) ; un taux d'accident du travail y ajoute ce que la compagnie en a lu (`atmp`), et la franchise de TVA
//! dit ses plafonds de l'annee ; celui d'une page dit comment s'y prendre (`i_de_la_page`).

use serde::Serialize;

use crate::catalogue::{Acte, Ecran, Fiche, Refus, Route, FORME};
use crate::declaration::{charge, dit};
use crate::ecran::{EcranEnBoite, EcranRendu, RangDeLEcran};
use crate::enveloppe::{en_json, Charge, Dite, Porte, Rendu};
use droit::cases_des_fiches::Chemin;
use droit::contexte::Contexte;
use droit::fiche::{CaseDeFiche, CaseEntreprise, NomDeFiche};
use droit::page::PageDeLaConfiguration;
use engagement::saisie::Champ;
use socle::echec::{erreur, Classe, R};

/// Les routes de ce module, et leurs fiches.
pub const ROUTES: &[Fiche] = &[Fiche {
    route: Route::Explication,
    geste: "Lire le « i » d'une case ou d'une page : ce qu'il y a à savoir pour la remplir.",
    charge: &ChargeDeLExplication::CHARGE,
    exemple: r#"{"de":"salarie","case":"nir"}"#,
    rend: "titre : le nom de la case ; fermer : le mot qui referme la boîte ; rangs : ce que son « i » dit (dit). Une case qui a un « i » le dit par sa clé « i » : cette route, et la charge à lui donner",
    refus: &[FORME, Refus { classe: Classe::Refuse, corriger: "la case : prendre la charge que porte le « i » de la case, telle quelle" }],
    acte: Acte::Lit,
    phrase: 0,
    ecran: Ecran::BoitePartout,
}];

socle::noms_fermes! {
    /// OU VIT LA CASE DONT ON LIT LE « i » : une des trois fiches, la carte d'un engagement ; ou une page de la
    /// Configuration, dont la cle est celle de son onglet.
    LieuDeLaCase, "un lieu de case" {
        Entreprise = "entreprise" : "Fiche Employeur",
        Salarie = "salarie" : "Fiche d'un salarié",
        Spectacle = "spectacle" : "Fiche d'un spectacle",
        Engagement = "engagement" : "Engagement",
        Page = "page" : "Page de la Configuration",
    }
}

impl From<NomDeFiche> for LieuDeLaCase {
    fn from(nom: NomDeFiche) -> LieuDeLaCase {
        match nom {
            NomDeFiche::Entreprise => LieuDeLaCase::Entreprise,
            NomDeFiche::Salarie => LieuDeLaCase::Salarie,
            NomDeFiche::Spectacle => LieuDeLaCase::Spectacle,
        }
    }
}

charge! {
    /// La charge : ou vit la case, et sa cle (`banque.iban` pour la case d'une structure).
    #[derive(Debug, Clone, Serialize)]
    struct ChargeDeLExplication {
        de: LieuDeLaCase = dit("Où est la case", "la fiche où la case se remplit, l'engagement, ou la page"),
        case: String = dit("Case", "la clé de la case, telle que son « i » la porte"),
    }
}

/// LE « i » QU'UNE CASE PORTE : la route qui le lit et sa charge ; son texte ne vient que demande.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct LeI {
    route: Route,
    charge: ChargeDeLExplication,
}

impl LeI {
    fn de(de: LieuDeLaCase, case: String) -> LeI {
        LeI { route: Route::Explication, charge: ChargeDeLExplication { de, case } }
    }

    /// Celui de la case `cle` de la fiche `nom` ; aucun : la table n'en dit pas plus que son aide (`table`), et rien ne
    /// se lit de la compagnie pour elle.
    pub(crate) fn de_la_fiche(nom: NomDeFiche, cle: CaseDeFiche, table: Option<&str>) -> Option<LeI> {
        (table.is_some() || dit_ce_que_la_compagnie_a_lu(cle)).then(|| LeI::de(nom.into(), cle.nom().to_string()))
    }

    /// Celui de la case `dans` de la structure `cle` de la fiche `nom`.
    pub(crate) fn d_une_partie(nom: NomDeFiche, cle: CaseDeFiche, dans: &Chemin) -> LeI {
        LeI::de(nom.into(), format!("{}.{}", cle.nom(), dans))
    }

    /// Celui d'une page de la Configuration.
    pub(crate) fn de_la_page(p: PageDeLaConfiguration) -> LeI {
        LeI::de(LieuDeLaCase::Page, p.onglet().to_string())
    }

    /// Celui de la case `c` de la carte d'un engagement, si elle en a un.
    pub(crate) fn de_la_carte(c: Champ) -> Option<LeI> {
        crate::ouverture::i_de_la_case(c).map(|_| LeI::de(LieuDeLaCase::Engagement, c.nom().to_string()))
    }
}

/// Le « i » de la case dit aussi ce que la compagnie a lu : ses taux d'accident du travail, ceux de ses etablissements.
fn dit_ce_que_la_compagnie_a_lu(cle: CaseDeFiche) -> bool {
    cle == CaseDeFiche::from(CaseEntreprise::TauxAtmp) || cle == CaseDeFiche::from(CaseEntreprise::Etablissements)
}

/// Ce que le « i » d'une page dit : comment s'y prendre ; rien : elle n'en a pas.
fn i_de_la_page(p: PageDeLaConfiguration) -> &'static [&'static str] {
    match p {
        PageDeLaConfiguration::ModelesContrat => &crate::modeles_contrat::COMMENT_FAIRE,
        PageDeLaConfiguration::Import => &import::guide::GUIDE,
        PageDeLaConfiguration::Employeur
        | PageDeLaConfiguration::Salaries
        | PageDeLaConfiguration::Spectacles
        | PageDeLaConfiguration::Metiers
        | PageDeLaConfiguration::Organismes
        | PageDeLaConfiguration::Rubriques
        | PageDeLaConfiguration::PlanComptable
        | PageDeLaConfiguration::Identite
        | PageDeLaConfiguration::MotsDePasse
        | PageDeLaConfiguration::Assistant
        | PageDeLaConfiguration::Drive
        | PageDeLaConfiguration::Taille => &[],
    }
}

/// Ce que rend `explication` : la boite, titree du nom de la case.
type Explication = EcranEnBoite<EcranRendu<crate::SansCharge>>;

impl Dite for Explication {}

/// Une route de ce module, branchee sur l'enveloppe.
pub fn route(porte: &Porte, charge: &Charge) -> R<Rendu> {
    match porte.route {
        Route::Explication => en_json(explication(porte.ctx, charge.lire()?)?),
        autre => Err(crate::enveloppe::route_inconnue(autre.nom())),
    }
}

/// `explication` : le nom de la case, et ce que son « i » en dit.
fn explication(ctx: &Contexte, c: ChargeDeLExplication) -> R<Explication> {
    let sans_i = || erreur(Classe::Refuse, "Cette case n'a pas de « i » : son aide dit tout.");
    let case = c.case.trim();
    let de_la_fiche = |nom: NomDeFiche| -> R<(String, Vec<String>)> {
        let table = droit::cases_des_fiches::table()?;
        for champ in table.de(nom) {
            if champ.cle.nom() == case {
                let mut dits: Vec<String> = champ.i.iter().cloned().collect();
                if champ.cle == CaseDeFiche::from(CaseEntreprise::TauxAtmp) {
                    dits.push(crate::atmp::dit_de_la_case(ctx)?.info);
                }
                if champ.cle == CaseDeFiche::from(CaseEntreprise::Etablissements) {
                    dits.extend(crate::atmp::info_des_etablissements(ctx)?);
                }
                return Ok((champ.libelle.clone(), dits));
            }
            if let Some(dans) = case.strip_prefix(champ.cle.nom()).and_then(|r| r.strip_prefix('.')) {
                if let Some(s) = champ.champs.iter().flatten().find(|s| s.cle.to_string() == dans) {
                    // Les plafonds de la franchise de TVA et les recettes a leur comparer sont ceux de l'annee, lus au bareme.
                    let des_plafonds = champ.cle == CaseDeFiche::from(CaseEntreprise::TaxeSurLesSalaires) && s.cle == Chemin::de(documents::taxe_sur_les_salaires::CaseDeLaTaxe::SousFranchise);
                    let dits = if des_plafonds {
                        let (q, _) = crate::fiches::regime_de_la_taxe(ctx, &ctx.entreprise, ctx.aujourdhui.annee())?;
                        q.aide.lines().map(str::to_string).collect()
                    } else {
                        s.i.iter().cloned().collect()
                    };
                    return Ok((s.libelle.clone(), dits));
                }
            }
        }
        Err(sans_i())
    };
    let (titre, dits) = match c.de {
        LieuDeLaCase::Entreprise => de_la_fiche(NomDeFiche::Entreprise)?,
        LieuDeLaCase::Salarie => de_la_fiche(NomDeFiche::Salarie)?,
        LieuDeLaCase::Spectacle => de_la_fiche(NomDeFiche::Spectacle)?,
        LieuDeLaCase::Engagement => {
            let champ = Champ::TOUS.iter().copied().find(|x| x.nom() == case).ok_or_else(sans_i)?;
            (engagement::carte::libelle(champ).to_string(), crate::ouverture::i_de_la_case(champ).into_iter().map(str::to_string).collect())
        }
        LieuDeLaCase::Page => {
            let p = PageDeLaConfiguration::de_l_onglet(case)?;
            (p.titre().to_string(), i_de_la_page(p).iter().map(|l| l.to_string()).collect())
        }
    };
    if dits.is_empty() {
        return Err(sans_i());
    }
    Ok(EcranEnBoite {
        titre,
        fermer: crate::FERMER,
        se_ferme_apres_un_geste: false,
        ecran: EcranRendu { rangs: vec![RangDeLEcran::dit(String::new(), dits)], ..EcranRendu::vide() },
    })
}
