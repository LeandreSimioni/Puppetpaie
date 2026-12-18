//! UN TRAVAIL QU'ON LAISSE EN ROUTE (la sauvegarde du Drive) : la veille qui le fait sur son fil lui passe son drapeau
//! (`sur`), qu'elle leve quand on quitte la compagnie ; le travail le regarde avant chaque appel au reseau (`demande`) et
//! s'arrete la, ce qui est fait reste fait, la suite au passage suivant. Revenir aux compagnies n'attend donc pas qu'une
//! sauvegarde de trente secondes finisse, et rien ne s'ecrit dans la compagnie apres qu'on l'a quittee. Hors d'un fil
//! qui l'a pose, aucun drapeau : le travail va au bout (la ligne de commande, « Sauvegarder maintenant »).

use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

thread_local! {
    /// Le drapeau du travail que ce fil fait pour la veille, le temps de `sur`.
    static DRAPEAU: RefCell<Option<Arc<AtomicBool>>> = const { RefCell::new(None) };
}

/// Remet le drapeau d'avant a la fin de `sur`, quoi qu'il arrive, une panique comprise.
struct Remettre(Option<Arc<AtomicBool>>);

impl Drop for Remettre {
    fn drop(&mut self) {
        let avant = self.0.take();
        DRAPEAU.with(|d| *d.borrow_mut() = avant);
    }
}

/// `f` sur ce fil, sous `drapeau` : levé, ce que `f` fait de long s'arrete a son prochain appel au reseau.
pub fn sur<T>(drapeau: &Arc<AtomicBool>, f: impl FnOnce() -> T) -> T {
    let avant = DRAPEAU.with(|d| d.borrow_mut().replace(drapeau.clone()));
    let _remettre = Remettre(avant);
    f()
}

/// Le travail de ce fil est-il laisse (le drapeau de `sur` leve) ?
pub fn demande() -> bool {
    DRAPEAU.with(|d| d.borrow().as_ref().is_some_and(|x| x.load(Ordering::SeqCst)))
}
