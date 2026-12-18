//! LA DUREE DU TRAVAIL SAISIE. Les heures qu'un salarie travaille chaque jour, ligne par ligne : une ligne a l'heure, ou
//! dont les heures se saisissent par unite (une journee, un service), compte celles de chacun de ses jours (sa quantite
//! du jour, `LignePaie::quantites_des_jours` : un jour qui ne dit pas la sienne porte sa part de la quantite de la ligne,
//! le reste sur les premiers). Un cachet (son forfait de 12 h n'est pas une duree de travail), une absence, un conge, un
//! maintien de salaire ne comptent pas.
//!
//! - Au-dela de 24 heures en un jour, la saisie d'un engagement se refuse : une journee n'en a que 24 (une faute de
//!   frappe, 25 pour 2,5).
//! - Le reste se dit sans se refuser, sur la carte qui fait passer le seuil : c'est l'employeur qui en repond (une
//!   tournee a des journees longues). Les heures comptees sont celles de toutes les cartes du salarie dans la compagnie
//!   (la carte qu'on saisit, et ses engagements valides, du mois et des mois voisins) : un regisseur a souvent deux cartes la
//!   meme semaine. Les textes : `atelier/reference/sources/code-du-travail/articles-20261030.md`, « La duree maximale du
//!   travail et le repos quotidien » (L. 3121-18 a L. 3121-20), `articles-20261102.md` (L. 3121-35), et
//!   `articles-20261202.md` (L. 3121-22, `LEGIARTI000033020402`).
//!   - Un jour de plus de 10 heures : « La duree quotidienne de travail effectif par salarie ne peut exceder dix heures,
//!     sauf » une derogation de l'inspecteur du travail, l'urgence, ou une convention ou un accord qui la porte au plus a
//!     douze heures (L. 3121-18, L. 3121-19). Au-dela de 12 heures, aucune convention ne le peut : la phrase
//!     ne cite plus que la derogation et l'urgence (L. 3121-18, 1° et 2°).
//!   - Une semaine de plus de 48 heures : « Au cours d'une meme semaine, la duree maximale hebdomadaire de travail est de
//!     quarante-huit heures » (L. 3121-20), sauf « circonstances exceptionnelles » autorisees par l'autorite
//!     administrative, jusqu'a « soixante heures par semaine » (L. 3121-21) ; la semaine « debute le lundi a 0 heure et
//!     se termine le dimanche a 24 heures » (L. 3121-35).
//!   - Douze semaines de suite de plus de 44 heures en moyenne : « La duree hebdomadaire de travail calculee sur une
//!     periode quelconque de douze semaines consecutives ne peut depasser quarante-quatre heures » (L. 3121-22), qu'un
//!     accord d'entreprise ou de branche (L. 3121-23), ou a defaut l'autorite administrative (L. 3121-24), peut porter
//!     a « quarante-six heures ». L. 3121-21, -23 et -24 : `code-du-travail/legifrance-code-du-travail-l3121-20-a-26-
//!     20261202.txt` (imprime par Leandre le 02/12/2026).
//!
//! La carte qui fait passer le seuil est celle qui travaille le jour ou le cumul des heures de la semaine (ou des douze
//! semaines), jour apres jour, le depasse : la semaine se dit une fois, sur elle.

use std::collections::BTreeMap;

use crate::saisie::{Carte, VueDuMois};
use crate::LignePaie;

use droit::contexte::{Contexte, IdSalarie};
use socle::date::{Duree, Jour};
use socle::echec::R;
use socle::grandeurs::Heures;

/// La duree quotidienne maximale de travail effectif (L. 3121-18) : 10 heures. La simulation d'une paie y repartit ses
/// heures sur le moins de jours possible (`routes::accueil::simulation`).
pub const MAXIMUM_QUOTIDIEN: Heures = Heures::fixes(10);

/// La duree quotidienne qu'une convention ou un accord ne peut depasser (L. 3121-19) : 12 heures.
const MAXIMUM_QUOTIDIEN_CONVENU: Heures = Heures::fixes(12);

/// La duree maximale hebdomadaire de travail (L. 3121-20) : 48 heures.
const MAXIMUM_HEBDOMADAIRE: Heures = Heures::fixes(48);

/// La duree hebdomadaire moyenne maximale sur douze semaines consecutives (L. 3121-22) : 44 heures.
const MOYENNE_HEBDOMADAIRE: Heures = Heures::fixes(44);

/// Les semaines consecutives de cette moyenne (L. 3121-22) : douze.
const SEMAINES_DE_LA_MOYENNE: u32 = 12;

/// Une journee : 24 heures.
const JOURNEE: Heures = Heures::fixes(24);

/// Les heures de travail de chaque jour des lignes `lignes` d'un engagement.
fn heures_par_jour(ctx: &Contexte, lignes: &[LignePaie]) -> R<BTreeMap<Jour, Heures>> {
    let mut jours: BTreeMap<Jour, Heures> = BTreeMap::new();
    for l in lignes {
        let r = ctx.lu.catalogues()?.rubrique(l.rubrique(), &ctx.lue_au)?;
        let travail = r.nature == droit::catalogue::NatureDeRubrique::Salaire
            && matches!(r.unite, droit::catalogue::Unite::Heure | droit::catalogue::Unite::Jour | droit::catalogue::Unite::Service)
            && r.heures_forfait.is_none()
            && !(r.arret_de_travail || r.conges_pris || r.suspension);
        if !travail {
            continue;
        }
        // Une ligne de travail se compte jour par jour ; un jour vide ne compte rien.
        let Some(quantites) = l.quantites_des_jours(r.unite) else { continue };
        let par_unite = r.heures_par_unite(l.heures());
        for (d, q) in l.dates().iter().zip(quantites) {
            if let Some(q) = q {
                *jours.entry(d.jour()).or_insert(Heures::ZERO) += q.heures(par_unite);
            }
        }
    }
    Ok(jours)
}

/// LE REFUS : un jour de plus de 24 heures dans l'engagement `e` de `qui`. `None` quand il n'y en a pas.
pub fn plus_d_une_journee(ctx: &Contexte, lignes: &[LignePaie], qui: &socle::texte::NomDePersonne) -> R<Option<socle::forme::PhraseQuiCite>> {
    let trop: Vec<(Jour, Heures)> = heures_par_jour(ctx, lignes)?.into_iter().filter(|(_, h)| *h > JOURNEE).collect();
    let Some((j, h)) = trop.first() else { return Ok(None) };
    Ok(Some(
        socle::cite!("{} : {} de travail le {}", qui, socle::texte::heures(*h), j.jj_mm_aaaa())
            .puis_mots(crate::JOURNEE_DE_PLUS_DE_24)
            .puis_mots(" : saisissez les heures de ce jour-là, ou répartissez-les sur plus de jours."),
    ))
}

/// Ajoute a `a` les heures de chaque jour de `b`.
fn ajouter(a: &mut BTreeMap<Jour, Heures>, b: BTreeMap<Jour, Heures>) {
    for (j, h) in b {
        *a.entry(j).or_insert(Heures::ZERO) += h;
    }
}

/// Le lundi de la semaine du jour `j` (L. 3121-35 : la semaine debute le lundi).
fn lundi(j: Jour) -> R<Jour> {
    j.avant(Duree::jours(j.jour_de_la_semaine() as u32))
}

/// Les heures de `jours` du `debut` au `fin` compris, et le premier jour ou leur cumul, jour apres jour, depasse `seuil`
/// (`None` : il ne le depasse pas).
fn cumul(jours: &BTreeMap<Jour, Heures>, debut: Jour, fin: Jour, seuil: Heures) -> (Heures, Option<Jour>) {
    let mut total = Heures::ZERO;
    let mut passe = None;
    for (j, h) in jours.range(debut..=fin) {
        total += *h;
        if passe.is_none() && total > seuil {
            passe = Some(*j);
        }
    }
    (total, passe)
}

/// CE QUI SE DIT SANS SE REFUSER sur la carte `carte` de la saisie `vue`, celle du salarie `salarie` (nomme `qui`) : ses
/// jours au-dela de 10 heures, puis de 12, ses semaines au-dela de 48 heures, et la premiere periode de douze semaines
/// au-dela de 44 heures en moyenne, dont elle fait passer le seuil. Les heures sont les siennes et celles de ses autres
/// engagements valides : ceux de `vue`, et ceux des mois voisins (`Stock::mois_valides`).
pub(crate) fn au_dela_des_maximums(ctx: &Contexte, compagnie: &crate::variables::VariablesDeLaCompagnie, vue: &VueDuMois, carte: &Carte, salarie: &IdSalarie, qui: &str) -> R<Vec<String>> {
    let siens: BTreeMap<Jour, Heures> = heures_par_jour(ctx, carte.lignes())?.into_iter().filter(|(_, h)| *h > Heures::ZERO).collect();
    let (Some(premier), Some(dernier)) = (siens.keys().next().copied(), siens.keys().next_back().copied()) else {
        return Ok(Vec::new());
    };
    let semaines = SEMAINES_DE_LA_MOYENNE;
    // Les douze semaines qui touchent un jour de la carte vont du lundi onze semaines avant le premier au dimanche onze
    // semaines apres le dernier.
    let depuis = lundi(premier)?.avant(Duree::jours(7 * (semaines - 1)))?;
    let jusqu_a = lundi(dernier)?.apres(Duree::jours(7 * semaines - 1))?;
    let mut tous = siens.clone();
    // Les autres cartes du mois ne comptent que validees : ce qui n'est pas valide n'existe pas (`atelier/AGENTS.md`).
    for c in vue.engagements.iter().filter(|c| !std::ptr::eq(*c, carte) && c.est_validee() && c.salarie.as_ref() == Some(salarie)) {
        ajouter(&mut tous, heures_par_jour(ctx, c.lignes())?);
    }
    for m in compagnie.mois_valides(salarie, jusqu_a.mois_civil())?.iter() {
        if m.mois != vue.mois && m.mois >= depuis.mois_civil() {
            ajouter(&mut tous, heures_par_jour(ctx, m.carte.lignes())?);
        }
    }

    let mut dits = Vec::new();
    // Les jours : un jour que la carte seule porte au-dela de 24 heures se refuse (`plus_d_une_journee`), il ne se dit
    // pas.
    let longs: Vec<(Jour, Heures)> = siens.iter().filter(|(_, h)| **h <= JOURNEE).map(|(j, _)| (*j, tous[j])).filter(|(_, h)| *h > MAXIMUM_QUOTIDIEN).collect();
    let (tres_longs, longs): (Vec<(Jour, Heures)>, Vec<(Jour, Heures)>) = longs.into_iter().partition(|(_, h)| *h > MAXIMUM_QUOTIDIEN_CONVENU);
    let jours = |l: &[(Jour, Heures)]| l.iter().map(|(j, h)| format!("{} le {}", socle::texte::heures(*h), j.jj_mm())).collect::<Vec<String>>().join(", ");
    if !longs.is_empty() {
        dits.push(format!(
            "{} : {}. La durée quotidienne de travail effectif ne peut dépasser 10 heures (code du travail, L. 3121-18), \
             sauf une convention ou un accord qui la porte jusqu'à 12 heures (L. 3121-19), une dérogation de l'inspecteur \
             du travail ou l'urgence (L. 3121-18, 1° et 2°).",
            qui,
            jours(&longs)
        ));
    }
    if !tres_longs.is_empty() {
        dits.push(format!(
            "{} : {}. Au-delà de 12 heures dans une journée, il faut une dérogation de l'inspection du travail, sauf \
             urgence (code du travail, L. 3121-18).",
            qui,
            jours(&tres_longs)
        ));
    }

    // Les semaines civiles qui touchent la carte.
    let mut hebdomadaires = Vec::new();
    let mut s = lundi(premier)?;
    while s <= dernier {
        let (total, passe) = cumul(&tous, s, s.apres(Duree::jours(6))?, MAXIMUM_HEBDOMADAIRE);
        if passe.is_some_and(|j| siens.contains_key(&j)) {
            hebdomadaires.push(format!("{} dans la semaine du {}", socle::texte::heures(total), s.jj_mm()));
        }
        s = s.apres(Duree::jours(7))?;
    }
    if !hebdomadaires.is_empty() {
        dits.push(format!(
            "{} : {}. Une semaine ne peut dépasser 48 heures de travail, sauf circonstances exceptionnelles autorisées \
             par l'administration, jusqu'à 60 heures (code du travail, L. 3121-20 et L. 3121-21).",
            qui,
            hebdomadaires.join(", ")
        ));
    }

    // Les periodes de douze semaines qui touchent la carte : la premiere dont elle fait passer le seuil.
    let seuil = MOYENNE_HEBDOMADAIRE.fois(semaines as usize);
    let mut s = depuis;
    while s <= dernier {
        let fin = s.apres(Duree::jours(7 * semaines - 1))?;
        let (total, passe) = cumul(&tous, s, fin, seuil);
        if passe.is_some_and(|j| siens.contains_key(&j)) {
            dits.push(format!(
                "{} : {} par semaine en moyenne du {} au {}. Sur 12 semaines de suite, la moyenne ne peut dépasser 44 \
                 heures ; un accord collectif ou l'administration peut la porter jusqu'à 46 heures (code du travail, \
                 L. 3121-22 à L. 3121-24).",
                qui,
                socle::texte::heures(total.reparties_sur(semaines as usize)),
                s.jj_mm(),
                fin.jj_mm()
            ));
            break;
        }
        s = s.apres(Duree::jours(7))?;
    }
    Ok(dits)
}
