//! `compilateur <article.xml>` : l'article d'un code, en francais type ; `compilateur <IDCC.json> <KALIARTI>` : celui d'une convention.

use officiel::article::Article;

fn rendu() -> Result<String, String> {
    let dit = |e: socle::echec::Echec| e.phrase;
    let mut demande = std::env::args().skip(1);
    let chemin = demande.next().ok_or("compilateur <article.xml>, ou <IDCC.json> <KALIARTI>")?;
    let texte = std::fs::read_to_string(&chemin).map_err(|e| format!("{} : {}", chemin, e))?;
    let article = match demande.next() {
        Some(id) => Article::de_la_convention(&serde_json::from_str(&texte).map_err(|e| e.to_string())?, &officiel::dila::Kaliarti::lire(&id).map_err(dit)?),
        None => Article::de_la_dila(&texte),
    };
    let rendu = compilateur::Langue::du_depot()?.francais_type(&article.map_err(dit)?)?;
    let a_relire: String = rendu.a_relire.iter().map(|r| format!("- {}\n", r)).collect();
    Ok(format!("{}\nÀ RELIRE\n{}", rendu.regles.join("\n"), a_relire))
}

fn main() -> std::process::ExitCode {
    match rendu() {
        Ok(t) => {
            print!("{}", t);
            std::process::ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{}", e);
            std::process::ExitCode::FAILURE
        }
    }
}
