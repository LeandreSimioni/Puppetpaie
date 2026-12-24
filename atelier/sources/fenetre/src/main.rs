//! PuppetPaie : la fenetre. Le serveur de la fenetre (`moteur::interface`) tourne dans ce processus, et sa page
//! s'affiche dans une fenetre Tauri (WebView2 sous Windows, WebKit sous Mac et Linux). Les routes du moteur tournent
//! dans ce processus (`moteur::interface::api::route`). `puppetpaie COMMANDE ...` est `moteur
//! COMMANDE ...` : la ligne de commande sous Windows et sous Mac, et la mise a jour y eprouve le nouveau programme.
//!
//! Sans Tauri (un poste sans moteur de rendu), `moteur interface` ouvre la meme page dans le navigateur.

#![cfg_attr(windows, windows_subsystem = "windows")]

use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock};

use tauri::webview::{NewWindowResponse, PageLoadEvent};
use tauri::{Listener, Manager, Url, WebviewUrl, WebviewWindowBuilder, WindowEvent};
use tauri_plugin_dialog::DialogExt;

static APPLICATION: OnceLock<tauri::AppHandle> = OnceLock::new();

/// Ce que la page annonce quand elle tient la fermeture : elle pose la question d'une saisie non enregistree
/// (`fenetrePuppetPaie.tenirLaFermeture`, `cadre.js`), et l'annonce de nouveau quand on a choisi de rester.
const FERMETURE_TENUE: &str = "puppetpaie-fermeture-tenue";

/// Une fermeture demandee par le systeme (Alt+F4, la barre des taches), au regard de la page.
#[derive(Clone, Copy)]
enum Fermeture {
    /// La page n'a rien annonce (accueil, erreur, page qui se charge) : la fenetre se ferme.
    Libre,
    /// La page tient la fermeture : la demande lui est remise, et la fenetre reste.
    Tenue,
    /// La demande a ete remise, et la page n'a pas encore dit qu'on restait : la demande suivante ferme.
    Remise,
}

/// La barre de titre que la page n'a pas : pose dans chaque page de la fenetre, avant ses scripts.
/// Ce qu'il peut demander a la fenetre est borne par `capabilities/fenetre.json`.
const CADRE: &str = include_str!("cadre.js");

// Les tailles de la fenetre, en points entiers.
const LARGEUR_MIN: u32 = 700;
const HAUTEUR_MIN: u32 = 500;
/// La taille d'ouverture qu'on vise : de quoi voir un mois et ses tableaux sans prendre tout l'ecran.
const LARGEUR_VISEE: u32 = 1360;
const HAUTEUR_VISEE: u32 = 900;

/// La taille d'ouverture, en points : celle qu'on vise, sans depasser neuf dixiemes de la zone de travail de l'ecran
/// (l'ecran moins la barre des taches, ramenee en points par l'echelle de l'ecran), ni descendre sous le minimum. Sans
/// ecran connu, celle qu'on vise.
fn taille_d_ouverture(ecran: Option<tauri::Monitor>) -> (u32, u32) {
    let Some(m) = ecran else { return (LARGEUR_VISEE, HAUTEUR_VISEE) };
    let zone = m.work_area().size.to_logical::<u32>(m.scale_factor());
    let borne = |vise: u32, dispo: u32, min: u32| vise.min(dispo * 9 / 10).max(min);
    (borne(LARGEUR_VISEE, zone.width, LARGEUR_MIN), borne(HAUTEUR_VISEE, zone.height, HAUTEUR_MIN))
}

/// La fenetre revient devant (un second lancement). Le journal de la fenetre n'est pas a sa portee : ce qui ne se fait
/// pas se dit sur la sortie d'erreur, comme le reste de `main`.
fn devant() {
    if let Some(w) = APPLICATION.get().and_then(|a| a.get_webview_window("principale")) {
        if let Err(e) = w.unminimize() {
            eprintln!("La fenêtre ne se déplie pas : {}.", e);
        }
        if let Err(e) = w.show() {
            eprintln!("La fenêtre ne se montre pas : {}.", e);
        }
        if let Err(e) = w.set_focus() {
            eprintln!("La fenêtre ne prend pas la main : {}.", e);
        }
    }
}

/// Les fenetres de la convention, a cote de la principale (`a_cote`) : une par lien, `convention-1`, `convention-2`…
const CONVENTION: &str = "convention-";
/// Le numero de la prochaine fenetre de la convention.
static PROCHAINE_CONVENTION: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(1);

/// La petite fenetre de l'assistant (`l_assistant`) : une seule, sa taille a l'ouverture et la plus petite.
const ASSISTANT: &str = "assistant";
const TAILLE_DE_L_ASSISTANT: (u32, u32) = (380, 460);
const TAILLE_MIN_DE_L_ASSISTANT: (u32, u32) = (300, 320);
/// Son ecart au coin de la principale.
const ECART_DE_L_ASSISTANT: u32 = 20;

/// LA PETITE FENETRE DE L'ASSISTANT (`routes::assistant::CHEMIN`), que son rond ouvre (Leandre, 23/12/2026 : « vraiment
/// une deuxieme fenetre […] hors de la fenetre ») : toujours au-dessus, en bas a droite de la principale, qu'on pose ou l'on
/// veut, meme sur un autre ecran ; sa page lui tient lieu de barre (`CADRE`). Deja ouverte, elle revient devant.
fn l_assistant(app: &tauri::AppHandle, profil: std::path::PathBuf, page: Url) -> tauri::Result<()> {
    if let Some(ouverte) = app.get_webview_window(ASSISTANT) {
        ouverte.unminimize()?;
        return ouverte.set_focus();
    }
    let (largeur, hauteur) = TAILLE_DE_L_ASSISTANT;
    let mut fenetre = WebviewWindowBuilder::new(app, ASSISTANT, WebviewUrl::External(page))
        .title("PuppetPaie · assistant")
        .decorations(false)
        .always_on_top(true)
        .inner_size(largeur.into(), hauteur.into())
        .min_inner_size(TAILLE_MIN_DE_L_ASSISTANT.0.into(), TAILLE_MIN_DE_L_ASSISTANT.1.into())
        .initialization_script(CADRE)
        .data_directory(profil);
    if let Some(principale) = app.get_webview_window("principale") {
        let echelle = principale.scale_factor()?;
        let (mut coin, taille) = (principale.outer_position()?, principale.outer_size()?);
        let sienne = tauri::LogicalSize::new(largeur + ECART_DE_L_ASSISTANT, hauteur + ECART_DE_L_ASSISTANT).to_physical::<u32>(echelle);
        coin.x = coin.x.saturating_add_unsigned(taille.width.saturating_sub(sienne.width));
        coin.y = coin.y.saturating_add_unsigned(taille.height.saturating_sub(sienne.height));
        let coin: tauri::LogicalPosition<_> = coin.to_logical(echelle);
        fenetre = fenetre.position(coin.x, coin.y);
    }
    fenetre.build().map(|_| ())
}

/// UNE PAGE QUE LA PAGE OUVRE DANS UN NOUVEL ONGLET (`target="_blank"`, `window.open`). La convention, servie par la
/// fenetre (`routes::convention::CHEMIN`, sur l'origine de la page) : une fenetre neuve du logiciel par lien (Leandre,
/// 28/11/2026 : « une par lien »), avec sa barre a elle, qu'on ferme ou garde a cote. Elle a le profil de la
/// principale (`profil`) : le jeton passe en cookie lui sert. Elle se construit sur le fil de la fenetre, apres la
/// demande : la demande, elle, ne s'ouvre pas. Toute autre page s'ouvre comme avant. Une convention qui ne s'ouvre pas
/// va au journal des incidents (`Fenetre::noter_un_echec_de_la_fenetre`) : sous Windows, la sortie d'erreur ne va nulle
/// part. La petite fenetre de l'assistant s'ouvre de la meme facon (`l_assistant`).
fn a_cote(app: &tauri::AppHandle, poste: &Arc<moteur::interface::Fenetre>, origine: &Url, profil: &Path, demandee: Url) -> NewWindowResponse<tauri::Wry> {
    let de_la_page = demandee.scheme() == origine.scheme() && demandee.host_str() == origine.host_str() && demandee.port() == origine.port();
    let assistant = demandee.path() == routes::assistant::CHEMIN;
    if !de_la_page || !(assistant || demandee.path() == routes::convention::CHEMIN) {
        return NewWindowResponse::Allow;
    }
    let (a, profil, pour_l_echec) = (app.clone(), profil.to_path_buf(), poste.clone());
    let construite = app.run_on_main_thread(move || {
        if assistant {
            if let Err(e) = l_assistant(&a, profil, demandee) {
                pour_l_echec.noter_un_echec_de_la_fenetre("fenetre::l_assistant", &format!("La fenêtre de l'assistant ne s'ouvre pas : {}.", e));
            }
            return;
        }
        let etiquette = format!("{}{}", CONVENTION, PROCHAINE_CONVENTION.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
        let ecran = match a.primary_monitor() {
            Ok(m) => m,
            Err(e) => {
                eprintln!("L'écran ne se lit pas ({}) : la convention s'ouvre à la taille visée.", e);
                None
            }
        };
        let (largeur, hauteur) = taille_d_ouverture(ecran);
        if let Err(e) = WebviewWindowBuilder::new(&a, etiquette, WebviewUrl::External(demandee))
            .title("PuppetPaie · convention")
            .inner_size(largeur.into(), hauteur.into())
            .min_inner_size(LARGEUR_MIN.into(), HAUTEUR_MIN.into())
            .data_directory(profil)
            .build()
        {
            pour_l_echec.noter_un_echec_de_la_fenetre("fenetre::a_cote", &format!("La fenêtre de la convention ne s'ouvre pas : {}.", e));
        }
    });
    if let Err(e) = construite {
        poste.noter_un_echec_de_la_fenetre("fenetre::a_cote", &format!("La fenêtre demandée ne se prépare pas : {}.", e));
    }
    NewWindowResponse::Deny
}

/// « ENREGISTRER SOUS » DU SYSTEME (`moteur::interface::EnregistrerSous`), devant la fenetre principale, le nom `nom`
/// propose : il rend ou enregistrer, rien si l'on a annule. Il attend la personne : comme le selecteur de dossier, il ne
/// s'appelle jamais sur le fil de la fenetre.
fn enregistrer_sous(app: &tauri::AppHandle, nom: &str) -> socle::echec::R<Option<std::path::PathBuf>> {
    let mut choix = app.dialog().file().set_file_name(nom);
    if let Some(fenetre) = app.get_webview_window("principale") {
        choix = choix.set_parent(&fenetre);
    }
    match choix.blocking_save_file() {
        None => Ok(None),
        Some(choisi) => choisi.into_path().map(Some).map_err(|e| socle::refus!("L'endroit choisi ne se lit pas comme un fichier du disque : {}.", e)),
    }
}

/// LE SELECTEUR DE DOSSIER DU SYSTEME (`moteur::interface::ChoisirUnDossier`), devant la fenetre principale : sous
/// Windows, la fenetre de l'explorateur en mode dossier. Il s'ouvre depuis `depuis` s'il est dit ; il rend le dossier
/// choisi, rien si l'on a annule. Il attend la personne : il ne s'appelle jamais sur le fil de la fenetre (les gestes
/// de la page arrivent sur ceux du serveur).
fn choisir_un_dossier(app: &tauri::AppHandle, depuis: Option<&Path>) -> socle::echec::R<Option<std::path::PathBuf>> {
    let mut choix = app.dialog().file();
    if let Some(fenetre) = app.get_webview_window("principale") {
        choix = choix.set_parent(&fenetre);
    }
    if let Some(d) = depuis {
        choix = choix.set_directory(d);
    }
    match choix.blocking_pick_folder() {
        None => Ok(None),
        Some(choisi) => choisi.into_path().map(Some).map_err(|e| socle::refus!("Le dossier choisi ne se lit pas comme un dossier du disque : {}.", e)),
    }
}

fn main() -> std::process::ExitCode {
    let args = socle::ligne::arguments();
    match args.first().map(socle::ligne::Argument::texte) {
        None => {}
        // L'argument que macOS ajoute encore a un programme lance depuis le Finder : la fenetre s'ouvre.
        Some(p) if p.starts_with("-psn") => {}
        // Le lanceur Linux demande si la fenetre peut s'ouvrir : le programme se charge (WebKitGTK est la), et un ecran.
        Some("--peut-ouvrir") => {
            let ecran = |n: &str| std::env::var_os(n).is_some_and(|v| !v.is_empty());
            let ok = cfg!(any(windows, target_os = "macos")) || ecran("DISPLAY") || ecran("WAYLAND_DISPLAY");
            return if ok { std::process::ExitCode::SUCCESS } else { std::process::ExitCode::FAILURE };
        }
        // Le relais de la mise a jour (`compagnie::maj`) : lance depuis le `maj/` de l'installation, il bascule puis rouvre la fenetre.
        Some("maj-relais") => return compagnie::maj::relais(&args[1..]),
        // Le relais du deplacement (`compagnie::deplacement`) : lance du dossier temporaire du poste, il deplace
        // l'installation puis rouvre la fenetre la ou elle est.
        Some(compagnie::deplacement::RELAIS) => return compagnie::deplacement::relais(&args[1..]),
        // Tout le reste est la ligne de commande du moteur, la meme que celle de `moteur` : sous Mac et sous Windows, ce
        // programme est le seul. Une commande inconnue y rend l'aide, et n'ouvre pas la fenetre.
        Some(_) => {
            let Some(fin) = moteur::commandes::ligne_de_commande(&args, Vec::new()) else {
                eprintln!("Cette commande ne se lit pas : une option inconnue, ou sans sa valeur. « aide » donne les commandes.");
                return std::process::ExitCode::from(2);
            };
            return fin;
        }
    }

    if let Err(e) = compagnie::installation::fixer_le_code() {
        eprintln!("La fenêtre ne démarre pas : {}", e.en_lignes());
        return std::process::ExitCode::FAILURE;
    }
    // Le logiciel qui se deplace (`compagnie::deplacement`) : rien ne s'y ouvre, pas meme le verrou (il ecrit dans
    // l'installation) ; une boite dit pourquoi, et un deplacement arrete en route se reprend.
    if compagnie::deplacement::en_cours_au_lancement() {
        return std::process::ExitCode::SUCCESS;
    }
    // UNE FENETRE PAR INSTALLATION (`compagnie::instance`). Celle de cette installation est deja
    // ouverte : elle revient devant. Une AUTRE installation ouverte sur le poste ne change rien : chacune a son creneau
    // (son verrou et le port de sa page), et elles s'ouvrent cote a cote.
    let prise = match moteur::interface::prendre_instance(devant) {
        Ok(compagnie::instance::Instance::Tenue(p)) => p,
        Ok(compagnie::instance::Instance::Devant) => return std::process::ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("La fenêtre ne démarre pas : {}.", e);
            return std::process::ExitCode::FAILURE;
        }
    };
    // Un deplacement demande en ligne de commande part ICI, avant toute fenetre : le relais attend notre fin, deplace
    // l'installation et rouvre la fenetre la ou elle est.
    if compagnie::deplacement::au_lancement() {
        return std::process::ExitCode::SUCCESS;
    }
    // Une livraison de fictives prete se pose (`compagnie::maj::poser_les_fictives_pretes`), et le reste d'une
    // compagnie supprimee s'efface (`suppression::effacer_les_restes`).
    moteur::interface::preparer_l_installation();
    // Une version prete s'applique ICI, avant toute fenetre : le relais attend notre fin, bascule et ouvre la neuve.
    if compagnie::maj::au_lancement() {
        return std::process::ExitCode::SUCCESS;
    }
    // Sinon le logiciel cherche, en fond, une version plus recente pour l'installation : elle s'appliquera au prochain
    // lancement.
    compagnie::maj::chercher_en_fond();
    let (fenetre, port) = match moteur::interface::demarrer(moteur::interface::VEILLE, &prise) {
        Ok(x) => x,
        Err(e) => {
            eprintln!("La fenêtre ne démarre pas : {}.", e);
            return std::process::ExitCode::FAILURE;
        }
    };
    // LE PROFIL DU NAVIGATEUR DE LA FENETRE, a elle (WebView2 sous Windows, WebKit ailleurs) : un par fenetre
    // (`instance::dossier_local`), jamais celui d'une autre installation ouverte a cote -- ses cookies, ce qu'elle a
    // retenu, et son processus de rendu.
    let profil = fenetre.dossier_local().join("webview");
    let adresse = fenetre.adresse("127.0.0.1", port);
    let pour_fermer: Arc<Mutex<Option<tauri::AppHandle>>> = Arc::new(Mutex::new(None));
    let poignee = pour_fermer.clone();
    *fenetre.fermer.lock().unwrap() =Some(Box::new(move || match poignee.lock().unwrap().clone() {
        Some(a) => {
            lever_le_temoin();
            a.exit(0);
            true
        }
        None => false,
    }));

    // LA CROIX FERME PAR LE CHEMIN DU BOUTON (`Fenetre::fermer_le_logiciel`) : un envoi en fond va d'abord au bout.
    let pour_la_croix = fenetre.clone();
    // Le serveur, ou les fenetres de la convention notent ce qui ne s'ouvre pas ou ne se ferme pas (`a_cote`).
    let poste = fenetre.clone();
    let pour_choisir = fenetre.clone();
    let resultat = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(move |app| {
            if APPLICATION.set(app.handle().clone()).is_err() {
                eprintln!("La poignée de la fenêtre était déjà posée : un second lancement ramène la première.");
            }
            *pour_fermer.lock().unwrap() =Some(app.handle().clone());
            // La page voit le selecteur de dossier (`choisir_dossier`) des que la fenetre Tauri est la.
            let poignee = app.handle().clone();
            *pour_choisir.choisir_un_dossier.lock().unwrap() = Some(Arc::new(move |depuis| choisir_un_dossier(&poignee, depuis)));
            // Et « Enregistrer sous » (`enregistrer_sous`), pour un fichier que le logiciel a ecrit.
            let poignee = app.handle().clone();
            *pour_choisir.enregistrer_sous.lock().unwrap() = Some(Arc::new(move |nom| enregistrer_sous(&poignee, nom)));
            let url: Url = adresse.parse().map_err(|e| format!("adresse illisible : {}", e))?;
            let (pour_a_cote, poste_a_cote, origine, profil_a_cote) = (app.handle().clone(), poste.clone(), url.clone(), profil.clone());
            // UNE FENETRE SANS BARRE NOIRE, OUVERTE UNE FOIS. Pas de bordure systeme : le haut de la
            // fenetre est le bandeau de la page, et `cadre.js` en fait la barre de titre (tirer, double-clic, les trois
            // boutons). Elle s'ouvre a sa taille, centree, et n'en change plus : l'ancienne s'ouvrait en 1200 x 800
            // puis s'agrandissait aussitot, « ca a l'air de le faire et apres ca le fait plus ».
            // Un ecran qui ne se lit pas : la taille qu'on vise, et l'erreur dite.
            let ecran = match app.primary_monitor() {
                Ok(m) => m,
                Err(e) => {
                    eprintln!("L'écran ne se lit pas ({}) : la fenêtre s'ouvre à la taille visée.", e);
                    None
                }
            };
            let (largeur, hauteur) = taille_d_ouverture(ecran);
            // FERMER PAR LE SYSTEME POSE LA MEME QUESTION QUE LE BOUTON. Une page qui tient la fermeture l'annonce
            // (`FERMETURE_TENUE`) ; chaque page qui se charge repart sans rien tenir. Une demande du systeme est remise
            // a la page qui la tient (`fenetrePuppetPaie.fermer()`, le chemin du bouton), et la fenetre reste : c'est
            // la page qui la ferme, ou qui annonce de nouveau qu'elle la tient si l'on reste. Une page qui ne l'a pas
            // annoncee, ou qui n'a pas repondu a la demande d'avant, ne retient pas la fenetre.
            let fermeture = Arc::new(Mutex::new(Fermeture::Libre));
            let au_chargement = fermeture.clone();
            let w = WebviewWindowBuilder::new(app, "principale", WebviewUrl::External(url))
                .title("PuppetPaie")
                .decorations(false)
                .inner_size(largeur.into(), hauteur.into())
                .min_inner_size(LARGEUR_MIN.into(), HAUTEUR_MIN.into())
                .center()
                .initialization_script(CADRE)
                .data_directory(profil)
                // Le glisser-déposer de la page (une ligne d'une carte à l'autre, un fichier lâché sur l'import) : sous
                // Windows, le gestionnaire de Tauri remplace celui de WebView2 et la page ne reçoit plus rien (doc de
                // `disable_drag_drop_handler`).
                .disable_drag_drop_handler()
                .on_new_window(move |demandee, _| a_cote(&pour_a_cote, &poste_a_cote, &origine, &profil_a_cote, demandee))
                .on_page_load(move |principale, chargement| {
                    if let PageLoadEvent::Started = chargement.event() {
                        *au_chargement.lock().unwrap() = Fermeture::Libre;
                        // La page de la compagnie s'en va : la conversation de l'assistant, qui la lisait, aussi.
                        if let Some(assistant) = principale.app_handle().get_webview_window(ASSISTANT) {
                            if let Err(e) = assistant.destroy() {
                                eprintln!("La fenêtre de l'assistant ne se ferme pas : {}.", e);
                            }
                        }
                    }
                })
                .build()?;
            let tenue = fermeture.clone();
            w.listen(FERMETURE_TENUE, move |_| *tenue.lock().unwrap() = Fermeture::Tenue);
            let page = w.clone();
            let (pour_la_convention, poste_a_la_fermeture) = (app.handle().clone(), poste.clone());
            w.on_window_event(move |evenement| {
                // LA PRINCIPALE PARTIE, LES CONVENTIONS ET L'ASSISTANT AUSSI : le logiciel se ferme avec sa derniere fenetre.
                if let WindowEvent::Destroyed = evenement {
                    for (etiquette, c) in pour_la_convention.webview_windows() {
                        if etiquette.starts_with(CONVENTION) || etiquette == ASSISTANT {
                            if let Err(e) = c.destroy() {
                                poste_a_la_fermeture
                                    .noter_un_echec_de_la_fenetre("fenetre::main", &format!("La fenêtre « {} » ne se ferme pas avec le logiciel : {}.", etiquette, e));
                            }
                        }
                    }
                    return;
                }
                let WindowEvent::CloseRequested { api, .. } = evenement else { return };
                let mut etat = fermeture.lock().unwrap();
                // La fenetre reste le temps qu'un envoi en fond aille au bout (le bandeau le dit), puis le logiciel se
                // ferme ; sur un fil a part : la fenetre continue de se dessiner pendant l'attente.
                let fermer_apres_les_envois = || {
                    api.prevent_close();
                    let f = pour_la_croix.clone();
                    if std::thread::Builder::new().spawn(move || f.fermer_le_logiciel()).is_err() {
                        eprintln!("Le fil de la fermeture ne démarre pas : la fenêtre attend ici la fin des envois, figée.");
                        pour_la_croix.fermer_le_logiciel();
                    }
                };
                match *etat {
                    Fermeture::Libre | Fermeture::Remise => fermer_apres_les_envois(),
                    Fermeture::Tenue => match page.eval("window.fenetrePuppetPaie && window.fenetrePuppetPaie.fermer()") {
                        Ok(()) => {
                            api.prevent_close();
                            *etat = Fermeture::Remise;
                        }
                        Err(e) => {
                            eprintln!("La demande de fermeture ne parvient pas à la page ({}) : la fenêtre se ferme, après les envois.", e);
                            fermer_apres_les_envois();
                        }
                    },
                }
            });
            Ok(())
        })
        .build(tauri::generate_context!());
    match resultat {
        // LA FIN DE LA BOUCLE DE LA FENETRE EST UNE FERMETURE VOULUE (`RunEvent::Exit`) : la croix, le bouton, et la fin
        // de la session de Windows (WM_ENDSESSION, à l'arrêt du poste, à la mise en veille prolongée du démarrage rapide
        // ou à la déconnexion), où `tao` finit la boucle puis arrête le processus sans revenir ici.
        Ok(app) => app.run(|_, evenement| {
            if let tauri::RunEvent::Exit = evenement {
                lever_le_temoin();
            }
        }),
        Err(e) => {
            fenetre.ecrire(&format!("La fenêtre Tauri ne s'ouvre pas ({}) ; le navigateur prend le relais.\n", e));
            // Le navigateur tenu, s'il l'est, vit jusqu'a la fin ; ce qui ne s'ouvre pas, `ouvrir` le note au journal.
            let _navigateur = moteur::interface::navigateur::ouvrir(&fenetre.adresse("puppetpaie.localhost", port), &fenetre.dossier_local().join("navigateur"), &|t| fenetre.ecrire(t));
            loop {
                std::thread::sleep(std::time::Duration::from_secs(5));
                if fenetre.silence() > std::time::Duration::from_secs(300) {
                    lever_le_temoin();
                    return std::process::ExitCode::SUCCESS;
                }
            }
        }
    }
    lever_le_temoin();
    std::process::ExitCode::SUCCESS
}

/// LA FENETRE SE FERME PAR SON CHEMIN (la croix et le bouton par `fermer`, la fin de Tauri, celle de la session de
/// Windows comprise, le silence du navigateur qui l'a relayee) : son temoin part (`compagnie::fermeture`) ; seule une fermeture qui ne passe pas ici le laisse.
fn lever_le_temoin() {
    if let Err(e) = compagnie::fermeture::fermer_proprement() {
        eprintln!("Le témoin de la séance ne s'efface pas : {}", e.phrase);
    }
}
