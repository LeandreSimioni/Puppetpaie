//! LES GESTES DU POSTE : ouvrir un fichier ou un dossier dans l'explorateur, ouvrir une adresse dans le navigateur. Ce
//! ne sont pas des gestes du logiciel mais de l'outil qui regarde :
//! une route rend le chemin, la fenetre l'ouvre (`window.pywebview.api.ouvrir`, servi par
//! `interface::Fenetre::lanceur`) ; en ligne de commande, le LLM lit le chemin. Un geste de la compagnie en prend aussi
//! (une adresse a ouvrir, une chaine PowerShell) : ils n'ont besoin de rien au-dessus de la compagnie.

use std::path::{Component, Path};
#[cfg(not(target_os = "wasi"))]
use std::process::Command;
#[cfg(unix)]
use std::process::Stdio;

use socle::echec::R;

/// CE QUE LE LOGICIEL FAIT MONTRER A L'ONGLET, dans le navigateur (la cible WASI) : il n'a aucun programme du poste a
/// lancer ; c'est l'hote de l'onglet qui montre (`disque::systeme::montrer_par_l_hote`).
#[cfg(target_os = "wasi")]
#[derive(serde::Serialize)]
struct AMontrer<'a> {
    /// Un fichier ou un dossier du disque du module.
    chemin: &'a str,
}

/// Dans le navigateur, l'onglet montre lui-meme le fichier ou le dossier ; s'il ne le prend pas, l'erreur le dit comme
/// un programme qui manque.
#[cfg(target_os = "wasi")]
fn montrer_dans_l_onglet(chemin: &Path) -> std::io::Result<()> {
    let quoi = AMontrer { chemin: &chemin.to_string_lossy() };
    match disque::systeme::montrer_par_l_hote(socle::ecriture::json_en_ligne(&quoi).as_bytes()) {
        true => Ok(()),
        false => Err(std::io::Error::new(std::io::ErrorKind::NotFound, "l'onglet du navigateur ne l'a pas montré")),
    }
}

/// Dans le navigateur, le logiciel n'ouvre aucune adresse : la page ouvre ses liens elle-meme.
#[cfg(target_os = "wasi")]
fn rien_ne_se_lance() -> std::io::Result<()> {
    Err(std::io::Error::new(std::io::ErrorKind::Unsupported, "dans le navigateur, le logiciel ne lance aucun programme"))
}

/// CE QU'ON SAIT D'UN FICHIER OU D'UN DOSSIER QU'ON A FAIT OUVRIR AU POSTE : la phrase de l'ecran (« Dossier ouvert : … »,
/// l'explorateur peut s'ouvrir derriere la fenetre ; ou, quand aucun programme ne l'a ouvert, ou il est), et le PDF
/// qu'aucun programme n'a ouvert, que l'ecran affiche alors lui-meme (Leandre, 24/12/2026 : « S'il n'y a pas d'afficheur
/// de PDF, ça l'affiche quand même »).
pub struct OuvertureAuPoste {
    pub phrase: String,
    pub pdf: Option<PdfPasOuvert>,
}

/// Un PDF qu'aucun programme du poste n'a ouvert : son nom et ses octets.
pub struct PdfPasOuvert {
    pub nom: String,
    pub octets: Vec<u8>,
}

/// Le temps laisse au programme qui ouvre (`open`, `xdg-open`) pour dire qu'il n'a pas pu : il rend la main des que c'est
/// ouvert ou refuse ; s'il tourne encore, c'est qu'il montre le fichier lui-meme.
#[cfg(unix)]
const REPONSE_DU_POSTE: std::time::Duration = std::time::Duration::from_secs(3);

/// Lance le programme `c` qui ouvre un fichier, et attend ce qu'il en dit ; un code de sortie qui n'est pas zero est un
/// fichier que rien n'a ouvert (`xdg-open` : 3, aucun programme ; 4, l'ouverture a echoue. `open` : 1).
#[cfg(unix)]
fn lancer_et_savoir(mut c: Command) -> std::io::Result<()> {
    let mut p = c.stdout(Stdio::null()).stderr(Stdio::null()).spawn()?;
    let (dire, savoir) = std::sync::mpsc::channel();
    std::thread::spawn(move || dire.send(p.wait()).ok());
    match savoir.recv_timeout(REPONSE_DU_POSTE) {
        Ok(Ok(fin)) if !fin.success() => Err(std::io::Error::other(format!("le programme qui ouvre a rendu {}", fin))),
        Ok(Err(e)) => Err(e),
        // Ouvert ; ou il tourne encore.
        Ok(Ok(_)) | Err(_) => Ok(()),
    }
}

/// Ouvre un fichier ou un dossier dans le programme du poste (l'explorateur, le lecteur PDF). `Err` : il n'existe pas.
/// Dans le navigateur, c'est l'onglet qui le montre (`montrer_dans_l_onglet`).
pub fn ouvrir(chemin: &Path) -> R<OuvertureAuPoste> {
    // Une piece de l'Historique arrive en `retours/...` (barres droites) jointe a la racine : Windows lit le fichier,
    // mais l'explorateur ne reconnait pas le chemin et ouvre « Documents » a la place.
    #[cfg(windows)]
    let r = match est_un_pdf(chemin) && !disque::systeme::un_programme_ouvre(".pdf") {
        true => Err(std::io::Error::new(std::io::ErrorKind::NotFound, "aucun programme n'ouvre les PDF")),
        false => Command::new("explorer").arg(separateurs_windows(&chemin.to_string_lossy())).spawn().map(|_| ()),
    };
    #[cfg(target_os = "macos")]
    let r = lancer_et_savoir({
        let mut c = Command::new("open");
        c.arg(chemin);
        c
    });
    #[cfg(all(unix, not(target_os = "macos")))]
    let r = lancer_et_savoir({
        let mut c = Command::new("xdg-open");
        c.arg(chemin);
        c
    });
    #[cfg(target_os = "wasi")]
    let r = montrer_dans_l_onglet(chemin);
    match r {
        Ok(_) if chemin.is_dir() => Ok(OuvertureAuPoste { phrase: format!("Dossier ouvert : {}", chemin.display()), pdf: None }),
        // Ce qui s'ouvre se nomme : si le poste n'a pas de programme pour le montrer, on sait ou le prendre.
        Ok(_) => Ok(OuvertureAuPoste { phrase: format!("Ouvert : {}", chemin.display()), pdf: None }),
        Err(e) => pas_ouvert(chemin, &e),
    }
}

fn est_un_pdf(chemin: &Path) -> bool {
    chemin.extension().is_some_and(|x| x.eq_ignore_ascii_case("pdf"))
}

/// Ce que dit un fichier qu'aucun programme du poste n'a ouvert : s'il est ecrit, ou il est, et le PDF lui-meme ; sinon,
/// qu'il manque.
fn pas_ouvert(chemin: &Path, e: &std::io::Error) -> R<OuvertureAuPoste> {
    if !chemin.exists() {
        return Err(socle::echec::refus_avec(
            "Ce fichier n'existe pas : rien à ouvrir.",
            socle::echec::Lieu { chemin: Some(chemin.to_string_lossy().into_owned()), detail: Some(e.to_string()), ..Default::default() },
        ));
    }
    let quoi = if chemin.is_dir() {
        "Le dossier"
    } else if est_un_pdf(chemin) {
        let octets = disque::fichiers::octets(chemin).map_err(|e| socle::echec::du_disque(&chemin, &e))?;
        let nom = chemin.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        return Ok(OuvertureAuPoste { phrase: format!("Aucun programme de cet ordinateur n'a ouvert ce PDF : il s'affiche ici. Il est là : {}.", chemin.display()), pdf: Some(PdfPasOuvert { nom, octets }) });
    } else {
        "Le fichier"
    };
    Ok(OuvertureAuPoste { phrase: format!("{} est là : {}. Aucun programme du poste ne l'a ouvert.", quoi, chemin.display()), pdf: None })
}

/// Un chemin tel que l'explorateur de Windows le comprend : rien que des barres inverses.
pub fn separateurs_windows(chemin: &str) -> String {
    chemin.replace('/', "\\")
}

/// Ouvre une adresse dans le navigateur du poste. Dans le navigateur, le logiciel ne lance rien : le refus le dit.
pub fn ouvrir_adresse(url: &socle::adresse::Url) -> R<()> {
    // En essai, le garde-fou reseau : aucun navigateur vers une adresse reelle.
    disque::garde_reseau::directe(&disque::garde_reseau::hote_de(url.texte()))?;
    #[cfg(windows)]
    let r = Command::new("rundll32").args(["url.dll,FileProtocolHandler", url.texte()]).spawn().map(|_| ());
    #[cfg(target_os = "macos")]
    let r = Command::new("open").arg(url.texte()).spawn().map(|_| ());
    #[cfg(all(unix, not(target_os = "macos")))]
    let r = Command::new("xdg-open").arg(url.texte()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map(|_| ());
    #[cfg(target_os = "wasi")]
    let r = rien_ne_se_lance();
    r.map_err(|e| socle::refus!("Le navigateur ne s'ouvre pas : {}.", e))
}

/// Ouvre dans le navigateur du poste une adresse de l'editeur : en https, sur `auteur::SITES` ou l'un de leurs
/// sous-domaines, sans identifiant ni port. Toute autre adresse est refusee : la page ne fait pas ouvrir n'importe quoi
/// au poste.
pub fn ouvrir_site(url: &socle::adresse::Url) -> R<()> {
    // L'hote : ce qui suit `https://`, jusqu'au chemin, a la requete ou au fragment.
    let hote = url.texte().strip_prefix("https://").and_then(|r| r.split(['/', '?', '#']).next());
    let permis = hote.is_some_and(|h| !h.contains(['@', ':', '\\']) && super::auteur::SITES.iter().any(|s| h == *s || h.ends_with(&format!(".{}", s))));
    if !permis {
        return Err(socle::refus!("La fenêtre n'ouvre que les sites de l'éditeur ({}).", super::auteur::SITES.join(", ")));
    }
    ouvrir_adresse(url)
}

/// Un texte pour une chaine PowerShell entre apostrophes : chaque apostrophe se double, et PowerShell en reconnait
/// cinq (l'apostrophe droite et les quatre typographiques U+2018 a U+201B) ; rien d'autre n'y est special.
pub fn entre_apostrophes_powershell(t: &str) -> String {
    let mut s = String::with_capacity(t.len());
    for c in t.chars() {
        if matches!(c, '\'' | '\u{2018}' | '\u{2019}' | '\u{201A}' | '\u{201B}') {
            s.push(c);
        }
        s.push(c);
    }
    s
}

/// Ce que la fenetre ouvre pour la page d'une compagnie : `chemin`, tel qu'une route l'a rendu, relatif a la compagnie
/// ou absolu dans la compagnie (chaque route rend un chemin sous sa racine) ; jamais par `..`, jamais hors d'elle, sauf la
/// copie qu'ouvre la piece d'une annee close (`SortiesDuMois::a_ouvrir`). `creer` : un dossier de la compagnie qui manque
/// se cree (la boite `import/`).
pub fn ouvrir_pour_la_page(racine: &Path, chemin: &str, creer: bool) -> R<OuvertureAuPoste> {
    let p = Path::new(chemin.trim());
    if chemin.trim().is_empty() || p.components().any(|c| c == Component::ParentDir) {
        return Err(socle::echec::refus_avec("Ce chemin ne mène à rien à ouvrir.", socle::echec::Lieu { chemin: Some(chemin.to_string()), ..Default::default() }));
    }
    // Un chemin relatif passe par la porte des sorties d'un mois : la piece d'une annee close s'ouvre par sa copie.
    if !p.is_absolute() {
        let a_ouvrir = documents::sorties_du_mois::SortiesDuMois::a_ouvrir(racine, &socle::fichiers::CheminRelatif::du(p)?)?.map_err(documents::sorties_du_mois::PasDansLArchive::refus)?;
        if !a_ouvrir.starts_with(racine) {
            return ouvrir(&a_ouvrir);
        }
    }
    let f = if p.is_absolute() { p.to_path_buf() } else { racine.join(p) };
    if !f.starts_with(racine) {
        return Err(socle::echec::refus_avec("Ce chemin est hors de la compagnie : rien à ouvrir.", socle::echec::Lieu { chemin: Some(f.to_string_lossy().into_owned()), ..Default::default() }));
    }
    if creer && !f.exists() {
        std::fs::create_dir_all(&f).map_err(|e| socle::echec::du_disque(&f, &e))?;
    }
    ouvrir(&f)
}

#[cfg(test)]
mod tests {
    /// « Ouvrir la piece telle quelle » ouvrait « Documents » : l'explorateur recevait `...\prive\retours/x.xml`.
    #[test]
    fn l_explorateur_recoit_un_chemin_windows() {
        assert_eq!(
            super::separateurs_windows(r"C:\PuppetPaie\prive\retours/20261019-191514_nature45_FLUX.xml"),
            r"C:\PuppetPaie\prive\retours\20261019-191514_nature45_FLUX.xml"
        );
    }
}
