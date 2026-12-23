//! UN CALCUL NE FERME JAMAIS LE LOGICIEL (Léandre, 23/12/2026) : un calcul qui tourne en rond (l'un appelle l'autre, qui
//! rappelle le premier) empile ses tours jusqu'au bout de la pile de son fil, et le système tue alors le processus entier,
//! sans qu'aucun refus ni aucun incident ne le dise (`catch_unwind` n'y peut rien). Chaque calcul par où une telle ronde
//! passe demande donc sa place (`place`) avant de commencer : près du bout, il refuse, comme tout défaut du logiciel. Le
//! refus reste sur la chose calculée, et part chez l'éditeur.

use std::cell::Cell;

use crate::echec::{erreur, Classe, R};

const MIO: usize = 1024 * 1024;

/// La pile du fil principal : celle que l'éditeur de liens donne sous Windows, 8 Mio ailleurs (Linux, macOS, et le
/// navigateur, `atelier/sources/.cargo/config.toml`).
const DU_FIL_PRINCIPAL: usize = if cfg!(windows) { 2 * MIO } else { 8 * MIO };
/// La pile d'un fil que Rust ouvre sans dire sa taille.
const D_UN_FIL: usize = 2 * MIO;

/// La pile d'un fil : l'endroit où elle commence, et sa taille.
#[derive(Clone, Copy)]
struct Pile {
    debut: usize,
    taille: usize,
}

thread_local! {
    static PILE: Cell<Option<Pile>> = const { Cell::new(None) };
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
pub fn place(quoi: &str) -> R<()> {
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
        true => Err(erreur(Classe::DefautDuLogiciel, format!(crate::du_logiciel!("Un calcul tourne en rond ({})."), quoi))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// UN CALCUL QUI TOURNE EN ROND REFUSE ET REND LA MAIN (la compagnie qu'un calcul sans fin fermait, 23/12/2026) : le
    /// fil continue, et le calcul suivant a sa place.
    #[test]
    fn un_calcul_en_rond_refuse_et_le_fil_continue() {
        #[inline(never)]
        fn tour(n: u64) -> R<u64> {
            place("un essai")?;
            let tenu = std::hint::black_box([n; 512]);
            Ok(tour(n + 1)? + tenu[0])
        }
        let e = tour(0).unwrap_err();
        assert_eq!(e.classe, Some(Classe::DefautDuLogiciel), "{}", e.phrase);
        assert!(place("le suivant").is_ok());
    }
}
