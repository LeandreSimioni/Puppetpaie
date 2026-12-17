//! LE NUMERO DE CE PROCESSUS, le seul chemin du logiciel vers `std::process::id` : il distingue les fichiers
//! provisoires de deux processus et dit qui tient un verrou. ET LE NOM DE CE POSTE, qui dit ou vit ce processus : un
//! numero de processus ne designe un processus que sur son poste.

/// `std::process::id`.
#[cfg(not(target_os = "wasi"))]
pub fn numero() -> u32 {
    std::process::id()
}

/// Dans le navigateur (WASI), `std::process::id` panique : le logiciel y est seul dans son onglet, et se numerote 1.
#[cfg(target_os = "wasi")]
pub fn numero() -> u32 {
    1
}

/// LE NOM DE CE POSTE (`systeme::nom_du_poste`), d'un seul mot : chaque blanc y devient `-`, pour qu'il tienne dans une
/// marque de verrou faite de mots (`verrou::marque`). Lu une fois par processus. Aucun si le noyau ne le donne pas, ou
/// le donne vide.
pub fn poste() -> Option<&'static str> {
    static POSTE: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    POSTE
        .get_or_init(|| {
            crate::systeme::nom_du_poste()
                .map(|n| n.trim().chars().map(|c| if c.is_whitespace() { '-' } else { c }).collect::<String>())
                .filter(|n| !n.is_empty())
        })
        .as_deref()
}
