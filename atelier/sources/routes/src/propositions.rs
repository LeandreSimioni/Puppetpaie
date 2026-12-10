//! CE QUI SE PROPOSE PENDANT QU'ON TAPE UN TEXTE LIBRE (`propositions`) : une case de forme `texte_propose`
//! (`catalogue::Forme::TextePropose`) se tape librement, et la route dit, sous la cle de la case, ce que la compagnie a
//! deja ecrit qui ressemble a ce qu'on tape ; un clic l'ecrit tel quel, rien d'autre ne change (le texte reste libre).
//! La route juge la ressemblance, la page n'en recopie pas la regle. Le lieu d'un engagement, de sa carte, d'une ligne
//! ou d'un jour (`engagement::affectation::lieux_qui_ressemblent`) : deux ecritures d'un meme lieu feraient deux lieux,
//! et deux comptes d'affectation (Leandre, 30/11/2026 : « si le lieu qu'on est en train d'écrire il ressemble à un
//! autre, on nous le propose comme ça, on peut cliquer dessus »).

use serde::{Deserialize, Serialize};
use socle::echec::R;
use socle::forme::TexteDit;

use crate::catalogue::{Acte, Ecran, Fiche, PendantLaDemande, Route, FORME};
use crate::declaration::{charge, dit};
use crate::enveloppe::{en_json, Charge, Dite, Phrase, Porte, Rendu};
use droit::contexte::Contexte;
use engagement::affectation::LieuQuiRessemble;

/// Les routes de ce module, et leurs fiches.
pub const ROUTES: &[Fiche] = &[Fiche {
    route: Route::Propositions,
    geste: "Proposer ce qui est déjà écrit et ressemble à ce qu'on tape dans une case.",
    charge: &ChargeDesPropositions::CHARGE,
    exemple: r#"{"cle":"lieu","tape":"théâtre des f"}"#,
    rend: "phrase ; titre : celui de la liste ; propositions : chacune telle qu'elle est écrite (ecrit), qu'un clic écrit dans la case, et coupée autour de ce qui ressemble à ce qu'on tape (avant, tape, apres) ; aucune quand ce qu'on tape n'a ni lettre ni chiffre. Un lieu ressemble quand, sans majuscules, accents ni ponctuation, il contient ce qu'on tape ; deux écritures d'un même lieu n'en font qu'une, la plus fréquente",
    refus: &[FORME],
    pendant_la_demande: PendantLaDemande::Servie,
    acte: Acte::Lit,
    phrase: 100,
    ecran: Ecran::Lecture,
}];

/// UNE CASE DE TEXTE LIBRE QUI SE PROPOSE PENDANT QU'ON TAPE (`catalogue::Forme::TextePropose`), par sa cle : celle que
/// porte la case, sur la carte comme dans le « Détail » d'un jour.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TexteAPropositions {
    /// Le lieu de la carte (`engagement::saisie::Champ::Lieu`), d'une ligne ou d'un jour (`engagement::ligne::Cle::Lieu`).
    Lieu,
}

impl socle::liste::ListeFermee for TexteAPropositions {
    const TOUTES: &'static [TexteAPropositions] = &[TexteAPropositions::Lieu];

    fn code(&self) -> R<String> {
        socle::liste::code_ecrit(self)
    }

    fn libelle(&self) -> R<&'static str> {
        Ok(match self {
            TexteAPropositions::Lieu => "Lieu",
        })
    }
}

charge! {
    /// La charge : la case ou l'on tape, et ce qu'on y a tape.
    #[derive(Debug)]
    struct ChargeDesPropositions {
        cle: TexteAPropositions = dit("Case", "la clé de la case de forme texte_propose où l'on tape"),
        tape: Option<TexteDit> = dit("Tapé", "ce qu'on a tapé dans la case ; absent : rien n'est tapé, rien ne se propose"),
    }
}

/// Ce que la route rend : sa phrase, le titre de la liste, et chaque proposition.
#[derive(Debug, Serialize)]
struct Propositions {
    phrase: Phrase,
    titre: &'static str,
    propositions: Vec<LieuQuiRessemble>,
}

impl Dite for Propositions {
    fn phrase(&self) -> &Phrase {
        &self.phrase
    }
}

/// Une route de ce module, branchee sur l'enveloppe.
pub fn route(porte: &Porte, charge: &Charge) -> R<Rendu> {
    match porte.route {
        Route::Propositions => en_json(propositions(porte.ctx, charge.lire()?)?),
        autre => Err(crate::enveloppe::route_inconnue(autre.nom())),
    }
}

/// CE QUI SE PROPOSE POUR CE QU'ON TAPE dans la case `c.cle`.
fn propositions(ctx: &Contexte, c: ChargeDesPropositions) -> R<Propositions> {
    match c.cle {
        TexteAPropositions::Lieu => {
            let titre = "Lieux déjà écrits";
            let Some(tape) = c.tape else {
                return Ok(Propositions { phrase: Phrase::fixe("Rien n'est tapé : aucun lieu ne se propose."), titre, propositions: Vec::new() });
            };
            let propositions = engagement::affectation::lieux_qui_ressemblent(&*engagement::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?, &tape)?;
            // Sans recopier ce qu'on tape : la phrase garde sa place, quoi qu'on tape.
            let phrase = match propositions.len() {
                0 => Phrase::fixe("Aucun lieu déjà écrit ne ressemble à ce qui est tapé."),
                1 => Phrase::fixe("Un lieu déjà écrit ressemble à ce qui est tapé."),
                n => socle::phrase!("{} lieux déjà écrits ressemblent à ce qui est tapé.", n),
            };
            Ok(Propositions { phrase, titre, propositions })
        }
    }
}
