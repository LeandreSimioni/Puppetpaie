//! LE TROP-PERCU D'UN SALARIE, a l'ecran (`engagement::trop_percu`) : l'encart de sa carte en saisie, qui propose de le
//! retenir ; ses rangs dans l'Historique ; et les deux routes de ce qu'il rembourse par virement.

use serde::Serialize;

use crate::catalogue::{Acte, Affiche, Ecran, Fiche, Place, Route, MANQUE, OPERATION};
use crate::declaration::{charge, cle, dit, legendes};
use crate::enveloppe::{en_json, Charge, Dite, Phrase, Porte, Rendu};
use crate::imprevus::GesteDeRoute;
use crate::SansCharge;
use droit::contexte::{Contexte, IdSalarie, SalarieDesigne};
use engagement::calcul::Paie;
use engagement::trop_percu::{Remboursement, Remboursements, TropPercu};
use engagement::variables::VariablesDeLaCompagnie;
use socle::date::Jour;
use socle::echec::{Classe, R};
use socle::grandeurs::Montant;
use socle::mois::{Graphie, Mois};
use socle::texte::euros;

/// Les routes de ce module, et leurs fiches.
pub const ROUTES: &[Fiche] = &[
    Fiche {
        route: Route::TropPercuRembourse,
        geste: "Noter ce qu'un salarié a remboursé par virement d'une paie versée en trop.",
        charge: &ChargeTropPercuRembourse::CHARGE,
        exemple: r#"{"salarie":"FULLER","le":"2026-12-15","montant":"120"}"#,
        rend: "phrase (ce qui est noté)",
        refus: &[MANQUE, OPERATION],
        acte: Acte::Ecrit,
        phrase: 0,
        // La carte d'un engagement en saisie et `historique-ecran` la rendent en geste, tant qu'il reste à rendre.
        ecran: Ecran::Geste(Place::Historique),
    },
    Fiche {
        route: Route::TropPercuOublier,
        geste: "Retirer un remboursement noté par erreur.",
        charge: &ChargeTropPercuOublier::CHARGE,
        exemple: r#"{"salarie":"FULLER","le":"2026-12-15","montant":"120"}"#,
        rend: "phrase (ce qui est retiré)",
        refus: &[MANQUE, OPERATION],
        acte: Acte::Ecrit,
        phrase: 0,
        // `historique-ecran` la rend en geste sur chaque remboursement noté.
        ecran: Ecran::Geste(Place::Historique),
    },
];

charge! {
    /// La charge de `trop-percu-rembourse`.
    #[derive(Debug)]
    struct ChargeTropPercuRembourse {
        salarie: SalarieDesigne = legendes::SALARIE,
        le: Jour = dit("Remboursé le", "le jour du virement, AAAA-MM-JJ"),
        montant: Montant = dit("Montant", "le montant remboursé"),
    }
}

charge! {
    /// La charge de `trop-percu-oublier` : le remboursement tel qu'il est note.
    #[derive(Debug, Serialize)]
    pub(crate) struct ChargeTropPercuOublier {
        salarie: SalarieDesigne = legendes::SALARIE,
        le: Jour = dit("Remboursé le", "le jour du virement noté, AAAA-MM-JJ"),
        #[serde(serialize_with = "socle::grandeurs::ecrit::nombre_json::serialize")]
        montant: Montant = dit("Montant", "le montant noté"),
    }
}

/// A qui le geste « Remboursé le… » note son remboursement.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct ChargeDuSalarie {
    salarie: IdSalarie,
}

/// Ce que la boite de « Remboursé le… » montre d'abord : aujourd'hui, et ce qui reste a rendre.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct ValeursDuRemboursement {
    le: Jour,
    #[serde(serialize_with = "socle::grandeurs::ecrit::nombre_json::serialize")]
    montant: Montant,
}

pub(crate) type GesteRembourse = GesteDeRoute<ChargeDuSalarie, ValeursDuRemboursement, SansCharge>;

const REMBOURSE_LE: Affiche = Affiche::new("Remboursé le…");
const NOTER: Affiche = Affiche::new("Noter");
const RETIRER: Affiche = Affiche::new("Retirer");

/// Le geste « Remboursé le… » du salarie `salarie`, qui propose `reste`.
fn rembourse_le(ctx: &Contexte, salarie: &IdSalarie, reste: Montant) -> GesteRembourse {
    GesteDeRoute::avec_cases(
        Route::TropPercuRembourse,
        ChargeDuSalarie { salarie: salarie.clone() },
        REMBOURSE_LE,
        vec![cle!(ChargeTropPercuRembourse, le), cle!(ChargeTropPercuRembourse, montant)],
        ValeursDuRemboursement { le: ctx.aujourdhui, montant: reste },
        SansCharge {},
    )
    .parti_par(NOTER)
}

/// Les mois dont les paies ont ete corrigees a la baisse : « mars 2026, avril 2026 ».
fn origines(mois: &[Mois]) -> String {
    mois.iter().map(|m| m.libelle(Graphie::Accentuee)).collect::<Vec<_>>().join(", ")
}

/// CE QUE LA CARTE D'UN ENGAGEMENT EN SAISIE DIT DU TROP-PERCU DE SON SALARIE : sa phrase, le geste qui pose la ligne
/// « Trop-perçu retenu » au montant permis, et celui qui note un remboursement ; chacun seulement quand il sert.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct TropPercuDeLaCarte {
    phrase: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    retenir: Option<crate::mois::GesteSurLesLignes>,
    gestes: Vec<GesteRembourse>,
}

/// L'encart du trop-percu sur la carte de la paie `p` de `mois`, en saisie ; `None` : son salarie ne doit rien. Ce qui ne
/// se lit pas ne ferme pas la carte (`de_cote`) : l'Historique le dit.
pub(crate) fn de_la_carte(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, journal: &envois::journal::Journal, mois: Mois, p: &Paie) -> R<Option<TropPercuDeLaCarte>> {
    let salarie = &p.salarie.id;
    let lu = socle::echec::de_cote((|| {
        if !engagement::trop_percu::peut_en_devoir(ctx, salarie, &journal.departs)? {
            return Ok(None);
        }
        let porteurs = compagnie::etat_dsn::porteurs_des_corrections_de(ctx, journal, None, Some(salarie))?;
        let sauf = p.engagement.numero.as_ref().map(|n| (n, mois));
        Ok(engagement::trop_percu::trop_percus(ctx, compagnie, &journal.departs, &porteurs, Some(salarie), sauf)?.pop())
    })())?;
    let Some(t) = lu.flatten() else { return Ok(None) };
    let retenu = engagement::trop_percu::retenu_par(ctx, p)?;
    let avant = t.reste();
    if avant <= Montant::ZERO && retenu.est_nul() {
        return Ok(None);
    }
    let apres = avant - retenu;
    let recu = format!("Une paie passée ({}) a versé {} de trop", origines(&t.origines), euros(t.du));
    // Une limite qu'aucun texte ne donne encore a cette date : rien ne se retient ici (le calcul le refuserait).
    let au_plus = socle::echec::de_cote(engagement::trop_percu::plafond(p, p.pas.as_ref()))?.map(|m| m.min(avant)).filter(|m| *m > Montant::ZERO);
    let phrase = match (retenu.est_nul(), apres < Montant::ZERO, au_plus.is_none()) {
        (true, _, true) => format!("{} : il reste {} à rendre. Rien ne peut être retenu sur cette paie.", recu, euros(avant)),
        (true, _, false) => format!("{} : il reste {} à rendre.", recu, euros(avant)),
        (false, true, _) => format!("{} : il ne restait que {} à rendre. Baissez la ligne « Trop-perçu retenu ».", recu, euros(avant.max(Montant::ZERO))),
        (false, false, _) => format!("{} : après cette paie, il restera {} à rendre.", recu, euros(apres)),
    };
    let retenir = match au_plus.filter(|_| retenu.est_nul()) {
        Some(m) => Some(crate::mois::GesteSurLesLignes::retenir_le_trop_percu(ctx, mois, m)?),
        None => None,
    };
    let gestes = if apres > Montant::ZERO { vec![rembourse_le(ctx, salarie, apres)] } else { Vec::new() };
    Ok(Some(TropPercuDeLaCarte { phrase, retenir, gestes }))
}

/// UN TROP-PERCU DANS L'HISTORIQUE : son salarie, ce qu'il doit et ce qui en reste, s'il est solde, le geste qui note un
/// remboursement tant qu'il en reste ; et chaque remboursement note, avec le geste qui le retire.
pub(crate) struct TropPercuDeLHistorique {
    pub(crate) nom: String,
    pub(crate) dit: String,
    pub(crate) solde: bool,
    pub(crate) geste: Option<GesteRembourse>,
    pub(crate) rembourses: Vec<(String, GesteDeRoute<ChargeTropPercuOublier, SansCharge, SansCharge>)>,
}

/// Les trop-percus de la compagnie, tels que l'Historique les montre.
pub(crate) fn de_la_compagnie(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie) -> R<Vec<TropPercuDeLHistorique>> {
    let journal = envois::journal::lu(&ctx.racine)?;
    let porteurs = compagnie::etat_dsn::porteurs_des_corrections(ctx, &journal, None)?;
    Ok(engagement::trop_percu::trop_percus(ctx, compagnie, &journal.departs, &porteurs, None, None)?.iter().map(|t| en_rangs(ctx, t)).collect())
}

fn en_rangs(ctx: &Contexte, t: &TropPercu) -> TropPercuDeLHistorique {
    let reste = t.reste();
    let solde = reste <= Montant::ZERO;
    let mut dit = format!("{} de trop ({})", euros(t.du), origines(&t.origines));
    if !t.retenu.est_nul() {
        dit.push_str(&format!(" · {} retenus sur ses paies", euros(t.retenu)));
    }
    dit.push_str(&match () {
        _ if reste < Montant::ZERO => format!(" · {} rendus en plus, à lui verser", euros(reste.abs())),
        _ if solde => " · tout est rendu".to_string(),
        _ => format!(" · il reste {} à rendre", euros(reste)),
    });
    TropPercuDeLHistorique {
        nom: ctx.nomme(&t.salarie),
        dit,
        solde,
        geste: (!solde).then(|| rembourse_le(ctx, &t.salarie, reste)),
        rembourses: t
            .rembourses
            .iter()
            .map(|r| {
                let charge = ChargeTropPercuOublier { salarie: r.salarie.clone().into(), le: r.le, montant: r.montant };
                (format!("Remboursé le {} : {}", r.le.jj_mm_aaaa(), euros(r.montant)), GesteDeRoute::avec_cases(Route::TropPercuOublier, charge, RETIRER, Vec::new(), SansCharge {}, SansCharge {}))
            })
            .collect(),
    }
}

/// Ce que rendent les deux routes : leur phrase.
#[derive(Debug, Serialize)]
struct Note {
    phrase: Phrase,
}

impl Dite for Note {
    fn phrase(&self) -> &Phrase {
        &self.phrase
    }
}

/// Une route de ce module, branchee sur l'enveloppe.
pub fn route(porte: &Porte, charge: &Charge) -> R<Rendu> {
    let ctx = porte.ctx;
    match porte.route {
        Route::TropPercuRembourse => en_json(rembourser(ctx, charge.lire()?)?),
        Route::TropPercuOublier => en_json(oublier(ctx, charge.lire()?)?),
        autre => Err(crate::enveloppe::route_inconnue(autre.nom())),
    }
}

/// `trop-percu-rembourse` : note le remboursement. Un montant nul ou negatif, un jour a venir, se refusent.
fn rembourser(ctx: &Contexte, c: ChargeTropPercuRembourse) -> R<Note> {
    let salarie = ctx.cle_du_salarie(&c.salarie).map_err(|m| m.reclasser(Classe::Manque))?;
    if c.montant <= Montant::ZERO {
        return Err(socle::echec::erreur(Classe::Manque, "Le montant remboursé est plus grand que zéro."));
    }
    if c.le > ctx.aujourdhui {
        return Err(socle::echec::erreur(Classe::Manque, format!("Le {} n'est pas encore passé : notez le remboursement quand il est reçu.", c.le.jj_mm_aaaa())));
    }
    let montant = c.montant.au_centime();
    let mut r = Remboursements::lire(&ctx.racine)?;
    r.notes.push(Remboursement { salarie: salarie.clone(), le: c.le, montant, saisi_le: compagnie::maintenant(), qui: compagnie::INTERFACE.to_string() });
    r.ecrire(&ctx.racine)?;
    Ok(Note { phrase: socle::phrase!("Remboursement noté : {}, {}, le {}.", ctx.nomme(&salarie), euros(montant), c.le.jj_mm_aaaa()) })
}

/// `trop-percu-oublier` : retire le remboursement note de ce salarie, ce jour-la, de ce montant.
fn oublier(ctx: &Contexte, c: ChargeTropPercuOublier) -> R<Note> {
    let salarie = ctx.cle_du_salarie(&c.salarie).map_err(|m| m.reclasser(Classe::Manque))?;
    let mut r = Remboursements::lire(&ctx.racine)?;
    let i = r.notes.iter().position(|n| n.salarie == salarie && n.le == c.le && n.montant == c.montant).ok_or_else(|| {
        socle::echec::erreur(Classe::Manque, format!("Aucun remboursement de {} n'est noté le {} pour {}.", euros(c.montant), c.le.jj_mm_aaaa(), ctx.nomme(&salarie)))
    })?;
    r.notes.remove(i);
    r.ecrire(&ctx.racine)?;
    Ok(Note { phrase: Phrase::fixe("Remboursement retiré.") })
}
