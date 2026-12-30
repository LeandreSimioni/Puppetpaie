use disque::garde_reseau::est_locale;
use envois::redirection::{VARIABLE_DPAE, VARIABLE_DSN, VARIABLE_GOOGLE, VARIABLE_MICROSOFT};

/// Au demarrage de `moteur-atelier` : une variable posee sur autre chose qu'un serveur local arrete tout.
pub fn verifier_environnement() -> socle::echec::R<()> {
    for variable in [VARIABLE_DSN, VARIABLE_DPAE, VARIABLE_GOOGLE, VARIABLE_MICROSOFT] {
        let v = match std::env::var(variable) {
            Ok(v) => v,
            Err(std::env::VarError::NotPresent) => continue,
            Err(std::env::VarError::NotUnicode(_)) => return Err(socle::refus!("{} ne se lit pas : ce n'est pas du texte. Rien n'est parti.", variable)),
        };
        let v = v.trim();
        let locale = match socle::adresse::Url::lire(v) {
            Ok(u) => est_locale(&u),
            Err(_) => false,
        };
        if !v.is_empty() && !locale {
            return Err(socle::refus!("{} : l'atelier ne se redirige que vers un serveur local (http://127.0.0.1:PORT/...). Rien n'est parti.", variable));
        }
    }
    Ok(())
}
