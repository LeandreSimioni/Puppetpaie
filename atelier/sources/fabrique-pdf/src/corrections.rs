//! L'ALERTE DE LA FABRIQUE : un document sort toujours. Ce que la mise en page a dû corriger pour qu'il sorte (une chose
//! ramenée dans la page, une lettre que la police n'a pas, une image qui ne se lit pas) se note ici, sans le texte du
//! document, et l'appelant le prend une fois le geste fini pour le signaler à l'éditeur (`prendre`).

use std::collections::BTreeSet;
use std::sync::{Mutex, MutexGuard};

static CORRECTIONS: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());

fn liste() -> MutexGuard<'static, BTreeSet<String>> {
    match CORRECTIONS.lock() {
        Ok(l) => l,
        // Un autre fil a planté pendant qu'il notait : ce qui est noté reste bon.
        Err(e) => e.into_inner(),
    }
}

pub(crate) fn noter(correction: String) {
    liste().insert(correction);
}

/// Ce qui s'est corrigé depuis la dernière fois, chaque chose une fois.
pub fn prendre() -> Vec<String> {
    std::mem::take(&mut *liste()).into_iter().collect()
}
