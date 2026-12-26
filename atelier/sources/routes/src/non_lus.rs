//! CE QUE LES FICHES D'UNE COMPAGNIE PORTENT ET QUE LE MOTEUR NE LIT PAS (`droit::fiche::NonLu` : une valeur datee
//! illisible, une cle que la forme ne connait pas ; ou une fiche entiere, un engagement entier) : la compagnie s'ouvre (`mur::lire_fiche_posee`) ; une valeur
//! illisible, la compagnie la saisit de nouveau, et seul ce qui la lit l'attend (`crate::redire`) ; une cle inconnue se
//! garde et ne dit rien. L'editeur l'apprend, EN SILENCE, par le journal des incidents (`compagnie::incidents`), pour que
//! le lecteur de la case apprenne l'ecriture qu'il ne connait pas, comme un document que l'import n'a pas lu
//! (`importation::incident`).
//!
//! UN INCIDENT PAR SORTE DE FICHE ET PAR CASE (ou cle inconnue) : son genre ne dit que cela, et un genre deja au journal
//! ne se note plus. CE QUI PART NE PORTE RIEN DE REEL (regle de fond 9) : ni la valeur, ni la cle de la fiche (un nom,
//! un NIR peuvent s'y trouver), ni aucune empreinte calculee sur l'une ou l'autre, qui se retrouverait par essais ; la
//! sorte de fiche, la case ou la cle inconnue, le rang de la valeur datee.

use std::collections::BTreeSet;

use compagnie::incidents;
use droit::contexte::Contexte;
use droit::fiche::{NomDeFiche, NonLu};

/// L'endroit, dans le journal des incidents.
const OU: &str = "fiches";

/// Ce que l'incident dit d'une chose non lue : la sorte de fiche, la case (ou la cle inconnue) et le rang de la valeur
/// datee ; ni la valeur, ni la cle de la fiche.
#[derive(serde::Serialize)]
struct CeQuiPart<'a> {
    fiche: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    case: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    rang: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    cle_inconnue: Option<&'a str>,
}

/// A CHAQUE GESTE SUR UNE COMPAGNIE : chaque (sorte de fiche, case) que ses fiches portent et ne lisent pas
/// (`Contexte::non_lus`), une fois au journal des incidents, puis l'envoi ordinaire. Rien ne refuse le geste : un journal
/// qui ne se lit pas, ou un incident qui ne s'ecrit pas, se dit et le geste continue (comme `importation::incident`).
pub(crate) fn noter(ctx: &Contexte) {
    let mut non_lus: Vec<(String, String, CeQuiPart)> = Vec::new();
    let lus = ctx.non_lus();
    for n in &lus {
        let fiche = n.fiche().nom().nom();
        non_lus.push(match n {
            NonLu::Valeur { case, rang, .. } => (
                format!("valeur illisible : fiche {}, case {}", fiche, case),
                format!("Une valeur de la case {} d'une fiche {} ne se lit pas : la compagnie la saisit de nouveau, seul ce qui la lit l'attend.", case, fiche),
                CeQuiPart { fiche, case: Some(case.to_string()), rang: Some(*rang), cle_inconnue: None },
            ),
            NonLu::Cle { cle, .. } => (
                format!("clé inconnue : fiche {}, {}", fiche, cle),
                format!("Une fiche {} porte la clé {}, que sa forme ne connaît pas : gardée, elle ne dit rien.", fiche, cle),
                CeQuiPart { fiche, case: None, rang: None, cle_inconnue: Some(cle) },
            ),
        });
    }
    for nom in <NomDeFiche as socle::liste::ListeFermee>::TOUTES.iter().filter(|n| !ctx.fiches_illisibles(**n).is_empty()) {
        non_lus.push(entiere(nom.nom(), format!("Une fiche {} ne se lit pas : gardée telle quelle, elle seule attend.", nom.nom())));
    }
    une_fois(ctx, non_lus);
}

/// A L'OUVERTURE : un engagement dont rien ne se lit plus (`engagement::stock::EngagementAbime`), une fois.
pub(crate) fn noter_un_engagement(ctx: &Contexte) {
    une_fois(ctx, vec![entiere("engagement", "Un engagement ne se lit pas : gardé tel quel, lui seul attend.".to_string())]);
}

/// L'incident d'une chose dont rien ne se lit.
fn entiere(fiche: &'static str, resume: String) -> (String, String, CeQuiPart<'static>) {
    (format!("rien ne se lit : {}", fiche), resume, CeQuiPart { fiche, case: None, rang: None, cle_inconnue: None })
}

/// Chaque chose non lue (son genre, son resume, ce qui part), une fois au journal des incidents.
fn une_fois(ctx: &Contexte, non_lus: Vec<(String, String, CeQuiPart)>) {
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
    for (genre, resume, part) in non_lus {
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
