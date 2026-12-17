//! CE QUE LES FICHES D'UNE COMPAGNIE PORTENT ET QUE LE MOTEUR NE LIT PAS (`droit::fiche::NonLu` : une valeur datee
//! illisible, une cle que la forme ne connait pas) : la compagnie s'ouvre (`mur::lire_fiche_posee`) ; une valeur
//! illisible, la compagnie la saisit de nouveau, et rien ne se calcule d'ici la (`crate::redire`) ; une cle inconnue se
//! garde et ne dit rien. L'editeur l'apprend, EN SILENCE, par le journal des incidents (`compagnie::incidents`), pour que
//! le lecteur de la case apprenne l'ecriture qu'il ne connait pas, comme un document que l'import n'a pas lu
//! (`importation::incident`).
//!
//! UN INCIDENT PAR SORTE DE FICHE ET PAR CASE (ou cle inconnue) : son genre ne dit que cela, et un genre deja au journal
//! ne se note plus. CE QUI PART : la sorte de fiche, la case ou la cle inconnue, le rang de la valeur datee ; d'une
//! valeur illisible, ce qui est ecrit et ce que son type a dit en la refusant. Une valeur qui peut designer une personne
//! (`fiches::parties_a_masquer` : un texte, un NIR, un IBAN, un SIRET, des chiffres, un courriel, la case ou une partie
//! d'une case faite de parties ou de rangees) part reduite a sa forme (`masque` : toute lettre en `X`, tout chiffre en
//! `9`, la ponctuation et la longueur gardees), et de son refus la seule categorie (sa phrase peut citer la valeur). Un
//! jour, un mois, un montant, un taux, un nombre, un choix, un oui-non partent tels qu'ecrits, avec la phrase de leur
//! refus : la valeur y est la cause, et ne designe personne. Jamais la cle de la fiche, qui ne dit rien du lecteur.

use std::borrow::Cow;
use std::collections::BTreeSet;

use compagnie::incidents;
use droit::contexte::Contexte;
use droit::fiche::NonLu;
use socle::forme::{RefusDuType, ValeurIllisible};

/// L'endroit, dans le journal des incidents.
const OU: &str = "fiches";

/// Ce que l'incident dit d'une chose non lue : la sorte de fiche, la case (ou la cle inconnue) et le rang de la valeur
/// datee. D'une valeur illisible, ce que son type a dit en la refusant (`refus`), le genre JSON de ce qui est ecrit
/// (`ecrit` : texte, nombre, liste…) et ce qui est ecrit (`valeur`, ce qui peut designer une personne reduit a sa forme).
#[derive(serde::Serialize)]
struct CeQuiPart<'a> {
    fiche: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    case: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    rang: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    cle_inconnue: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    refus: Option<RefusQuiPart<'a>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    ecrit: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    valeur: Option<Cow<'a, ValeurIllisible>>,
}

/// CE QUE LE TYPE D'UNE CASE A DIT EN REFUSANT SA VALEUR, tel qu'il part : entier (sa categorie et la phrase de serde),
/// ou, d'une valeur qui peut designer une personne, sa seule categorie.
#[derive(serde::Serialize)]
#[serde(untagged)]
enum RefusQuiPart<'a> {
    Entier(&'a RefusDuType),
    Categorie { categorie: &'static str },
}

/// La valeur illisible `valeur` et le refus de son type, tels qu'ils partent : tels quels si rien n'y peut designer une
/// personne ; sinon chaque partie qui le peut (`a_masquer`, ses chemins dans la valeur) reduite a sa forme, et du refus
/// la categorie seule.
fn ce_qui_part<'a>(valeur: &'a ValeurIllisible, a_masquer: &[Vec<&'static str>]) -> (RefusQuiPart<'a>, Cow<'a, ValeurIllisible>) {
    match a_masquer.is_empty() {
        true => (RefusQuiPart::Entier(valeur.refus_du_type()), Cow::Borrowed(valeur)),
        false => (
            RefusQuiPart::Categorie { categorie: valeur.refus_du_type().categorie() },
            Cow::Owned(valeur.aux_textes_changes(a_masquer, &crate::masque::masquer)),
        ),
    }
}

/// A CHAQUE GESTE SUR UNE COMPAGNIE : chaque (sorte de fiche, case) que ses fiches portent et ne lisent pas
/// (`Contexte::non_lus`), une fois au journal des incidents, puis l'envoi ordinaire. Rien ne refuse le geste : un journal
/// qui ne se lit pas, ou un incident qui ne s'ecrit pas, se dit et le geste continue (comme `importation::incident`).
/// La table des fiches qui ne dit pas ce qu'une case porte (`fiches::parties_a_masquer`) est une panne : elle se note comme telle, et la valeur
/// de cette case ne part pas.
pub(crate) fn noter(ctx: &Contexte) {
    let non_lus = ctx.non_lus();
    if non_lus.is_empty() {
        return;
    }
    let deja: BTreeSet<incidents::CleDIncident> = match incidents::lire(&ctx.racine) {
        Ok(lignes) => lignes.iter().map(|l| l.empreinte.clone()).collect(),
        Err(e) => {
            eprintln!("Le journal des incidents ne se lit pas : ce que les fiches ne lisent pas ne s'y note pas : {}", e.en_lignes());
            return;
        }
    };
    let mut vus: BTreeSet<String> = BTreeSet::new();
    let mut notes = 0;
    for n in &non_lus {
        let fiche = n.fiche().nom().nom();
        let a_masquer = match n {
            NonLu::Valeur { case, .. } => match crate::fiches::parties_a_masquer(n.fiche().nom(), *case) {
                Ok(l) => l,
                Err(e) => {
                    match incidents::depuis_exception(&ctx.racine, e.classe, &e.phrase, None, OU, e.a_part.as_ref(), Some(&e.ne), None) {
                        Ok(Some(_)) => notes += 1,
                        Ok(None) => {}
                        Err(e) => eprintln!("La table des fiches ne se lit pas, et sa panne ne se note pas au journal des incidents : {}", e.en_lignes()),
                    }
                    continue;
                }
            },
            NonLu::Cle { .. } => Vec::new(),
        };
        let (genre, resume, part) = match n {
            NonLu::Valeur { case, rang, valeur, .. } => {
                let (refus, ecrite) = ce_qui_part(valeur, &a_masquer);
                (
                    format!("valeur illisible : fiche {}, case {}", fiche, case),
                    format!("Une valeur de la case {} d'une fiche {} ne se lit pas : la compagnie la saisit de nouveau, rien ne se calcule d'ici là.", case, fiche),
                    CeQuiPart { fiche, case: Some(case.to_string()), rang: Some(*rang), cle_inconnue: None, refus: Some(refus), ecrit: Some(valeur.genre()), valeur: Some(ecrite) },
                )
            }
            NonLu::Cle { cle, .. } => (
                format!("clé inconnue : fiche {}, {}", fiche, cle),
                format!("Une fiche {} porte la clé {}, que sa forme ne connaît pas : gardée, elle ne dit rien.", fiche, cle),
                CeQuiPart { fiche, case: None, rang: None, cle_inconnue: Some(cle), refus: None, ecrit: None, valeur: None },
            ),
        };
        if !vus.insert(genre.clone()) || deja.contains(&incidents::empreinte(incidents::LOGICIEL, OU, &genre)) {
            continue;
        }
        let note = incidents::Note { nature: incidents::LOGICIEL, resume: &resume, ou: OU, quoi: &genre, detail: &part, trace: None, sans_contexte: true };
        match incidents::noter(&ctx.racine, &note) {
            Ok(Some(_)) => notes += 1,
            Ok(None) => {}
            Err(e) => eprintln!("Ce qu'une fiche ne lit pas ne se note pas au journal des incidents : {}", e.en_lignes()),
        }
    }
    if notes > 0 && incidents::envoi_actif(&ctx.racine) {
        incidents::envoyer(&ctx.racine);
    }
}
