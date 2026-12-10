//! UNE MARCHE APRES L'AUTRE (`AGENTS.md`) : ce qui ecrit dans la compagnie -- une route, un pas de la file des etats, ce
//! qu'on range d'un organisme -- est une marche, faite jusqu'au bout ; la suivante attend son tour et n'est jamais
//! refusee. Le processus n'en fait qu'une a la fois, quel que soit le fil qui la demande, et dans l'ordre ou elles l'ont
//! demande (`faire`) : un numero pris, un numero servi. Aller au reseau n'ecrit rien : le temps de le faire, la marche
//! laisse passer les autres (`dehors`), et reprend un numero ensuite.

use std::cell::Cell;
use std::sync::{Condvar, Mutex};

use crate::memoire::{repris, tenu};

/// LE TOUR : le prochain numero a prendre, et celui qu'on sert. Le `Mutex` n'est tenu que le temps de prendre un numero
/// ou d'en servir un, jamais pendant la marche : une marche qui tombe ne l'empoisonne pas, et la suivante passe.
struct Tour {
    pris: u64,
    servi: u64,
}

static TOUR: Mutex<Tour> = Mutex::new(Tour { pris: 0, servi: 0 });
static SUIVANT: Condvar = Condvar::new();

thread_local! {
    /// Ce fil tient la marche : ce qu'il fait ensuite (une route qui en sert une autre) est dans la meme.
    static ICI: Cell<bool> = const { Cell::new(false) };
}

/// Prend un numero et attend qu'il soit servi : la marche est a ce fil.
fn prendre() {
    let mut t = tenu(&TOUR);
    let numero = t.pris;
    t.pris += 1;
    while t.servi != numero {
        t = repris(SUIVANT.wait(t));
    }
    ICI.with(|i| i.set(true));
}

/// Rend la marche : le numero suivant est servi.
fn rendre() {
    ICI.with(|i| i.set(false));
    tenu(&TOUR).servi += 1;
    SUIVANT.notify_all();
}

/// Ce qui se fait a la fin de `faire` (rendre) ou de `dehors` (reprendre), quoi qu'il arrive, une panique comprise.
struct ALaFin(fn());

impl Drop for ALaFin {
    fn drop(&mut self) {
        (self.0)();
    }
}

/// `f`, EN UNE MARCHE : son tour venu, jusqu'au bout. Sur un fil qui tient deja la marche, `f` en fait partie.
pub fn faire<T>(f: impl FnOnce() -> T) -> T {
    if ici() {
        return f();
    }
    prendre();
    let _rendre = ALaFin(rendre);
    f()
}

/// Ce fil tient-il la marche ? Ce qui attend un autre fil (le recu d'une lettre au guichet) ne se fait pas en la tenant.
pub fn ici() -> bool {
    ICI.with(Cell::get)
}

/// `f` HORS DE LA MARCHE (le reseau) : les autres passent pendant ce temps, et la marche reprend un numero apres. Hors
/// d'une marche, `f` tel quel.
pub fn dehors<T>(f: impl FnOnce() -> T) -> T {
    if !ici() {
        return f();
    }
    rendre();
    let _reprendre = ALaFin(prendre);
    f()
}
