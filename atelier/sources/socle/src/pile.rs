//! UN CALCUL NE FERME JAMAIS LE LOGICIEL : un calcul qui tourne en rond (l'un appelle l'autre, qui
//! rappelle le premier) empile ses tours jusqu'au bout de la pile de son fil, et le système tue alors le processus entier,
//! sans qu'aucun refus ni aucun incident ne le dise (`catch_unwind` n'y peut rien). UNE QUESTION POSÉE NE SE REPOSE PAS
//! PENDANT QU'ON Y RÉPOND : chaque calcul qui peut en rappeler un autre dit donc sa question (`question`) avant de
//! commencer. Reposée sans fin, ou au bout de la pile, elle refuse, comme tout défaut du logiciel : le refus reste sur la
//! chose calculée, et part chez l'éditeur.

use std::cell::{Cell, RefCell};

use crate::echec::{erreur, Classe, R};

const MIO: usize = 1024 * 1024;

/// La pile du fil principal : celle que l'éditeur de liens donne sous Windows, 8 Mio ailleurs (Linux, macOS, et le
/// navigateur, `atelier/sources/.cargo/config.toml`).
const DU_FIL_PRINCIPAL: usize = if cfg!(windows) { 2 * MIO } else { 8 * MIO };
/// La pile d'un fil que Rust ouvre sans dire sa taille ; dans le navigateur, qui n'en a qu'un, celle du fil principal.
const D_UN_FIL: usize = if cfg!(target_family = "wasm") { DU_FIL_PRINCIPAL } else { 2 * MIO };

/// La pile d'un fil : l'endroit où elle commence, et sa taille.
#[derive(Clone, Copy)]
struct Pile {
    debut: usize,
    taille: usize,
}

thread_local! {
    static PILE: Cell<Option<Pile>> = const { Cell::new(None) };
    static POSEES: RefCell<Vec<(&'static str, String)>> = const { RefCell::new(Vec::new()) };
    /// Les calculs de ce fil qui tournaient en rond, depuis la dernière fois qu'on l'a demandé (`les_rondes`).
    static RONDES: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
}

/// Ce qu'une même question peut attendre de fois à la fois sa réponse. Un calcul qui se rappelle pour de bon le fait dans un
/// autre état (la validation d'un engagement lit ses mois d'avant), que la question ne dit pas toujours : une ou deux
/// fois, jamais huit.
const EN_ATTENTE_AU_PLUS: usize = 8;

/// UNE QUESTION À LAQUELLE ON RÉPOND (`question`) : elle ne l'est plus quand cette valeur finit.
#[must_use = "la question n'est posée que le temps que cette valeur vit"]
pub struct Question(());

impl Drop for Question {
    fn drop(&mut self) {
        POSEES.with(|p| p.borrow_mut().pop());
    }
}

/// LA QUESTION À LAQUELLE UN CALCUL VA RÉPONDRE : `quoi` (« les papiers d'un contrat »), et pour qui (`de` : le contrat, le
/// mois). Refus, un défaut du logiciel : elle attend déjà sa réponse trop de fois, ou la pile est au bout.
pub fn question(quoi: &'static str, de: String) -> R<Question> {
    place(quoi)?;
    POSEES.with(|p| {
        let mut p = p.borrow_mut();
        if p.iter().filter(|(q, d)| *q == quoi && *d == de).count() >= EN_ATTENTE_AU_PLUS {
            return Err(en_rond(quoi));
        }
        p.push((quoi, de));
        Ok(Question(()))
    })
}

/// LES CALCULS DE CE FIL QUI TOURNAIENT EN ROND (une route sert sur un seul fil), et qui ne se rendent qu'une fois : qui a servi la route les note chez l'éditeur
/// (`routes::servir_la_route`), même quand leur refus est resté sur la chose qu'ils calculaient.
pub fn les_rondes() -> Vec<&'static str> {
    RONDES.with(|r| std::mem::take(&mut *r.borrow_mut()))
}

fn en_rond(quoi: &'static str) -> crate::echec::Echec {
    RONDES.with(|r| {
        let mut r = r.borrow_mut();
        if !r.contains(&quoi) {
            r.push(quoi);
        }
    });
    erreur(Classe::DefautDuLogiciel, phrase_de(quoi))
}

/// Où en est la pile de ce fil. Elle descend sur chacun des systèmes où le logiciel tourne.
#[inline(never)]
fn ici() -> usize {
    let repere = 0u8;
    std::ptr::from_ref(std::hint::black_box(&repere)).addr()
}

/// LE FIL QUI COMMENCE a une pile de `taille` octets : dit une fois, avant tout calcul, par qui ouvre un fil de cette
/// taille (`routes::fil_de_routes`).
pub fn commencer(taille: usize) {
    PILE.with(|p| p.set(Some(Pile { debut: ici(), taille })));
}

/// LA PLACE D'UN TOUR DE PLUS pour le calcul `quoi` (« la validation d'un engagement ») : le dernier quart de la pile
/// reste à ce qui ne la demande pas. Refus, un défaut du logiciel : il n'y en a plus.
fn place(quoi: &'static str) -> R<()> {
    let ici = ici();
    let Pile { debut, taille } = PILE.with(|p| {
        let pile = match p.get() {
            // Le fil n'a pas dit sa pile : elle se mesure du plus haut endroit où un calcul l'a demandée.
            None => Pile { debut: ici, taille: if std::thread::current().name() == Some("main") { DU_FIL_PRINCIPAL } else { D_UN_FIL } },
            Some(connue) => Pile { debut: connue.debut.max(ici), ..connue },
        };
        p.set(Some(pile));
        pile
    });
    match debut - ici > taille / 4 * 3 {
        false => Ok(()),
        true => Err(en_rond(quoi)),
    }
}

/// Ce que dit une ronde, toujours par ce début : l'incident qu'elle laisse s'y reconnaît (`dit_une_ronde`).
const EN_ROND: &str = "Un calcul tourne en rond";

/// La phrase de la ronde de `quoi`.
pub fn phrase_de(quoi: &str) -> String {
    format!(crate::du_logiciel!("{} ({})."), EN_ROND, quoi)
}

/// `resume`, celui d'un incident, dit-il une ronde (`phrase_de`) ?
pub fn dit_une_ronde(resume: &str) -> bool {
    resume.starts_with(EN_ROND)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// UN CALCUL QUI TOURNE EN ROND REFUSE ET REND LA MAIN (une compagnie qu'un calcul sans fin fermait) : le
    /// fil continue, et le calcul suivant a sa place.
    #[test]
    fn un_calcul_en_rond_refuse_et_le_fil_continue() {
        #[inline(never)]
        fn tour(n: u64, de: fn(u64) -> u64) -> R<u64> {
            let _posee = question("un essai", de(n).to_string())?;
            let tenu = std::hint::black_box([n; 512]);
            Ok(tour(n + 1, de)? + tenu[0])
        }
        // La même question, puis une question toujours neuve.
        for de in [|_| 0, |n| n] as [fn(u64) -> u64; 2] {
            let e = tour(0, de).unwrap_err();
            assert_eq!(e.classe, Some(Classe::DefautDuLogiciel), "{}", e.phrase);
            assert!(question("un essai", "0".to_string()).is_ok());
        }
    }
}
