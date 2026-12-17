//! CE QUE LES FICHES D'UNE COMPAGNIE PORTENT ET QUE LE MOTEUR NE LIT PAS (`droit::fiche::NonLu` : une valeur datee
//! illisible, une cle que la forme ne connait pas) : la compagnie s'ouvre (`mur::lire_fiche_posee`) ; une valeur
//! illisible, la compagnie la saisit de nouveau, et rien ne se calcule d'ici la (`crate::redire`) ; une cle inconnue se
//! garde et ne dit rien. L'editeur l'apprend, EN SILENCE, par le journal des incidents (`compagnie::incidents`), pour que
//! le lecteur de la case apprenne l'ecriture qu'il ne connait pas, comme un document que l'import n'a pas lu
//! (`importation::incident`).
//!
//! UN INCIDENT PAR SORTE DE FICHE ET PAR CASE (ou cle inconnue) : son genre ne dit que cela, et un genre deja au journal
//! ne se note plus. CE QUI PART : la sorte de fiche, la case ou la cle inconnue, le rang de la valeur datee ; d'une
//! valeur illisible, ce qui est ecrit, tel quel (un nom, un numero, une date, un montant : c'est lui qui a fait tomber le
//! lecteur), et ce que son type a dit en la refusant ; d'un texte libre (`fiches::est_un_texte_libre`), sa forme seule
//! (`masque` : toute lettre en `X`, tout chiffre en `9`), dans la valeur comme dans la phrase du refus. Jamais la cle de la
//! fiche, qui ne dit rien du lecteur.

use std::collections::BTreeSet;

use compagnie::incidents;
use droit::contexte::Contexte;
use droit::fiche::NonLu;
use socle::forme::{RefusDuType, ValeurIllisible};

/// L'endroit, dans le journal des incidents.
const OU: &str = "fiches";

/// Ce que l'incident dit d'une chose non lue : la sorte de fiche, la case (ou la cle inconnue) et le rang de la valeur
/// datee. D'une valeur illisible, ce que son type a dit en la refusant (`refus` : la categorie et la phrase de serde), le
/// genre JSON de ce qui est ecrit (`ecrit` : texte, nombre, liste…) et ce qui est ecrit (`valeur`).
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
    refus: Option<RefusDuType>,
    #[serde(skip_serializing_if = "Option::is_none")]
    ecrit: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    valeur: Option<Ecrite<'a>>,
}

/// CE QU'UNE CASE PORTE ET QUE SON TYPE NE LIT PAS, tel qu'il part : la valeur telle qu'elle est ecrite ; d'un texte libre,
/// sa forme seule (`masque::masquer`).
#[derive(serde::Serialize)]
#[serde(untagged)]
enum Ecrite<'a> {
    Telle(&'a ValeurIllisible),
    Forme(String),
}

/// La valeur illisible `valeur` et le refus de son type, tels qu'ils partent : tels quels, ou, d'un texte libre
/// (`libre`), masques (chaque endroit ou la phrase cite la valeur, masque comme elle).
fn ce_qui_part(valeur: &ValeurIllisible, libre: bool) -> (RefusDuType, Ecrite<'_>) {
    match libre {
        false => (valeur.refus_du_type().clone(), Ecrite::Telle(valeur)),
        true => {
            let ecrite = valeur.ecrite();
            let forme = crate::masque::masquer(&ecrite);
            (valeur.refus_du_type().phrase_changee(|p| p.replace(&ecrite, &forme)), Ecrite::Forme(forme))
        }
    }
}

/// A CHAQUE GESTE SUR UNE COMPAGNIE : chaque (sorte de fiche, case) que ses fiches portent et ne lisent pas
/// (`Contexte::non_lus`), une fois au journal des incidents, puis l'envoi ordinaire. Rien ne refuse le geste : un journal
/// qui ne se lit pas, ou un incident qui ne s'ecrit pas, se dit et le geste continue (comme `importation::incident`).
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
        let (genre, resume, part) = match n {
            NonLu::Valeur { case, rang, valeur, .. } => {
                // La table des fiches qui ne se lit pas ne dit pas si la case est un texte libre : la valeur part masquee.
                let libre = crate::fiches::est_un_texte_libre(n.fiche().nom(), *case).unwrap_or(true);
                let (refus, ecrite) = ce_qui_part(valeur, libre);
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
