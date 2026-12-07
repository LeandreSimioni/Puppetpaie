//! UNE MARCHE APRES L'AUTRE (`AGENTS.md`) : ce qui ecrit dans la compagnie -- une route, un pas de la file des etats, ce
//! qu'on range d'un organisme -- est une marche, faite jusqu'au bout ; la suivante attend son tour et n'est jamais
//! refusee. Le processus n'en fait qu'une a la fois, quel que soit le fil qui la demande (`faire`). Aller au reseau ou
//! attendre qu'une autre marche finisse n'ecrit rien : le temps de le faire, la marche laisse passer les autres
//! (`dehors`), et reprend son tour ensuite.

use std::cell::Cell;
use std::sync::{Condvar, Mutex};

use crate::memoire::{repris, tenu};

/// Une marche est en cours. Le `Mutex` n'est tenu que le temps de lire ou de poser ce drapeau, jamais pendant la marche :
/// une marche qui tombe ne l'empoisonne pas, et la suivante passe.
static EN_COURS: Mutex<bool> = Mutex::new(false);
static FINIE: Condvar = Condvar::new();

thread_local! {
    /// Ce fil tient la marche : ce qu'il fait ensuite (une route qui en sert une autre) est dans la meme.
    static ICI: Cell<bool> = const { Cell::new(false) };
}

/// Prend la marche (`true`), son tour venu, ou la rend (`false`).
fn tenir(oui: bool) {
    let mut e = tenu(&EN_COURS);
    while oui && *e {
        e = repris(FINIE.wait(e));
    }
    *e = oui;
    ICI.with(|i| i.set(oui));
    FINIE.notify_one();
}

/// Ce qui se fait a la fin de `faire` (rendre) ou de `dehors` (reprendre), quoi qu'il arrive, une panique comprise.
struct ALaFin(bool);

impl Drop for ALaFin {
    fn drop(&mut self) {
        tenir(self.0);
    }
}

/// `f`, EN UNE MARCHE : son tour venu, jusqu'au bout. Sur un fil qui tient deja la marche, `f` en fait partie.
pub fn faire<T>(f: impl FnOnce() -> T) -> T {
    if ICI.with(Cell::get) {
        return f();
    }
    tenir(true);
    let _rendre = ALaFin(false);
    f()
}

/// `f` HORS DE LA MARCHE (le reseau, l'attente d'une autre marche) : les autres passent pendant ce temps, et la marche
/// reprend son tour apres. Hors d'une marche, `f` tel quel.
pub fn dehors<T>(f: impl FnOnce() -> T) -> T {
    if !ICI.with(Cell::get) {
        return f();
    }
    tenir(false);
    let _reprendre = ALaFin(true);
    f()
}
