//! LE TROP-PERCU D'UN SALARIE, a l'ecran (`engagement::trop_percu`) : l'encart de sa carte en saisie, qui propose de le
//! retenir ; ses rangs dans l'Historique ; et les routes de ce que la compagnie en note (un remboursement par
//! virement, un ancien montant deja verse).

use serde::Serialize;

use crate::catalogue::{Acte, Affiche, Ecran, Fiche, Place, Route, MANQUE, OPERATION};
use crate::declaration::{charge, cle, dit, legendes};
use crate::enveloppe::{en_json, Charge, Dite, Phrase, Porte, Rendu};
use crate::imprevus::GesteDeRoute;
use crate::SansCharge;
use droit::contexte::{Contexte, IdSalarie, SalarieDesigne};
use engagement::calcul::Paie;
use engagement::numeros::NumeroContrat;
use engagement::stock::AdresseDeLaCarte;
use engagement::trop_percu::{DejaVerse, NotesDesTropPercus, Remboursement, TropPercu};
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
    Fiche {
        route: Route::TropPercuDejaVerse,
        geste: "Noter qu'une paie corrigée avant sa DSN avait déjà été versée à son ancien montant.",
        charge: &ChargeTropPercuDejaVerse::CHARGE,
        exemple: r#"{"mois":"2026-11","engagement":{"engagement":{"annee":2026,"rang":6},"mois":"2026-11","sorte":"engagement"}}"#,
        rend: "phrase (le montant noté)",
        refus: &[MANQUE, OPERATION],
        acte: Acte::Ecrit,
        phrase: 0,
        // La carte d'un engagement dont la paie vient d'être corrigée à la baisse la rend en geste.
        ecran: Ecran::Geste(Place::Paie),
    },
    Fiche {
        route: Route::TropPercuDejaVerseOublier,
        geste: "Retirer un montant déjà versé noté par erreur.",
        charge: &ChargeTropPercuDejaVerseOublier::CHARGE,
        exemple: r#"{"salarie":"FULLER","mois":"2026-11","numero":"FU1.26.01"}"#,
        rend: "phrase (ce qui est retiré)",
        refus: &[MANQUE, OPERATION],
        acte: Acte::Ecrit,
        phrase: 0,
        // `historique-ecran` la rend en geste sur chaque montant noté.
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

charge! {
    /// La charge de `trop-percu-deja-verse` : le mois et la carte dont la paie a ete corrigee.
    #[derive(Debug, Clone, Serialize)]
    pub(crate) struct ChargeTropPercuDejaVerse {
        mois: Mois = legendes::MOIS,
        engagement: AdresseDeLaCarte = crate::engagement::ADRESSE,
    }
}

charge! {
    /// La charge de `trop-percu-deja-verse-oublier` : le montant note, par sa paie.
    #[derive(Debug, Serialize)]
    pub(crate) struct ChargeTropPercuDejaVerseOublier {
        salarie: SalarieDesigne = legendes::SALARIE,
        mois: Mois = legendes::MOIS,
        numero: NumeroContrat = dit("Numéro du contrat", "le numéro du contrat payé"),
    }
}

/// Ce que porte un geste de l'encart d'une carte.
#[derive(Debug, Clone, Serialize)]
#[serde(untagged)]
pub(crate) enum ChargeDeLEncart {
    Rembourse(ChargeDuSalarie),
    DejaVerse(ChargeTropPercuDejaVerse),
}

/// Ce que ses cases montrent d'abord.
#[derive(Debug, Clone, Serialize)]
#[serde(untagged)]
pub(crate) enum ValeursDeLEncart {
    Rembourse(ValeursDuRemboursement),
    Rien(SansCharge),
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
const DEJA_VERSE: Affiche = Affiche::new("L'ancien montant a déjà été versé");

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

/// CE QUE DES PERSONNES A CHARGE CHANGENT a la retenue `retenue` de la paie `p` (R3252-3 : elles baissent la part
/// saisissable, « sur justification présentée par l'intéressé ») : la limite, pour chaque nombre d'une a quatre qui la fait
/// passer sous elle. Vide quand aucun ne la change.
fn avec_des_personnes_a_charge(p: &Paie, retenue: Montant) -> R<String> {
    let mut dites = Vec::new();
    for n in 1..=4 {
        let Some(au_plus) = socle::echec::de_cote(engagement::trop_percu::plafond(p, p.pas.as_ref(), n))? else { continue };
        if au_plus < retenue {
            dites.push(format!("{} au plus pour {}", euros(au_plus), socle::ecran::compte(n, "personne", "personnes")));
        }
    }
    Ok(match dites.is_empty() {
        true => String::new(),
        false => format!(" S'il justifie de personnes à charge (enfants, conjoint ou parent sans ressources), baissez le montant : {}.", dites.join(", ")),
    })
}

/// CE QUE LA CARTE D'UN ENGAGEMENT EN SAISIE DIT DU TROP-PERCU DE SON SALARIE : sa phrase, le geste qui pose la ligne
/// « Trop-perçu retenu » au montant permis, et celui qui note un remboursement ; chacun seulement quand il sert.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct TropPercuDeLaCarte {
    phrase: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    retenir: Option<crate::mois::GesteSurLesLignes>,
    gestes: Vec<GesteDeRoute<ChargeDeLEncart, ValeursDeLEncart, SansCharge>>,
}

/// L'encart du trop-percu sur la carte de la paie `p` de `mois`, en saisie ; `None` : son salarie ne doit rien. Ce qui ne
/// se lit pas ne ferme pas la carte : l'encart le dit, et ne propose pas de retenir sur un compte peut-etre faux.
pub(crate) fn de_la_carte(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, journal: &envois::journal::Journal, mois: Mois, p: &Paie) -> R<Option<TropPercuDeLaCarte>> {
    let salarie = &p.salarie.id;
    let lu = socle::echec::ou_son_refus((|| {
        if !engagement::trop_percu::peut_en_devoir(ctx, salarie, &journal.departs)? {
            return Ok(None);
        }
        let porteurs = compagnie::etat_dsn::porteurs_des_corrections_de(ctx, journal, None, Some(salarie))?;
        let sauf = p.engagement.numero.as_ref().map(|n| (n, mois));
        engagement::trop_percu::trop_percus(ctx, compagnie, &journal.departs, &porteurs, Some(salarie), sauf).map(Some)
    })())?;
    let ne_se_lit_pas = |phrases: &str| Some(TropPercuDeLaCarte { phrase: format!("Le trop-perçu de ce salarié ne se lit pas en entier : {}", phrases), retenir: None, gestes: Vec::new() });
    let tous = match lu {
        Ok(Some(t)) => t,
        Ok(None) => return Ok(None),
        Err(e) => return Ok(ne_se_lit_pas(&e.phrase)),
    };
    let Some(t) = tous.de_chacun.first() else { return Ok(None) };
    let retenu = engagement::trop_percu::retenu_par(ctx, p)?;
    let avant = t.reste();
    if avant <= Montant::ZERO && retenu.est_nul() {
        return Ok(None);
    }
    if !tous.non_lus.is_empty() {
        return Ok(ne_se_lit_pas(&tous.non_lus.join(" ")));
    }
    // Une paie deja declaree, ou notee deja versee, est deja partie : on n'y retient plus rien.
    let versee = t.deja_verses.iter().any(|d| d.mois == mois && Some(&d.numero) == p.engagement.numero.as_ref())
        || declarations::produire_regularisations::se_corrige_ailleurs(ctx, &journal.departs, mois)?;
    let apres = avant - retenu;
    let recu = match t.origines.len() {
        1 => format!("Une paie passée ({}) a versé {} de trop", origines(&t.origines), euros(t.du)),
        _ => format!("Des paies passées ({}) ont versé {} de trop", origines(&t.origines), euros(t.du)),
    };
    // Une limite que le bareme livre n'a pas : rien ne se retient ici (le calcul le refuserait), et la phrase le dit. Un
    // acompte deja retire du net ne laisse retenir que ce qui reste a payer.
    let limite = socle::echec::ou_son_refus(engagement::trop_percu::plafond(p, p.pas.as_ref(), 0))?;
    let au_plus = match (&limite, versee) {
        (Ok(m), false) => Some((*m).min(avant).min(net_a_payer(p) + retenu)).filter(|m| *m > Montant::ZERO),
        _ => None,
    };
    let phrase = match (retenu.est_nul(), apres < Montant::ZERO) {
        (true, _) => {
            let rien = match (&limite, versee, au_plus.is_none()) {
                (_, true, _) => " Cette paie est déjà versée : retenez-le sur une paie suivante.".to_string(),
                (Err(e), _, _) => format!(" {}", e.phrase),
                (Ok(_), _, true) => " Rien ne peut être retenu sur cette paie.".to_string(),
                _ => String::new(),
            };
            format!("{} : il reste {} à rendre.{}", recu, euros(avant), rien)
        }
        (false, true) => format!("{} : il ne restait que {} à rendre. Baissez la ligne « Trop-perçu retenu ».", recu, euros(avant.max(Montant::ZERO))),
        (false, false) => format!("{} : après cette paie, il restera {} à rendre.", recu, euros(apres)),
    };
    let retenue_ici = match retenu.est_nul() {
        true => au_plus,
        false => Some(retenu),
    };
    let phrase = match retenue_ici {
        Some(m) => format!("{}{}", phrase, avec_des_personnes_a_charge(p, m)?),
        None => phrase,
    };
    let retenir = match au_plus.filter(|_| retenu.est_nul()) {
        Some(m) => Some(crate::mois::GesteSurLesLignes::retenir_le_trop_percu(ctx, mois, m)?),
        None => None,
    };
    let gestes = if apres > Montant::ZERO { vec![rembourse_le(ctx, salarie, apres).parmi(ChargeDeLEncart::Rembourse, ValeursDeLEncart::Rembourse, |c| c)] } else { Vec::new() };
    Ok(Some(TropPercuDeLaCarte { phrase, retenir, gestes }))
}

/// UNE PAIE CORRIGEE A LA BAISSE AVANT SA DSN, sur sa carte (`en_modification`, ou validee de nouveau) : l'encart demande si
/// l'ancien montant est deja verse ; note, il dit ce qui sera a rendre. `None` : la paie ne baisse pas, ou son mois se
/// corrige dans une DSN suivante, qui dit elle-meme ce qui a ete verse. Ce qui ne se lit pas n'y demande rien.
pub(crate) fn deja_verse_de_la_carte(
    ctx: &Contexte, journal: &envois::journal::Journal, mois: Mois, id: &AdresseDeLaCarte, p: &Paie, en_modification: bool,
) -> R<Option<TropPercuDeLaCarte>> {
    let lu = socle::echec::de_cote((|| {
        let Some(numero) = p.engagement.numero.as_ref() else { return Ok(None) };
        let salarie = &p.salarie.id;
        let Some(o) = engagement::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.du_contrat(salarie, numero)? else { return Ok(None) };
        let note = engagement::trop_percu::NotesDesTropPercus::lire(&ctx.racine)?.deja_verse(salarie, numero, mois).map(|d| d.montant);
        let avant = match note {
            Some(m) => Some(m),
            None => engagement::trop_percu::net_d_avant(ctx, &o, mois, en_modification)?,
        };
        let Some(avant) = avant.filter(|m| *m > net_a_payer(p)) else { return Ok(None) };
        match declarations::produire_regularisations::se_corrige_ailleurs(ctx, &journal.departs, mois)? {
            true => Ok(None),
            false => Ok(Some((avant, note.is_some()))),
        }
    })())?;
    let Some((avant, note)) = lu.flatten() else { return Ok(None) };
    let maintenant = net_a_payer(p);
    if note {
        // Validee, son trop-percu se dit par `de_la_carte` sur les paies suivantes et dans l'Historique.
        let phrase = format!("{} déjà versés pour cette paie, {} à présent : {} à rendre, à retenir sur une paie suivante.", euros(avant), euros(maintenant), euros(avant - maintenant));
        return Ok(Some(TropPercuDeLaCarte { phrase, retenir: None, gestes: Vec::new() }));
    }
    let phrase = format!("Cette paie passe de {} à {}. Si l'ancien montant est déjà parti, dites-le : les {} de trop se retiendront sur une paie suivante.", euros(avant), euros(maintenant), euros(avant - maintenant));
    let geste = GesteDeRoute::avec_cases(
        Route::TropPercuDejaVerse,
        ChargeDeLEncart::DejaVerse(ChargeTropPercuDejaVerse { mois, engagement: id.clone() }),
        DEJA_VERSE,
        Vec::new(),
        ValeursDeLEncart::Rien(SansCharge {}),
        SansCharge {},
    );
    Ok(Some(TropPercuDeLaCarte { phrase, retenir: None, gestes: vec![geste] }))
}

/// Ce que la paie `p` verse, son prelevement a la source retire.
fn net_a_payer(p: &Paie) -> Montant {
    match &p.pas {
        Some(v) => p.net_a_payer_verse() - v.impot_retenu(),
        None => p.net_a_payer_verse(),
    }
}

/// UN TROP-PERCU DANS L'HISTORIQUE : son salarie, ce qu'il doit et ce qui en reste, s'il est solde, le geste qui note un
/// remboursement tant qu'il en reste ; et chaque remboursement ou montant deja verse note, avec le
/// geste qui le retire.
pub(crate) struct TropPercuDeLHistorique {
    pub(crate) nom: String,
    pub(crate) dit: String,
    pub(crate) solde: bool,
    pub(crate) geste: Option<GesteRembourse>,
    pub(crate) rembourses: Vec<(String, GesteDeRoute<ChargeTropPercuOublier, SansCharge, SansCharge>)>,
    pub(crate) deja_verses: Vec<(String, GesteDeRoute<ChargeTropPercuDejaVerseOublier, SansCharge, SansCharge>)>,
}

/// Les trop-percus de la compagnie, tels que l'Historique les montre, et ce qui ne s'en est pas lu.
pub(crate) fn de_la_compagnie(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie) -> R<(Vec<TropPercuDeLHistorique>, Vec<String>)> {
    let journal = envois::journal::lu(&ctx.racine)?;
    let porteurs = compagnie::etat_dsn::porteurs_des_corrections(ctx, &journal, None)?;
    let tous = engagement::trop_percu::trop_percus(ctx, compagnie, &journal.departs, &porteurs, None, None)?;
    Ok((tous.de_chacun.iter().map(|t| en_rangs(ctx, t)).collect(), tous.non_lus))
}

fn en_rangs(ctx: &Contexte, t: &TropPercu) -> TropPercuDeLHistorique {
    let reste = t.reste();
    let solde = reste <= Montant::ZERO;
    let mut dit = match t.du.est_nul() {
        true => "aucune paie versée en trop".to_string(),
        false => format!("{} de trop ({})", euros(t.du), origines(&t.origines)),
    };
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
        deja_verses: t
            .deja_verses
            .iter()
            .map(|d| {
                let charge = ChargeTropPercuDejaVerseOublier { salarie: d.salarie.clone().into(), mois: d.mois, numero: d.numero.clone() };
                (format!("Déjà versé pour {} : {}", d.mois.libelle(Graphie::Accentuee), euros(d.montant)), GesteDeRoute::avec_cases(Route::TropPercuDejaVerseOublier, charge, RETIRER, Vec::new(), SansCharge {}, SansCharge {}))
            })
            .collect(),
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

/// Ce que rendent ces routes : leur phrase.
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
        Route::TropPercuDejaVerse => en_json(deja_verse(ctx, charge.lire()?)?),
        Route::TropPercuDejaVerseOublier => en_json(oublier_deja_verse(ctx, charge.lire()?)?),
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
    let mut r = NotesDesTropPercus::lire(&ctx.racine)?;
    r.rembourses.push(Remboursement { salarie: salarie.clone(), le: c.le, montant, saisi_le: compagnie::maintenant(), qui: compagnie::INTERFACE.to_string() });
    r.ecrire(&ctx.racine)?;
    Ok(Note { phrase: socle::phrase!("Remboursement noté : {}, {}, le {}.", ctx.nomme(&salarie), euros(montant), c.le.jj_mm_aaaa()) })
}

/// `trop-percu-oublier` : retire le remboursement note de ce salarie, ce jour-la, de ce montant.
fn oublier(ctx: &Contexte, c: ChargeTropPercuOublier) -> R<Note> {
    let salarie = ctx.cle_du_salarie(&c.salarie).map_err(|m| m.reclasser(Classe::Manque))?;
    let mut r = NotesDesTropPercus::lire(&ctx.racine)?;
    let i = r.rembourses.iter().position(|n| n.salarie == salarie && n.le == c.le && n.montant == c.montant).ok_or_else(|| {
        socle::echec::erreur(Classe::Manque, format!("Aucun remboursement de {} n'est noté le {} pour {}.", euros(c.montant), c.le.jj_mm_aaaa(), ctx.nomme(&salarie)))
    })?;
    r.rembourses.remove(i);
    r.ecrire(&ctx.racine)?;
    Ok(Note { phrase: Phrase::fixe("Remboursement retiré.") })
}

/// `trop-percu-deja-verse` : note le net que la paie de cette carte versait avant d'etre corrigee. Se refuse : une carte sans
/// paie d'avant, un montant deja note.
fn deja_verse(ctx: &Contexte, c: ChargeTropPercuDejaVerse) -> R<Note> {
    let manque = |phrase: String| socle::echec::erreur(Classe::Manque, phrase);
    let o = engagement::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?
        .a_l_adresse(c.mois, &c.engagement)
        .map_err(|m| m.reclasser(Classe::Manque))?;
    let (Some(salarie), Some(numero)) = (o.carte().salarie.clone(), o.carte().numero.clone()) else {
        return Err(manque("Cet engagement n'est pas validé : rien n'a pu en être versé.".into()));
    };
    let mut r = NotesDesTropPercus::lire(&ctx.racine)?;
    if let Some(d) = r.deja_verse(&salarie, &numero, c.mois) {
        return Err(manque(format!("{} sont déjà notés versés pour cette paie. L'Historique permet de le retirer.", euros(d.montant))));
    }
    let montant = engagement::trop_percu::net_d_avant(ctx, &o, c.mois, o.brut.brouillon.is_some())?
        .ok_or_else(|| manque("Cette paie n'a pas d'ancien montant : elle n'a pas été corrigée.".into()))?;
    r.deja_verses.push(DejaVerse { salarie: salarie.clone(), numero, mois: c.mois, montant, saisi_le: compagnie::maintenant(), qui: compagnie::INTERFACE.to_string() });
    r.ecrire(&ctx.racine)?;
    Ok(Note { phrase: socle::phrase!("Noté : {} déjà versés à {} pour {}.", euros(montant), ctx.nomme(&salarie), c.mois.libelle(Graphie::Accentuee)) })
}

/// `trop-percu-deja-verse-oublier` : retire le montant note de cette paie.
fn oublier_deja_verse(ctx: &Contexte, c: ChargeTropPercuDejaVerseOublier) -> R<Note> {
    let salarie = ctx.cle_du_salarie(&c.salarie).map_err(|m| m.reclasser(Classe::Manque))?;
    let mut r = NotesDesTropPercus::lire(&ctx.racine)?;
    let combien = r.deja_verses.len();
    r.deja_verses.retain(|d| !(d.salarie == salarie && d.numero == c.numero && d.mois == c.mois));
    if r.deja_verses.len() == combien {
        return Err(socle::echec::erreur(Classe::Manque, format!("Aucun montant déjà versé n'est noté pour {} en {}.", ctx.nomme(&salarie), c.mois.libelle(Graphie::Accentuee))));
    }
    r.ecrire(&ctx.racine)?;
    Ok(Note { phrase: Phrase::fixe("Montant déjà versé retiré.") })
}
