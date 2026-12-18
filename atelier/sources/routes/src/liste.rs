//! ON NE CHARGE QUE CE QU'ON OUVRE (AGENTS, « On ne charge que ce qu'on ouvre » ; `docs/ARCHITECTURE.md`, même titre).
//! Une liste longue (`ListeLongue`) ne vient pas avec la case qui la porte : la case dit son nom et ce qui est choisi
//! (`CaseALaListe`), et la route `liste` la rend quand on l'ouvre. La forme d'une rubrique (ses cases, ses choix) vient de
//! même quand une ligne la prend (`formes-des-rubriques`), et d'où elle vient quand on ouvre sa bulle
//! (`d-ou-vient-la-rubrique`). Les cases d'une carte d'une nature viennent quand une carte de cette nature s'ouvre
//! (`cases-de-la-nature`) : une carte validée et fermée n'est que sa ligne.

use serde::{Deserialize, Serialize};
use socle::date::Jour;
use socle::echec::R;

use crate::catalogue::{Acte, Ecran, Fiche, Forme, PendantLaDemande, Route, FORME, OPERATION};
use crate::declaration::{charge, dit, ParSaForme, ValeurDeLaCharge};
use crate::enveloppe::{en_json, Charge, Dite, Phrase, Porte, Rendu};
use crate::ouverture::Choix;
use droit::catalogue::CodeDeRubrique;
use droit::contexte::Contexte;

/// Les routes de ce module, et leurs fiches.
pub const ROUTES: &[Fiche] = &[
    Fiche {
        route: Route::Liste,
        geste: "Lire les choix d'une liste quand on l'ouvre.",
        charge: &ListeDemandee::CHARGE,
        exemple: r#"{"liste":{"metiers":{"feminin":false}}}"#,
        rend: "phrase ; choix : chacun son code et son libellé, sous son groupe (groupe) ; trait_avant : le premier choix sous la barre (les rubriques d'une ligne : celles que la carte cite d'abord, puis les autres, celles que les paies de la compagnie emploient le plus d'abord, puis par ordre alphabétique)",
        refus: &[FORME, OPERATION],
        pendant_la_demande: PendantLaDemande::Servie,
        acte: Acte::Lit,
        phrase: 100,
        ecran: Ecran::Lecture,
    },
    Fiche {
        route: Route::FormesDesRubriques,
        geste: "Lire les cases d'une ligne de paie de chacune de ces rubriques.",
        charge: &RubriquesDemandees::CHARGE,
        exemple: r#"{"codes":["cachet"]}"#,
        rend: "phrase ; rubriques : chacune son code, son libellé, ses cles (chaque clé d'une ligne, sa colonne, sa place, obligatoire, survol et aide), ses choix, aides_des_choix, mots, quantite, dit, et a_son_fondement (oui : d'où elle vient se lit sous son « i », d-ou-vient-la-rubrique)",
        refus: &[FORME, OPERATION],
        pendant_la_demande: PendantLaDemande::Servie,
        acte: Acte::Lit,
        phrase: 100,
        ecran: Ecran::Lecture,
    },
    Fiche {
        route: Route::CasesDeLaNature,
        geste: "Lire les cases de la carte d'une nature, quand elle s'ouvre.",
        charge: &NatureDemandee::CHARGE,
        exemple: r#"{"nature":"cdi"}"#,
        rend: "phrase ; cartes_des_natures : la carte de la nature, ses cases (chacune son libellé, sa forme, obligatoire ou non, sa place) et les motifs de recours d'un CDD, comme la route saisie les rend",
        refus: &[FORME, OPERATION],
        pendant_la_demande: PendantLaDemande::Servie,
        acte: Acte::Lit,
        phrase: 100,
        ecran: Ecran::Lecture,
    },
    Fiche {
        route: Route::DOuVientLaRubrique,
        geste: "Dire d'où vient une rubrique, sous le « i » de sa ligne.",
        charge: &RubriqueDemandee::CHARGE,
        exemple: r#"{"code":"repas"}"#,
        rend: "phrase ; libelle ; d_ou_elle_vient : d_ou, citations (chacune précédée du nom de sa convention quand plusieurs sont citées), lire, d_une_autre_convention (oui : ces textes sont d'une autre convention que celle de la compagnie) ; null : son fondement n'est pas relevé",
        refus: &[FORME, OPERATION],
        pendant_la_demande: PendantLaDemande::Servie,
        acte: Acte::Lit,
        phrase: 100,
        ecran: Ecran::Lecture,
    },
];

/// UNE LISTE LONGUE, par son nom et ce dont elle dépend : elle ne se rend qu'avec la route `liste`, quand on l'ouvre.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum ListeLongue {
    /// Les métiers que la compagnie retient, sous leur famille (`ouverture::choix_des_metiers`) ; au féminin pour une
    /// salariée (Léandre, 29/11/2026 : « C'est un homme Loïe ? »).
    Metiers { feminin: bool },
    /// Les metiers qu'un metier cree copie : tout le catalogue et les metiers crees (`metiers::metiers_a_copier`).
    MetiersACopier,
    /// LES RUBRIQUES D'UNE LIGNE DE PAIE au catalogue de la compagnie à `jour` (AGENTS, « Toutes les rubriques restent
    /// accessibles sur toutes les cartes ») : celles que la carte cite pour son salarié, en tête (`citees`,
    /// `engagement::proposees::proposees`), puis, après la barre, toutes les autres
    /// (`engagement::proposees::sous_la_barre`).
    Rubriques { jour: Jour, citees: Vec<CodeDeRubrique> },
    /// Les pays de naissance d'une fiche de salarie (`fiches::pays_de_naissance`).
    PaysDeNaissance,
    /// Les pays de nationalite d'une fiche de salarie (`fiches::pays_de_nationalite`).
    PaysDeNationalite,
    /// Les metiers qu'une fiche de salarie choisit (`fiches::metiers_d_une_fiche`).
    MetiersDUneFiche,
    /// Les choix d'une case d'une fiche que la table offre, quand ils sont trop nombreux pour venir avec elle
    /// (`fiches::choix_de_la_case`).
    DeLaFiche { fiche: droit::fiche::NomDeFiche, case: droit::fiche::CaseDeFiche },
    /// Les conditions d'un alinea d'un modele de contrat de cette nature, de son contrat ou de son avenant
    /// (`modeles_contrat::conditions`).
    ConditionsDUnModele { nature: droit::natures::NatureDeContrat, avenant: bool },
    /// Les donnees qu'un alinea d'un modele de contrat de cette nature insere, de son contrat ou de son avenant, chacune
    /// le texte qu'elle insere (`modeles_contrat::donnees`).
    DonneesDUnModele { nature: droit::natures::NatureDeContrat, avenant: bool },
    /// Les « Pour » de l'onglet Rubriques : tous les salaries, puis chaque metier dont la convention cite des rubriques
    /// (`rubriques::pours`).
    PoursDesRubriques,
}

/// Dans une charge, une liste se dit d'un objet : celui que la case rend (`CaseALaListe::liste`).
impl ValeurDeLaCharge<ParSaForme> for ListeLongue {
    const FORME: Forme = Forme::Objet;
    /// Le nom d'une liste et ce dont elle depend (un oui-non, une case d'une fiche, une nature), en clair si son type la
    /// lit ; celle des rubriques cite des codes de rubrique, un type ouvert qui peut porter tout texte : entiere.
    const MASQUE: crate::declaration::MasqueDuType = crate::declaration::MasqueDuType::LuPar(|v| {
        ListeLongue::deserialize(v).is_ok_and(|l| match l {
            ListeLongue::Rubriques { .. } => false,
            ListeLongue::Metiers { .. }
            | ListeLongue::MetiersACopier
            | ListeLongue::PaysDeNaissance
            | ListeLongue::PaysDeNationalite
            | ListeLongue::MetiersDUneFiche
            | ListeLongue::DeLaFiche { .. }
            | ListeLongue::ConditionsDUnModele { .. }
            | ListeLongue::DonneesDUnModele { .. }
            | ListeLongue::PoursDesRubriques => true,
        })
    });
}

/// UNE CASE QUI SE CHOISIT DANS UNE LISTE LONGUE, telle qu'un écran la rend : le nom de sa liste, et ce qui y est choisi
/// (`choisi` : sa valeur, sinon ce que le moteur prend pour elle quand elle est vide ; `None` : rien), son code et son
/// libellé. Ses choix se lisent par la route `liste`, quand on l'ouvre.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct CaseALaListe {
    pub(crate) liste: ListeLongue,
    pub(crate) choisi: Option<Choix>,
}

/// LA PARTIE DES RANGEES D'UNE CASE QUI SE CHOISIT DANS UNE LISTE LONGUE : le nom de sa liste, et ce que ses rangees y
/// ont choisi (`choisis` : chaque valeur une fois, son code et son libelle, et celui du choix vide). Ses choix se lisent par la route `liste`,
/// quand on l'ouvre.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct RangeesALaListe {
    pub(crate) liste: ListeLongue,
    pub(crate) choisis: Vec<Choix>,
}

charge! {
    /// La charge de `liste` : la liste que la case nomme (`CaseALaListe::liste`).
    #[derive(Debug)]
    struct ListeDemandee {
        liste: ListeLongue = dit("Liste", "la liste que la case nomme, telle qu'elle la rend"),
    }
}

charge! {
    /// La charge de `formes-des-rubriques` : les rubriques que des lignes prennent.
    #[derive(Debug)]
    struct RubriquesDemandees {
        codes: Vec<CodeDeRubrique> = dit("Rubriques", "les codes des rubriques"),
    }
}

charge! {
    /// La charge de `cases-de-la-nature` : la nature de la carte qui s'ouvre.
    #[derive(Debug)]
    struct NatureDemandee {
        nature: droit::natures::NatureDeContrat = dit("Nature du contrat", "la nature de la carte"),
    }
}

charge! {
    /// La charge de `d-ou-vient-la-rubrique` : la rubrique d'une ligne.
    #[derive(Debug)]
    struct RubriqueDemandee {
        code: CodeDeRubrique = dit("Rubrique", "le code de la rubrique"),
    }
}

/// Ce que rend `liste`.
#[derive(Debug, Serialize)]
struct ChoixDeLaListe {
    phrase: Phrase,
    choix: Vec<Choix>,
}

impl Dite for ChoixDeLaListe {
    fn phrase(&self) -> &Phrase {
        &self.phrase
    }
}

/// Ce que rend `formes-des-rubriques`.
#[derive(Debug, Serialize)]
struct FormesDesRubriques {
    phrase: Phrase,
    rubriques: Vec<crate::ouverture::RubriqueDeLaPage>,
}

impl Dite for FormesDesRubriques {
    fn phrase(&self) -> &Phrase {
        &self.phrase
    }
}

/// Ce que rend `cases-de-la-nature`.
#[derive(Debug, Serialize)]
struct CasesDeLaNature {
    phrase: Phrase,
    cartes_des_natures: Vec<engagement::carte::NatureDecrite<Forme>>,
}

impl Dite for CasesDeLaNature {
    fn phrase(&self) -> &Phrase {
        &self.phrase
    }
}

/// Ce que rend `d-ou-vient-la-rubrique`.
#[derive(Debug, Serialize)]
struct DOuElleVient {
    phrase: Phrase,
    libelle: String,
    d_ou_elle_vient: Option<crate::ouverture::DOuVientLaRubrique>,
}

impl Dite for DOuElleVient {
    fn phrase(&self) -> &Phrase {
        &self.phrase
    }
}

/// Une route de ce module, branchee sur l'enveloppe.
pub fn route(porte: &Porte, charge: &Charge) -> R<Rendu> {
    let ctx = porte.ctx;
    match porte.route {
        Route::Liste => {
            let c: ListeDemandee = charge.lire()?;
            let choix = choix_de(ctx, &c.liste)?;
            let phrase = match choix.len() {
                0 => Phrase::fixe("La liste est vide."),
                1 => Phrase::fixe("Un choix."),
                n => socle::phrase!("{} choix.", n),
            };
            en_json(ChoixDeLaListe { phrase, choix })
        }
        Route::FormesDesRubriques => {
            let c: RubriquesDemandees = charge.lire()?;
            let rubriques = crate::ouverture::rubriques_de_la_page(ctx, &c.codes)?;
            en_json(FormesDesRubriques { phrase: socle::phrase!("{} rubrique(s).", rubriques.len()), rubriques })
        }
        Route::CasesDeLaNature => {
            let c: NatureDemandee = charge.lire()?;
            let cartes_des_natures = crate::mois::cartes_des_natures(&[c.nature])?;
            if cartes_des_natures.is_empty() {
                return Err(socle::echec::refus(socle::cite!("La carte d'un contrat {} n'est pas décrite : le signaler au développeur.", c.nature)));
            }
            en_json(CasesDeLaNature { phrase: Phrase::fixe("Les cases de la carte."), cartes_des_natures })
        }
        Route::DOuVientLaRubrique => {
            let c: RubriqueDemandee = charge.lire()?;
            let (libelle, d_ou_elle_vient) = crate::ouverture::d_ou_vient_la_rubrique(ctx, &c.code)?;
            let phrase = match d_ou_elle_vient {
                Some(_) => Phrase::fixe("D'où elle vient."),
                None => Phrase::fixe("Son fondement n'est pas relevé."),
            };
            en_json(DOuElleVient { phrase, libelle, d_ou_elle_vient })
        }
        autre => Err(crate::enveloppe::route_inconnue(autre.nom())),
    }
}

/// LES CHOIX DE LA LISTE `liste`, dans leur ordre.
fn choix_de(ctx: &Contexte, liste: &ListeLongue) -> R<Vec<Choix>> {
    match liste {
        ListeLongue::Metiers { feminin } => crate::ouverture::choix_des_metiers(ctx, *feminin),
        ListeLongue::MetiersACopier => crate::metiers::metiers_a_copier(ctx),
        ListeLongue::PaysDeNaissance => crate::fiches::pays_de_naissance(),
        ListeLongue::PaysDeNationalite => crate::fiches::pays_de_nationalite(),
        ListeLongue::MetiersDUneFiche => crate::fiches::metiers_d_une_fiche(ctx),
        ListeLongue::DeLaFiche { fiche, case } => crate::fiches::choix_de_la_case(*fiche, *case),
        ListeLongue::ConditionsDUnModele { nature, avenant } => crate::modeles_contrat::conditions(*nature, *avenant),
        ListeLongue::DonneesDUnModele { nature, avenant } => crate::modeles_contrat::donnees(*nature, *avenant),
        ListeLongue::PoursDesRubriques => crate::rubriques::pours(ctx),
        ListeLongue::Rubriques { jour, citees } => {
            let catalogues = ctx.lu.catalogues()?;
            let dans_les_paies = engagement::proposees::RubriquesDesPaies::lire(&ctx.racine)?;
            let dessous = engagement::proposees::sous_la_barre(ctx, jour, &dans_les_paies)?;
            let mut choix = Vec::new();
            for code in citees.iter().chain(dessous.iter().filter(|c| !citees.contains(c))) {
                let r = catalogues
                    .rubrique_du_code(code, jour)?
                    .ok_or_else(|| socle::echec::refus(socle::cite!("la rubrique {} que la carte propose n'est pas au catalogue : le signaler au développeur", code)))?;
                let c = Choix::de(code, &r.libelle);
                // La barre : avant la premiere rubrique qui n'est pas citee, quand la carte en cite.
                choix.push(if !citees.is_empty() && choix.len() == citees.len() { c.apres_un_trait() } else { c });
            }
            Ok(choix)
        }
    }
}
