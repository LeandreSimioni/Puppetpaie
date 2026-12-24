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
use engagement::stock::{AdresseDeLaCarte, SorteDeCarte};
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
        exemple: r#"{"salarie":"FULLER","le":"2026-11-02","montant":"120"}"#,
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
        exemple: r#"{"salarie":"FULLER","le":"2026-11-02","montant":"120"}"#,
        rend: "phrase (ce qui est retiré)",
        refus: &[MANQUE, OPERATION],
        acte: Acte::Ecrit,
        phrase: 0,
        // `historique-ecran` la rend en geste sur chaque remboursement noté.
        ecran: Ecran::Geste(Place::Historique),
    },
    Fiche {
        route: Route::TropPercuDejaVerse,
        geste: "Noter ce qu'une paie corrigée avant sa DSN avait déjà versé.",
        charge: &ChargeTropPercuDejaVerse::CHARGE,
        exemple: r#"{"mois":"2026-11","engagement":{"engagement":{"annee":2026,"rang":6},"mois":"2026-11","sorte":"engagement"},"montant":"1500"}"#,
        rend: "phrase (le montant noté)",
        refus: &[MANQUE, OPERATION],
        acte: Acte::Ecrit,
        phrase: 0,
        // La carte d'un engagement qu'on modifie la rend en geste, quand sa paie baisse ; la note se lit et se retire
        // dans l'Historique, la place de ce module.
        ecran: Ecran::Geste(Place::Historique),
    },
    Fiche {
        route: Route::TropPercuPasVerse,
        geste: "Répondre que l'ancien montant d'une paie corrigée n'a pas encore été versé.",
        charge: &ChargeTropPercuPasVerse::CHARGE,
        exemple: r#"{"mois":"2026-11","engagement":{"engagement":{"annee":2026,"rang":6},"mois":"2026-11","sorte":"engagement"}}"#,
        rend: "phrase (ce qui est noté)",
        refus: &[MANQUE, OPERATION],
        acte: Acte::Ecrit,
        phrase: 0,
        // La carte la rend en geste à côté de « Oui, déjà versé… », et la question disparaît.
        ecran: Ecran::Geste(Place::Historique),
    },
    Fiche {
        route: Route::TropPercuDejaVerseOublier,
        geste: "Retirer un montant déjà versé noté par erreur.",
        charge: &ChargeTropPercuDejaVerseOublier::CHARGE,
        exemple: r#"{"mois":"2026-11","engagement":{"engagement":{"annee":2026,"rang":6},"mois":"2026-11","sorte":"engagement"}}"#,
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
    /// La charge de `trop-percu-deja-verse` : le mois et la carte dont la paie se corrige, et ce qui en etait verse.
    #[derive(Debug)]
    struct ChargeTropPercuDejaVerse {
        mois: Mois = legendes::MOIS,
        engagement: AdresseDeLaCarte = crate::engagement::ADRESSE,
        montant: Montant = dit("Déjà versé", "le montant du virement déjà fait"),
    }
}

charge! {
    /// La charge de `trop-percu-pas-verse` : le mois de la paie dont on demande si l'ancien montant est parti, et sa carte.
    #[derive(Debug)]
    struct ChargeTropPercuPasVerse {
        mois: Mois = legendes::MOIS,
        engagement: AdresseDeLaCarte = crate::engagement::ADRESSE,
    }
}

/// Quelle paie notent les deux reponses (deja verse, pas encore) : son mois, et la carte qui le demande.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct ChargeDeLaCarteVersee {
    mois: Mois,
    engagement: AdresseDeLaCarte,
}

/// Ce que sa boite montre d'abord : ce que versait la paie d'avant.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct ValeursDuVerse {
    #[serde(serialize_with = "socle::grandeurs::ecrit::nombre_json::serialize")]
    montant: Montant,
}

charge! {
    /// La charge de `trop-percu-deja-verse-oublier` : le montant note, par sa paie.
    #[derive(Debug, Serialize)]
    pub(crate) struct ChargeTropPercuDejaVerseOublier {
        mois: Mois = legendes::MOIS,
        engagement: AdresseDeLaCarte = crate::engagement::ADRESSE,
    }
}

/// Ce que porte un geste de l'encart d'une carte.
#[derive(Debug, Clone, Serialize)]
#[serde(untagged)]
pub(crate) enum ChargeDeLEncart {
    Rembourse(ChargeDuSalarie),
    DejaVerse(ChargeDeLaCarteVersee),
}

/// Ce que ses cases montrent d'abord.
#[derive(Debug, Clone, Serialize)]
#[serde(untagged)]
pub(crate) enum ValeursDeLEncart {
    Rembourse(ValeursDuRemboursement),
    DejaVerse(ValeursDuVerse),
    /// Un geste sans case.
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
const DEJA_VERSE: Affiche = Affiche::new("Oui, déjà versé…");
const PAS_ENCORE_VERSE: Affiche = Affiche::new("Non, pas encore versé");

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

/// L'encart du trop-percu sur la carte de la paie `p` de `mois` ; `None` : son salarie ne doit rien. Ce qui ne
/// se lit pas ne ferme pas la carte : l'encart le dit, et ne propose pas de retenir sur un compte peut-etre faux.
fn de_la_carte(
    ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, journal: &envois::journal::Journal, mois: Mois, id: &AdresseDeLaCarte, p: &Paie, validee: bool,
) -> R<Option<TropPercuDeLaCarte>> {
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
    let tout_se_lit = t.deja_verses.iter().all(|(_, trop)| trop.is_some());
    if avant <= Montant::ZERO && retenu.est_nul() && tout_se_lit {
        return Ok(None);
    }
    if !tous.non_lus.is_empty() {
        return Ok(ne_se_lit_pas(&tous.non_lus.join(" ")));
    }
    if validee {
        // Une carte validee ne retient plus rien de neuf : elle dit ce qui reste du, et note un remboursement.
        let reste = avant - retenu;
        let concernee = t.origines.iter().any(|o| *o <= mois);
        return Ok((concernee && reste > Montant::ZERO).then(|| TropPercuDeLaCarte {
            phrase: format!("Trop-perçu ({}) : il reste {} à rendre.", origines(&t.origines), euros(reste)),
            retenir: None,
            gestes: vec![rembourse_le(ctx, salarie, reste).parmi(ChargeDeLEncart::Rembourse, ValeursDeLEncart::Rembourse, |c| c)],
        }));
    }
    // Une paie deja declaree, ou notee deja versee, est deja partie : on n'y retient plus rien.
    let versee = t.deja_verses.iter().any(|(d, _)| d.mois == mois && d.engagement == id.engagement)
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
                (Ok(m), _, true) if m.est_nul() => format!(" {}", engagement::trop_percu::pourquoi_rien(p)?),
                // Un acompte a deja pris ce qui restait a payer.
                (Ok(_), _, true) => " Rien ne reste à retenir sur cette paie.".to_string(),
                _ => String::new(),
            };
            format!("{} : il reste {} à rendre.{}", recu, euros(avant), rien)
        }
        (false, true) => format!("{} : il ne restait que {} à rendre. Baissez la ligne « Trop-perçu retenu ».", recu, euros(avant.max(Montant::ZERO))),
        (false, false) if apres.est_nul() => format!("{} : après cette paie, tout sera rendu.", recu),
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

/// LES ENCARTS DU TROP-PERCU D'UNE CARTE EN SAISIE. Celui de sa propre paie d'abord : quand elle change avant sa DSN, il
/// demande si l'ancien montant est deja parti ; note, il le dit. Et ce que son salarie doit de ses autres paies
/// (`de_la_carte`), sauf quand la note est de cette paie : son trop-percu se retient sur une paie suivante.
pub(crate) fn de_la_carte_en_saisie(
    ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, journal: &envois::journal::Journal, mois: Mois, id: &AdresseDeLaCarte, p: &Paie,
) -> R<Vec<TropPercuDeLaCarte>> {
    // Ce qui ne se lit pas ne demande rien ici : `de_la_carte` le dit.
    let notes = socle::echec::de_cote(NotesDesTropPercus::lire(&ctx.racine))?;
    if let Some(verse) = notes.as_ref().and_then(|n| n.deja_verse(&id.engagement, mois)).map(|d| d.montant) {
        let suite = match verse.cmp(&net_a_payer(p)) {
            std::cmp::Ordering::Greater => " Ce qu'elle verse de moins se retiendra sur une paie suivante.",
            std::cmp::Ordering::Less => " Les virements ne verseront que la différence.",
            std::cmp::Ordering::Equal => "",
        };
        let phrase = format!("{} déjà versés pour cette paie.{}", euros(verse), suite);
        let note = TropPercuDeLaCarte { phrase, retenir: None, gestes: Vec::new() };
        return Ok(std::iter::once(note).chain(des_mois_quittes(ctx, journal, mois, id, notes.as_ref())?).collect());
    }
    let demandee = socle::echec::de_cote(deja_versee(ctx, journal, mois, id, p, notes.as_ref()))?.flatten();
    Ok(demandee.into_iter().chain(des_mois_quittes(ctx, journal, mois, id, notes.as_ref())?).chain(de_la_carte(ctx, compagnie, journal, mois, id, p, false)?).collect())
}

/// LES ENCARTS D'UNE CARTE VALIDEE : la question de sa paie baissee ou passee d'un autre mois (`deja_versee`), celles des
/// mois que son engagement n'a plus (`des_mois_quittes`), tant que rien n'y repond, et ce que son salarie doit encore
/// (`de_la_carte`).
pub(crate) fn de_la_carte_validee(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, journal: &envois::journal::Journal, mois: Mois, id: &AdresseDeLaCarte, p: &Paie) -> R<Vec<TropPercuDeLaCarte>> {
    let Some(notes) = socle::echec::de_cote(NotesDesTropPercus::lire(&ctx.racine))? else { return Ok(Vec::new()) };
    let demandee = match notes.baissee(&id.engagement, mois).is_some() && notes.deja_verse(&id.engagement, mois).is_none() {
        true => socle::echec::de_cote(deja_versee(ctx, journal, mois, id, p, Some(&notes)))?.flatten(),
        false => None,
    };
    Ok(demandee.into_iter().chain(des_mois_quittes(ctx, journal, mois, id, Some(&notes))?).chain(de_la_carte(ctx, compagnie, journal, mois, id, p, true)?).collect())
}

/// La question, et ses deux reponses : `avant` est deja parti (la boite propose ce montant), ou pas encore.
fn question(mois: Mois, id: &AdresseDeLaCarte, avant: Montant, phrase: String) -> TropPercuDeLaCarte {
    let charge = || ChargeDeLEncart::DejaVerse(ChargeDeLaCarteVersee { mois, engagement: id.clone() });
    let oui = GesteDeRoute::avec_cases(
        Route::TropPercuDejaVerse,
        charge(),
        DEJA_VERSE,
        vec![cle!(ChargeTropPercuDejaVerse, montant)],
        ValeursDeLEncart::DejaVerse(ValeursDuVerse { montant: avant }),
        SansCharge {},
    )
    .parti_par(NOTER);
    let non = GesteDeRoute::avec_cases(Route::TropPercuPasVerse, charge(), PAS_ENCORE_VERSE, Vec::new(), ValeursDeLEncart::Rien(SansCharge {}), SansCharge {});
    TropPercuDeLaCarte { phrase, retenir: None, gestes: vec![oui, non] }
}

/// LES PAIES QUE L'ENGAGEMENT DE LA CARTE `id` N'A PLUS (un contrat raccourci), dans d'autres mois que `mois` : sa carte
/// demande si elles etaient deja versees, puisqu'elles n'ont plus la leur ; jusqu'a la DSN de leur mois, comme les autres.
fn des_mois_quittes(ctx: &Contexte, journal: &envois::journal::Journal, mois: Mois, id: &AdresseDeLaCarte, notes: Option<&NotesDesTropPercus>) -> R<Vec<TropPercuDeLaCarte>> {
    let mut out = Vec::new();
    for b in notes.into_iter().flat_map(|n| &n.baissees).filter(|b| id.sorte == SorteDeCarte::Engagement && b.engagement == id.engagement && b.mois != mois) {
        let repondu = notes.is_some_and(|n| n.deja_verse(&b.engagement, b.mois).is_some());
        // Ce qui ne se lit pas ne demande rien, et ne ferme pas la carte.
        let quitte = !repondu && socle::echec::de_cote(engagement::trop_percu::touche_encore(ctx, &b.engagement, b.mois))? == Some(false);
        if !quitte || socle::echec::de_cote(declarations::produire_regularisations::se_corrige_ailleurs(ctx, &journal.departs, b.mois))? != Some(false) {
            continue;
        }
        let phrase = format!(
            "La paie {} ({}) n'existe plus. A-t-elle déjà été versée ? Si oui, elle se retiendra sur une paie suivante.",
            socle::texte::de(&b.mois.libelle(Graphie::Accentuee)),
            euros(b.versait)
        );
        out.push(question(b.mois, id, b.versait, phrase));
    }
    Ok(out)
}

/// La question d'une paie qui baisse avant sa DSN, que sa derniere validation a changee, ou qui etait dans un autre mois
/// (`notes`, `PaieBaissee`) ; `None` : rien de cela, la compagnie a deja repondu non, ou son mois se corrige dans une DSN
/// suivante, qui dit elle-meme ce qui a ete verse (pas ce qui l'a ete sous un autre mois : cette question attend sa reponse).
fn deja_versee(
    ctx: &Contexte, journal: &envois::journal::Journal, mois: Mois, id: &AdresseDeLaCarte, p: &Paie, notes: Option<&NotesDesTropPercus>,
) -> R<Option<TropPercuDeLaCarte>> {
    if id.sorte != SorteDeCarte::Engagement {
        return Ok(None);
    }
    let maintenant = net_a_payer(p);
    let baissee = notes.and_then(|n| n.baissee(&id.engagement, mois));
    if let Some((b, etait_en)) = baissee.and_then(|b| b.etait_en.map(|m| (b, m))) {
        let phrase = format!(
            "Cette paie était dans le mois {} ({}). Ce montant a-t-il déjà été versé ? Si oui, ce qui est en trop se retiendra sur une paie suivante.",
            socle::texte::de(&etait_en.libelle(Graphie::Accentuee)),
            euros(b.versait)
        );
        return Ok(Some(question(mois, id, b.versait, phrase)));
    }
    // Repondu non sur son brouillon, ce que verse la paie validee n'est pas parti.
    let validee = match engagement::trop_percu::dite_pas_versee(ctx, &id.engagement, mois)? {
        true => None,
        false => engagement::trop_percu::net_valide(ctx, &id.engagement, mois)?,
    };
    let baissee = baissee.map(|b| b.versait);
    // Ce qu'une modification d'avant a garde d'abord : c'est ce qui a pu partir. Sinon, ce que verse la paie validee que le
    // brouillon baisse.
    let avant = match baissee {
        Some(b) => Some(b).filter(|m| *m != maintenant),
        None => validee.filter(|m| *m > maintenant),
    };
    let Some(avant) = avant else { return Ok(None) };
    if declarations::produire_regularisations::se_corrige_ailleurs(ctx, &journal.departs, mois)? {
        return Ok(None);
    }
    let suite = match avant > maintenant {
        true => "ce qui est en trop se retiendra sur une paie suivante",
        false => "les virements ne verseront que la différence",
    };
    let phrase = format!("Cette paie passe de {} à {}. L'ancien montant a-t-il déjà été versé ? Si oui, {}.", euros(avant), euros(maintenant), suite);
    Ok(Some(question(mois, id, avant, phrase)))
}

/// Ce que la paie `p` verse, son prelevement a la source retire.
fn net_a_payer(p: &Paie) -> Montant {
    match &p.pas {
        Some(v) => p.net_a_payer_verse() - v.impot_retenu(),
        None => p.net_a_payer_verse(),
    }
}

/// UN TROP-PERCU DANS L'HISTORIQUE : son salarie, ce qu'il doit et ce qui en reste, sa pastille, le geste qui note un
/// remboursement tant qu'il en reste ; et chaque remboursement ou montant deja verse note, avec le
/// geste qui le retire.
pub(crate) struct TropPercuDeLHistorique {
    pub(crate) nom: String,
    pub(crate) dit: String,
    pub(crate) pastille: Option<socle::ecran::Pastille>,
    pub(crate) geste: Option<GesteRembourse>,
    pub(crate) rembourses: Vec<(String, GesteDeRoute<ChargeTropPercuOublier, SansCharge, SansCharge>)>,
    pub(crate) deja_verses: Vec<(String, Option<GesteDeRoute<ChargeTropPercuDejaVerseOublier, SansCharge, SansCharge>>)>,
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
        true => "rien à rendre pour l'instant".to_string(),
        false => format!("{} de trop ({})", euros(t.du), origines(&t.origines)),
    };
    if !t.retenu.est_nul() {
        dit.push_str(&format!(" · {} retenus sur ses paies", euros(t.retenu)));
    }
    dit.push_str(&match () {
        _ if reste < Montant::ZERO => format!(" · {} rendus en plus, à lui verser", euros(reste.abs())),
        _ if solde && t.du.est_nul() => String::new(),
        _ if solde => " · tout est rendu".to_string(),
        _ => format!(" · il reste {} à rendre", euros(reste)),
    });
    TropPercuDeLHistorique {
        nom: ctx.nomme(&t.salarie),
        dit,
        // Une note dont la paie n'est pas encore corrigee ne doit rien : ni « à rendre », ni « rendu ».
        pastille: match (solde, t.du.est_nul()) {
            (true, true) => None,
            (true, false) => Some(socle::ecran::Pastille::de(socle::ecran::EtatDEcran::Fait, "rendu")),
            (false, _) => Some(socle::ecran::Pastille::de(socle::ecran::EtatDEcran::AFaire, "à rendre")),
        },
        geste: (!solde).then(|| rembourse_le(ctx, &t.salarie, reste)),
        deja_verses: t
            .deja_verses
            .iter()
            .map(|(d, trop)| {
                let charge = ChargeTropPercuDejaVerseOublier { mois: d.mois, engagement: AdresseDeLaCarte { engagement: d.engagement, mois: d.mois, sorte: SorteDeCarte::Engagement } };
                let geste = GesteDeRoute::avec_cases(Route::TropPercuDejaVerseOublier, charge, RETIRER, Vec::new(), SansCharge {}, SansCharge {});
                (format!("Déjà versé pour {} : {}", d.mois.libelle(Graphie::Accentuee), euros(d.montant)), trop.is_some_and(|m| t.se_retire(m)).then_some(geste))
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
    fn phrase(&self) -> Option<&Phrase> {
        Some(&self.phrase)
    }
}

/// Une route de ce module, branchee sur l'enveloppe.
pub fn route(porte: &Porte, charge: &Charge) -> R<Rendu> {
    let ctx = porte.ctx;
    match porte.route {
        Route::TropPercuRembourse => en_json(rembourser(ctx, charge.lire()?)?),
        Route::TropPercuOublier => en_json(oublier(ctx, charge.lire()?)?),
        Route::TropPercuDejaVerse => en_json(deja_verse(ctx, charge.lire()?)?),
        Route::TropPercuPasVerse => en_json(pas_verse(ctx, charge.lire()?)?),
        Route::TropPercuDejaVerseOublier => en_json(oublier_deja_verse(ctx, &engagement::variables::variables_de_la_compagnie(&ctx.lu), charge.lire()?)?),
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

/// `trop-percu-deja-verse` : note ce que la paie de cette carte avait deja verse. Se refuse : un montant nul ou negatif, un
/// engagement jamais valide, un montant deja note, un mois qui se corrige dans une DSN suivante (elle dit elle-meme ce qui a
/// ete verse), sauf d'une paie baissee avant cette DSN (`PaieBaissee`) : la DSN n'a connu que la paie baissee.
fn deja_verse(ctx: &Contexte, c: ChargeTropPercuDejaVerse) -> R<Note> {
    let manque = |phrase: String| socle::echec::erreur(Classe::Manque, phrase);
    let o = engagement::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.a_l_adresse(c.engagement.mois, &c.engagement).map_err(|m| m.reclasser(Classe::Manque))?;
    if c.montant <= Montant::ZERO {
        return Err(manque("Le montant déjà versé est plus grand que zéro.".into()));
    }
    let Some(salarie) = o.carte().salarie.clone().filter(|_| o.carte().numero.is_some()) else {
        return Err(manque("Cet engagement n'a jamais été validé : validez-le d'abord.".into()));
    };
    let mut r = NotesDesTropPercus::lire(&ctx.racine)?;
    let gardee = r.baissee(&c.engagement.engagement, c.mois).is_some();
    // Un autre mois que celui de la carte : seulement celui d'une paie que son engagement n'a plus.
    if !gardee && c.mois != c.engagement.mois {
        return Err(manque(format!("Aucune paie {} n'a été corrigée pour cet engagement.", socle::texte::de(&c.mois.libelle(Graphie::Accentuee)))));
    }
    if !gardee && declarations::produire_regularisations::se_corrige_ailleurs(ctx, &envois::journal::lu(&ctx.racine)?.departs, c.mois)? {
        return Err(manque(format!("La DSN {} est partie : validez la paie corrigée, son trop-perçu se compte tout seul.", socle::texte::de(&c.mois.libelle(Graphie::Accentuee)))));
    }
    if let Some(d) = r.deja_verse(&c.engagement.engagement, c.mois) {
        return Err(manque(format!("{} sont déjà notés versés pour cette paie : retirez-les dans l'Historique pour noter un autre montant.", euros(d.montant))));
    }
    let montant = c.montant.au_centime();
    r.deja_verses.push(DejaVerse { salarie: salarie.clone(), engagement: c.engagement.engagement, mois: c.mois, montant, saisi_le: compagnie::maintenant(), qui: compagnie::INTERFACE.to_string() });
    r.ecrire(&ctx.racine)?;
    Ok(Note { phrase: socle::phrase!("Noté : {} déjà versés à {} pour {}.", euros(montant), ctx.nomme(&salarie), c.mois.libelle(Graphie::Accentuee)) })
}

/// `trop-percu-pas-verse` : l'ancien montant de cette paie n'est pas parti ; sa carte ne le demande plus
/// (`engagement::trop_percu::pas_verse`).
fn pas_verse(ctx: &Contexte, c: ChargeTropPercuPasVerse) -> R<Note> {
    let o = engagement::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.a_l_adresse(c.engagement.mois, &c.engagement).map_err(|m| m.reclasser(Classe::Manque))?;
    let change = engagement::trop_percu::pas_verse(ctx, &o, &c.engagement, c.mois)?;
    Ok(Note { phrase: Phrase::fixe(if change { "Noté : l'ancien montant n'a pas été versé." } else { crate::enveloppe::RIEN_N_A_CHANGE }) })
}

/// `trop-percu-deja-verse-oublier` : retire le montant note de cette paie. Se refuse une fois son trop-percu retenu ou
/// rembourse (`TropPercu::se_retire`).
fn oublier_deja_verse(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, c: ChargeTropPercuDejaVerseOublier) -> R<Note> {
    let mut r = NotesDesTropPercus::lire(&ctx.racine)?;
    let Some(note) = r.deja_verse(&c.engagement.engagement, c.mois).cloned() else {
        return Err(socle::echec::erreur(Classe::Manque, format!("Aucun montant déjà versé n'est noté pour cet engagement en {}.", c.mois.libelle(Graphie::Accentuee))));
    };
    let journal = envois::journal::lu(&ctx.racine)?;
    let porteurs = compagnie::etat_dsn::porteurs_des_corrections_de(ctx, &journal, None, Some(&note.salarie))?;
    let tous = engagement::trop_percu::trop_percus(ctx, compagnie, &journal.departs, &porteurs, Some(&note.salarie), None)?;
    let jugee = tous.de_chacun.iter().find_map(|t| t.deja_verses.iter().find(|(d, _)| *d == note).and_then(|(_, trop)| trop.map(|m| t.se_retire(m))));
    let Some(se_retire) = jugee else {
        return Err(socle::echec::erreur(Classe::Manque, format!("Ce montant ne peut pas encore se retirer. {}", tous.non_lus.join(" "))));
    };
    if !se_retire {
        return Err(socle::echec::erreur(Classe::Manque, format!("{} a déjà rendu ce trop-perçu : retirez d'abord sa retenue ou son remboursement.", ctx.nomme(&note.salarie))));
    }
    r.deja_verses.retain(|d| *d != note);
    r.ecrire(&ctx.racine)?;
    Ok(Note { phrase: Phrase::fixe("Montant déjà versé retiré.") })
}
