//! LES APPELS AU NOYAU DE WINDOWS : la memoire du poste, le temps depuis son demarrage, le disque libre, l'heritage d'une prise d'ecoute, l'attente de
//! la fin d'un processus, la boite qui dit pourquoi le programme ne s'ouvre pas, le renommage ecrit sur le disque. C'est le seul endroit ou un entier signe est impose par l'exterieur (le `BOOL` de l'API, un
//! `i32`) et le seul bloc `unsafe` du logiciel : chaque appel rend une valeur typee (des octets, un booleen), et le reste
//! du logiciel ne voit ni l'API ni ses entiers. L'espace interdit `unsafe_code` (`deny`) : ce module le leve (et la
//! racine de la crate `onglet`, pour le seul attribut de ses exports).
//!
//! SOUS LINUX ET MACOS, la fin que le systeme demande (SIGTERM, `a_la_fin_demandee`).
//!
//! DANS LE NAVIGATEUR (WASI), l'hote JavaScript du module : la seule fonction qu'il lui fournit, le POST au filet
//! (`poster_par_l_hote`), que seule la porte du garde-fou reseau appelle (`garde_reseau::par_l_hote`).
#![allow(unsafe_code)]

#[cfg(windows)]
use std::path::Path;
#[cfg(windows)]
use std::time::Duration;

/// La memoire physique du poste, en octets : (totale, disponible) ; la raison de l'API sinon.
#[cfg(windows)]
pub fn memoire_physique() -> std::io::Result<(u64, u64)> {
    #[repr(C)]
    struct EtatMemoire {
        longueur: u32,
        charge: u32,
        physique_totale: u64,
        physique_libre: u64,
        pagination_totale: u64,
        pagination_libre: u64,
        virtuelle_totale: u64,
        virtuelle_libre: u64,
        etendue_libre: u64,
    }
    extern "system" {
        fn GlobalMemoryStatusEx(etat: *mut EtatMemoire) -> i32;
    }
    let mut e = EtatMemoire {
        longueur: std::mem::size_of::<EtatMemoire>() as u32,
        charge: 0,
        physique_totale: 0,
        physique_libre: 0,
        pagination_totale: 0,
        pagination_libre: 0,
        virtuelle_totale: 0,
        virtuelle_libre: 0,
        etendue_libre: 0,
    };
    // SAFETY : la structure est celle de MEMORYSTATUSEX, sa longueur posee comme l'appel l'exige.
    match unsafe { GlobalMemoryStatusEx(&mut e) } != 0 {
        true => Ok((e.physique_totale, e.physique_libre)),
        false => Err(std::io::Error::last_os_error()),
    }
}

/// Le temps ecoule depuis le demarrage du systeme, en millisecondes (`GetTickCount64`, qui compte aussi la veille et
/// l'hibernation, et ne revient pas a zero apres un arret en demarrage rapide, qui est une hibernation du noyau).
#[cfg(windows)]
pub fn depuis_le_demarrage_ms() -> u64 {
    extern "system" {
        fn GetTickCount64() -> u64;
    }
    // SAFETY : un appel sans argument, qui ne peut pas echouer.
    unsafe { GetTickCount64() }
}

/// Le disque libre la ou vit `p`, en octets, pour l'utilisateur qui appelle ; la raison de l'API sinon.
#[cfg(windows)]
pub fn disque_libre(p: &Path) -> std::io::Result<u64> {
    use std::os::windows::ffi::OsStrExt;
    extern "system" {
        fn GetDiskFreeSpaceExW(dossier: *const u16, libre_appelant: *mut u64, total: *mut u64, libre_total: *mut u64) -> i32;
    }
    let large: Vec<u16> = p.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
    let (mut libre, mut total, mut libre_total) = (0u64, 0u64, 0u64);
    // SAFETY : un chemin termine par zero, trois sorties vivantes.
    match unsafe { GetDiskFreeSpaceExW(large.as_ptr(), &mut libre, &mut total, &mut libre_total) } != 0 {
        true => Ok(libre),
        false => Err(std::io::Error::last_os_error()),
    }
}

/// Un programme du poste ouvre-t-il les fichiers d'extension `extension` (« .pdf ») ? `AssocQueryStringW` le nomme, present
/// sur le disque (`ASSOCF_VERIFY`), et ce n'est pas `OpenWith.exe`, qui demande lequel prendre ; une application du
/// Microsoft Store n'a pas de programme, mais son identifiant.
#[cfg(windows)]
pub fn un_programme_ouvre(extension: &str) -> bool {
    #[link(name = "shlwapi")]
    extern "system" {
        fn AssocQueryStringW(options: u32, quoi: i32, association: *const u16, verbe: *const u16, sortie: *mut u16, longueur: *mut u32) -> i32;
    }
    const ASSOCF_VERIFY: u32 = 0x40;
    const ASSOCSTR_EXECUTABLE: i32 = 2;
    const ASSOCSTR_APPID: i32 = 21;
    let large: Vec<u16> = extension.encode_utf16().chain(std::iter::once(0)).collect();
    [ASSOCSTR_EXECUTABLE, ASSOCSTR_APPID].into_iter().any(|quoi| {
        let mut sortie = [0u16; 1024];
        let mut longueur = 1024u32;
        // SAFETY : un texte termine par zero, aucun verbe, une sortie vivante dont la longueur est dite ; S_OK vaut zero.
        let rendu = unsafe { AssocQueryStringW(ASSOCF_VERIFY, quoi, large.as_ptr(), std::ptr::null(), sortie.as_mut_ptr(), &mut longueur) };
        let nomme: Vec<u16> = sortie.iter().copied().take_while(|c| *c != 0).collect();
        rendu == 0 && !nomme.is_empty() && !String::from_utf16_lossy(&nomme).to_ascii_lowercase().ends_with("openwith.exe")
    })
}

/// UNE BOITE DE WINDOWS qui dit `texte` sous le titre `titre`, et attend qu'on la ferme (`MessageBoxW`, bouton OK,
/// icone d'information) : ce que dit un programme qui ne s'ouvre pas, quand il n'a ni fenetre ni console.
#[cfg(windows)]
pub fn dire_dans_une_boite(titre: &str, texte: &str) {
    #[link(name = "user32")]
    extern "system" {
        fn MessageBoxW(fenetre: isize, texte: *const u16, titre: *const u16, genre: u32) -> i32;
    }
    const MB_ICONINFORMATION: u32 = 0x40;
    // Sans fenetre a nous, la boite s'ouvrirait derriere les autres : devant, et au-dessus.
    const MB_SETFOREGROUND: u32 = 0x0001_0000;
    const MB_TOPMOST: u32 = 0x0004_0000;
    let large = |t: &str| t.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    let (t, x) = (large(titre), large(texte));
    // SAFETY : deux textes termines par zero, vivants le temps de l'appel ; aucune fenetre parente.
    unsafe {
        MessageBoxW(0, x.as_ptr(), t.as_ptr(), MB_ICONINFORMATION | MB_SETFOREGROUND | MB_TOPMOST);
    }
}

/// RENOMME `de` EN `vers` (qu'il remplace), SUR LE DISQUE avant de rendre la main : `MoveFileExW` avec
/// `MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH` (« the function does not return until the file is actually
/// moved on the disk »). Pour un journal qui doit tenir a une coupure de courant (`ecriture::ecrire_json_sur_le_disque`).
#[cfg(windows)]
pub fn renommer_sur_le_disque(de: &Path, vers: &Path) -> std::io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    extern "system" {
        fn MoveFileExW(de: *const u16, vers: *const u16, drapeaux: u32) -> i32;
    }
    const MOVEFILE_REPLACE_EXISTING: u32 = 0x1;
    const MOVEFILE_WRITE_THROUGH: u32 = 0x8;
    let large = |p: &Path| p.as_os_str().encode_wide().chain(std::iter::once(0)).collect::<Vec<u16>>();
    let (d, v) = (large(de), large(vers));
    // SAFETY : deux chemins termines par zero, vivants le temps de l'appel.
    match unsafe { MoveFileExW(d.as_ptr(), v.as_ptr(), MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH) } != 0 {
        true => Ok(()),
        false => Err(std::io::Error::last_os_error()),
    }
}

/// La prise `l` ne passe plus a un processus enfant : son drapeau d'heritage tombe.
#[cfg(windows)]
pub fn sans_heritage(l: &std::net::TcpListener) {
    use std::os::windows::io::AsRawSocket;
    extern "system" {
        fn SetHandleInformation(objet: isize, masque: u32, drapeaux: u32) -> i32;
    }
    const HANDLE_FLAG_INHERIT: u32 = 1;
    // SAFETY : la prise est vivante (empruntee) ; on ne change que son drapeau d'heritage.
    unsafe {
        SetHandleInformation(l.as_raw_socket() as isize, HANDLE_FLAG_INHERIT, 0);
    }
}

/// Attend la fin du processus `pid`, `delai` au plus. Vrai s'il est parti, ou si le noyau ne le connait pas (deja parti,
/// ou jamais vu : rien a attendre).
#[cfg(windows)]
pub fn attendre_la_fin(pid: u32, delai: Duration) -> bool {
    extern "system" {
        fn OpenProcess(acces: u32, heriter: i32, pid: u32) -> isize;
        fn WaitForSingleObject(objet: isize, millisecondes: u32) -> u32;
        fn CloseHandle(objet: isize) -> i32;
    }
    const SYNCHRONIZE: u32 = 0x0010_0000;
    // Au plus 49 jours : `u32::MAX` millisecondes serait l'attente sans fin de l'API (INFINITE).
    let millisecondes = delai.as_millis().min(u128::from(u32::MAX - 1)) as u32;
    // SAFETY : appels du noyau sur un numero de processus ; la poignee ouverte est refermee.
    unsafe {
        let h = OpenProcess(SYNCHRONIZE, 0, pid);
        if h == 0 {
            return true;
        }
        let r = WaitForSingleObject(h, millisecondes);
        CloseHandle(h);
        r == 0
    }
}

/// Le bout ecrit du tuyau que le gestionnaire de SIGTERM reveille (`a_la_fin_demandee`) ; -1 tant qu'il n'est pas pose.
#[cfg(unix)]
static FIN_DEMANDEE: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(-1);

/// LA FIN DEMANDEE PAR LE SYSTEME (SIGTERM, sous Linux et macOS : l'arret du poste, la fin de la session, un `kill`) :
/// `f` se joue sur un fil a part, une fois, a la place de l'arret brutal du processus. Le gestionnaire du signal ne
/// fait qu'ecrire un octet dans un tuyau (`write` est de celles qu'un gestionnaire peut appeler) ; le fil qui l'attend
/// joue `f`. Une seule fois par processus ; une seconde se refuse.
#[cfg(unix)]
pub fn a_la_fin_demandee(f: impl FnOnce() + Send + 'static) -> std::io::Result<()> {
    use std::io::Read;
    use std::os::fd::IntoRawFd;
    use std::sync::atomic::Ordering;
    extern "C" {
        fn signal(numero: i32, gestionnaire: extern "C" fn(i32)) -> usize;
        fn write(fd: i32, octets: *const std::ffi::c_void, n: usize) -> isize;
    }
    extern "C" fn reveiller(_: i32) {
        // SAFETY : un octet ecrit sur le bout du tuyau pose avant le gestionnaire, et jamais referme.
        unsafe { write(FIN_DEMANDEE.load(Ordering::SeqCst), [1u8].as_ptr().cast(), 1) };
    }
    const SIGTERM: i32 = 15;
    let (mut lu, ecrit) = std::os::unix::net::UnixStream::pair()?;
    let ecrit = ecrit.into_raw_fd();
    if FIN_DEMANDEE.compare_exchange(-1, ecrit, Ordering::SeqCst, Ordering::SeqCst).is_err() {
        return Err(std::io::Error::other("la fin demandee par le systeme est deja attendue dans ce processus"));
    }
    std::thread::Builder::new().spawn(move || {
        let mut octet = [0u8];
        if lu.read_exact(&mut octet).is_ok() {
            f();
        }
    })?;
    // SAFETY : le gestionnaire est une fonction `extern "C"` qui ne fait qu'ecrire un octet ; SIG_ERR vaut -1.
    match unsafe { signal(SIGTERM, reveiller) } {
        usize::MAX => Err(std::io::Error::last_os_error()),
        _ => Ok(()),
    }
}

/// LE POST AU FILET PAR L'HOTE DU NAVIGATEUR : `demande` (la `DemandeALHote` de `garde_reseau`, en JSON) part par la
/// fonction que l'hote JavaScript fournit au module (l'import `puppetpaie.poster`), qui la sert et garde sa reponse ;
/// le module la copie ensuite (`puppetpaie.reponse`). Rend la reponse de l'hote, en octets (`ReponseDeLHote`).
#[cfg(target_os = "wasi")]
pub(crate) fn poster_par_l_hote(demande: &[u8]) -> Vec<u8> {
    #[link(wasm_import_module = "puppetpaie")]
    extern "C" {
        /// L'hote lit `longueur` octets a `demande`, fait le POST, garde sa reponse ; rend sa longueur.
        fn poster(demande: *const u8, longueur: usize) -> usize;
        /// L'hote ecrit la reponse qu'il garde a `ou` (la longueur que `poster` a rendue).
        fn reponse(ou: *mut u8);
    }
    // SAFETY : la demande est vivante le temps de l'appel ; l'hote n'y fait que lire.
    let n = unsafe { poster(demande.as_ptr(), demande.len()) };
    let mut r = vec![0u8; n];
    // SAFETY : `r` a la longueur que l'hote a rendue ; il y ecrit sa reponse, rien au-dela.
    unsafe { reponse(r.as_mut_ptr()) };
    r
}

/// TELECHARGER PAR L'HOTE DU NAVIGATEUR : le module ne joint rien d'autre que le filet ; l'archive d'une compagnie
/// fictive (`demande`, en JSON, `compagnie::maj` : l'archive a cote du module et le dossier du disque ou la deballer) part
/// a la fonction que l'hote JavaScript fournit (l'import `puppetpaie.telecharger`). L'hote la telecharge en fond et rend,
/// a chaque appel, ou il en est (`puppetpaie.reponse` la copie) : recu, attendu, fini (une fois, l'archive deballee), ou
/// la panne.
#[cfg(target_os = "wasi")]
pub fn telecharger_par_l_hote(demande: &[u8]) -> Vec<u8> {
    #[link(wasm_import_module = "puppetpaie")]
    extern "C" {
        /// L'hote lit `longueur` octets a `demande`, lance ou suit le telechargement, garde ou il en est ; rend sa longueur.
        fn telecharger(demande: *const u8, longueur: usize) -> usize;
        /// L'hote ecrit ce qu'il garde a `ou` (la longueur que `telecharger` a rendue).
        fn reponse(ou: *mut u8);
    }
    // SAFETY : la demande est vivante le temps de l'appel ; l'hote n'y fait que lire.
    let n = unsafe { telecharger(demande.as_ptr(), demande.len()) };
    let mut r = vec![0u8; n];
    // SAFETY : `r` a la longueur que l'hote a rendue ; il y ecrit ce qu'il garde, rien au-dela.
    unsafe { reponse(r.as_mut_ptr()) };
    r
}

/// MONTRER PAR L'HOTE DU NAVIGATEUR : le module n'a aucun programme a lancer ; ce qu'il veut montrer (un fichier ou un
/// dossier de son disque : `demande`, en JSON, `compagnie::poste::AMontrer`) part a la fonction que l'hote
/// JavaScript fournit (l'import `puppetpaie.montrer`), qui l'affiche dans l'onglet. Vrai si l'hote l'a pris.
#[cfg(target_os = "wasi")]
pub fn montrer_par_l_hote(demande: &[u8]) -> bool {
    #[link(wasm_import_module = "puppetpaie")]
    extern "C" {
        /// L'hote lit `longueur` octets a `demande` ; rend 1 s'il le montre, 0 s'il ne le trouve pas.
        fn montrer(demande: *const u8, longueur: usize) -> u32;
    }
    // SAFETY : la demande est vivante le temps de l'appel ; l'hote n'y fait que lire.
    unsafe { montrer(demande.as_ptr(), demande.len()) == 1 }
}
