//! LA FRAICHEUR DU BINAIRE DE L'ATELIER. `moteur-atelier` embarque les routes, le calcul et la lecture des donnees
//! livrees : compile avant les sources presentes, il lirait les donnees d'aujourd'hui avec le code d'hier, et ce qu'il
//! rejoue ne prouverait rien. A son lancement, il refait l'empreinte des sources presentes (`../empreinte.rs`, la meme que
//! son `build.rs`) et la compare a la sienne : si elles different, il le dit. Il ne refuse rien.

include!("../../empreinte.rs");

/// Ce que dit un binaire qui n'a pas ete compile sur les sources presentes ; `None` s'il l'a ete, ou si le dossier ou il a
/// ete compile n'est plus la.
pub fn avertissement() -> Option<String> {
    let crate_ = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    if !crate_.join("Cargo.toml").is_file() {
        return None;
    }
    let presentes = format!("{:016x}", empreinte_des_sources(crate_, &[], "../Cargo.lock", false));
    let compilees = env!("ATELIER_SOURCES");
    (presentes != compilees).then(|| {
        format!(
            "ATTENTION : ce moteur-atelier a été compilé sur d'autres sources que celles de {} (empreinte {}, sources {}). \
             Ce qu'il lit, calcule et rejoue peut s'écarter du code.",
            crate_.display(),
            compilees,
            presentes
        )
    })
}
