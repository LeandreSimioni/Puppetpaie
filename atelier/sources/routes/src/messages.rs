//! LES MESSAGES DE L'EDITEUR DANS LA BOITE DE L'OUVERTURE (Leandre, 02/12/2026 : « J'aimerais bien pouvoir dire des trucs
//! quand les gens ouvrent le logiciel. J'aimerais bien pouvoir leur faire des messages »). Ils arrivent par le reseau, a
//! l'ouverture d'une compagnie, et se gardent dans la boite du poste (`compagnie::problemes::relever_messages`,
//! `MessageDeLEditeur`). La boite de l'ouverture (`rappels`) rend ceux qui ne sont pas lus, chacun avec son geste « Lu »
//! (`message-lu`), qui le note lu dans la boite du poste (`compagnie::problemes::message_lu`) : il ne revient plus. Aucun
//! message, rien ne se dit.

use serde::Serialize;

use compagnie::editeur::NumeroDeMessage;
use compagnie::problemes;
use droit::contexte::Contexte;
use socle::echec::R;

use crate::catalogue::{Affiche, Forme, Route};
use crate::declaration::{charge, dit, ParSaForme, ValeurDeLaCharge};
use crate::enveloppe::{Dite, Phrase};
use crate::imprevus::GesteDeRoute;
use crate::SansCharge;

/// Ce que dit le geste qui note un message lu.
const LU: Affiche = Affiche::new("Lu");

/// Le titre du rang d'un message de l'editeur.
const MESSAGE_DE_L_EDITEUR: &str = "Message de l'éditeur";

/// Dans une charge, le numero d'un message de l'editeur se dit en nombre.
impl ValeurDeLaCharge<ParSaForme> for NumeroDeMessage {
    const FORME: Forme = Forme::Nombre;
}

/// UN MESSAGE QUE LA BOITE DE L'OUVERTURE MONTRE : son jour, son texte entier, et le geste qui le note lu.
#[derive(Debug, Serialize)]
pub(crate) struct MessageDit {
    date: String,
    texte: String,
    gestes: Vec<GesteDeRoute<ChargeMessageLu, SansCharge, SansCharge>>,
}

impl MessageDit {
    /// Le message en rang de la boite de l'ouverture : « Message de l'éditeur », son jour et son texte, son geste « Lu ».
    pub(crate) fn en_rang(&self) -> crate::ecran::RangDeLEcran<crate::etapes::ChargeDuGeste, crate::rappels::ValeursDeLEcheance, crate::rappels::ChoixDeLEcheance> {
        let gestes = self.gestes.iter().cloned().map(|g| g.parmi(crate::etapes::ChargeDuGeste::Lu, |_| Default::default(), |_| Default::default())).collect();
        crate::ecran::RangDeLEcran { gestes, ..crate::ecran::RangDeLEcran::dit(MESSAGE_DE_L_EDITEUR.to_string(), vec![self.date.clone(), self.texte.clone()]) }
    }

    /// Le message en une phrase, pour qui lit les phrases de la boite : « Message de l'éditeur (02/01/2027) : … ».
    pub(crate) fn en_phrase(&self) -> String {
        format!("{} ({}) : {}", MESSAGE_DE_L_EDITEUR, self.date, self.texte)
    }
}

/// LES MESSAGES DE L'EDITEUR QUI NE SONT PAS LUS, que la boite de l'ouverture montre (`rappels`), du plus ancien au plus
/// recent : ceux de la boite du poste de la compagnie (`problemes::boite_de`).
pub(crate) fn non_lus(ctx: &Contexte) -> Vec<MessageDit> {
    problemes::messages_non_lus(&problemes::boite_de(&ctx.racine))
        .into_iter()
        .map(|m| MessageDit {
            date: m.le.jj_mm_aaaa(),
            gestes: vec![GesteDeRoute::avec_cases(Route::MessageLu, ChargeMessageLu { numero: m.numero }, LU, Vec::new(), SansCharge {}, SansCharge {})],
            texte: m.texte,
        })
        .collect()
}

charge! {
    /// La charge de `message-lu` : le message de l'editeur qu'on a lu.
    #[derive(Debug, Clone, Serialize)]
    pub(crate) struct ChargeMessageLu {
        numero: NumeroDeMessage = dit("Message", "le numéro du message de l'éditeur (celui que rappels rend)"),
    }
}

/// Ce que rend `message-lu`.
#[derive(Debug, Serialize)]
pub(crate) struct MessageLu {
    phrase: Phrase,
    numero: NumeroDeMessage,
}

impl Dite for MessageLu {
    fn phrase(&self) -> &Phrase {
        &self.phrase
    }
}

/// `message-lu` : le message `numero` de la boite du poste se note lu (`problemes::message_lu`) ; deja lu, rien ne
/// change. Un message que la boite ne garde pas se refuse, rien n'est ecrit.
pub(crate) fn noter_lu(ctx: &Contexte, charge: ChargeMessageLu) -> R<MessageLu> {
    problemes::message_lu(&problemes::boite_de(&ctx.racine), charge.numero)?;
    Ok(MessageLu { phrase: Phrase::fixe("Message lu."), numero: charge.numero })
}
