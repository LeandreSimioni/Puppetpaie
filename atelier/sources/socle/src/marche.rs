//! UNE MARCHE APRES L'AUTRE (`AGENTS.md`) : ce qui ecrit dans la compagnie -- une route, un pas de la file des etats, ce
//! qu'on range d'un organisme -- est une marche, faite jusqu'au bout ; la suivante attend son tour et n'est jamais
//! refusee. Le processus n'en fait qu'une a la fois, quel que soit le fil qui la demande (`faire`). Aller au reseau
//! (envoyer une demande, chercher une reponse) ou attendre qu'une autre marche finisse n'ecrit rien : le temps de le
//! faire, la marche laisse passer les autres (`dehors`), et reprend son tour ensuite.

use std::cell::Cell;
use std::sync::{Condvar, Mutex};

use crate::memoire::{repris, tenu};

/// UNE MARCHE EST EN COURS. Le `Mutex` n'est tenu que le temps de lire ou de poser ce drapeau, jamais pendant la marche :
/// une marche qui tombe ne l'empoisonne pas, et la suivante passe.
static EN_COURS: Mutex<bool> = Mutex::new(false);
static FINIE: Condvar = Condvar::new();

thread_local! {
    /// Ce fil tient la marche : ce qu'il fait ensuite (une route qui en sert une autre) est dans la meme.
    static ICI: Cell<bool> = const { Cell::new(false) };
}

/// Attend que la marche en cours finisse, puis la prend.
fn prendre() {
    let mut e = tenu(&EN_COURS);
    while *e {
        e = repris(FINIE.wait(e));
    }
    *e = true;
    ICI.with(|i| i.set(true));
}

/// Rend la marche : la suivante passe.
fn rendre() {
    ICI.with(|i| i.set(false));
    *tenu(&EN_COURS) = false;
    FINIE.notify_one();
}

/// La marche tenue, rendue a la fin quoi qu'il arrive (une panique comprise).
struct Tenue;

impl Drop for Tenue {
    fn drop(&mut self) {
        rendre();
    }
}

/// La marche lachee, reprise a la fin quoi qu'il arrive.
struct Lachee;

impl Drop for Lachee {
    fn drop(&mut self) {
        prendre();
    }
}

/// `f`, EN UNE MARCHE : son tour venu, jusqu'au bout. Sur un fil qui tient deja la marche, `f` en fait partie.
pub fn faire<T>(f: impl FnOnce() -> T) -> T {
    if ICI.with(Cell::get) {
        return f();
    }
    prendre();
    let _tenue = Tenue;
    f()
}

/// `f` HORS DE LA MARCHE (le reseau, l'attente d'une autre marche) : les autres passent pendant ce temps, et la marche
/// reprend son tour apres. Hors d'une marche, `f` tel quel.
pub fn dehors<T>(f: impl FnOnce() -> T) -> T {
    if !ICI.with(Cell::get) {
        return f();
    }
    rendre();
    let _lachee = Lachee;
    f()
}
