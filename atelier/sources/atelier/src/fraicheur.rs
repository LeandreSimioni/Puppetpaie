//! LA FRAICHEUR DU BINAIRE DE L'ATELIER. Le depot garde `moteur-atelier` compile (`atelier/bin/linux/`) : on s'en sert
//! sans rien compiler. Il embarque les routes, le calcul et la lecture des donnees livrees ; une PR qui change l'une de
//! ces crates sans le refaire laisse un binaire qui lit les donnees d'aujourd'hui avec le code d'hier : il refuse des
//! donnees saines, et le rejeu des fictives montre des ecarts qui ne sont pas dans le code. A son lancement, il refait l'empreinte des sources presentes (`../empreinte.rs`, la meme que son
//! `build.rs`) et la compare a la sienne : si elles different, il le dit, et dit comment le refaire. Il ne refuse rien :
//! le garde avant commit doit tourner pendant qu'on change les sources.

include!("../../empreinte.rs");

/// Ce que dit un binaire qui n'a pas ete compile sur les sources presentes ; `None` s'il l'a ete, ou s'il ne trouve pas
/// de sources a cote de lui (un binaire copie hors du depot).
pub fn avertissement() -> Option<String> {
    let crate_ = dossier_de_la_crate()?;
    let presentes = format!("{:016x}", empreinte_des_sources(&crate_, &[], "../Cargo.lock", false));
    let compilees = env!("ATELIER_SOURCES");
    (presentes != compilees).then(|| {
        format!(
            "ATTENTION : ce moteur-atelier a été compilé sur d'autres sources que celles de {} (empreinte {}, sources {}). \
             Ce qu'il lit, calcule et rejoue peut s'écarter du code. Le refaire : cargo build --release -p atelier \
             (dans la cible de l'atelier), puis copier le binaire dans atelier/sources/atelier/bin/linux/.",
            crate_.display(),
            compilees,
            presentes
        )
    })
}

/// Le dossier de la crate `atelier` : celui qui porte `bin/linux/` du binaire qui tourne (le binaire garde dans le
/// depot), sinon celui ou il a ete compile (un binaire de la cible). Seul compte un dossier dont le manifeste est celui de
/// l'atelier.
fn dossier_de_la_crate() -> Option<std::path::PathBuf> {
    let est_l_atelier = |d: &std::path::Path| std::fs::read_to_string(d.join("Cargo.toml")).is_ok_and(|t| t.contains("name = \"atelier\""));
    let a_cote = std::env::current_exe().ok().and_then(|b| b.parent()?.parent()?.parent().map(std::path::Path::to_path_buf));
    let compile_ici = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    a_cote.into_iter().chain([compile_ici]).find(|d| est_l_atelier(d))
}
