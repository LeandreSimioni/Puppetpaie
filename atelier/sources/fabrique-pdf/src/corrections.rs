use std::collections::BTreeSet;
use std::sync::{Mutex, MutexGuard};

static CORRECTIONS: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());

fn liste() -> MutexGuard<'static, BTreeSet<String>> {
    match CORRECTIONS.lock() {
        Ok(l) => l,
        Err(e) => e.into_inner(),
    }
}

pub(crate) fn noter(correction: String) {
    liste().insert(correction);
}

pub fn prendre() -> Vec<String> {
    std::mem::take(&mut *liste()).into_iter().collect()
}
