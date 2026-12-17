//! LES APPELS AU NOYAU DE WINDOWS : la memoire du poste, le disque libre, l'heritage d'une prise d'ecoute, l'attente de
//! la fin d'un processus, la boite qui dit pourquoi le programme ne s'ouvre pas, le renommage ecrit sur le disque. C'est le seul endroit ou un entier signe est impose par l'exterieur (le `BOOL` de l'API, un
//! `i32`) et le seul bloc `unsafe` du logiciel : chaque appel rend une valeur typee (des octets, un booleen), et le reste
//! du logiciel ne voit ni l'API ni ses entiers. Le meme vaut, hors Windows, du signal nul qui dit si un processus est
//! parti (`processus_parti`, `kill` et son `pid_t`), et du nom du poste (`nom_du_poste`, `gethostname`). L'espace interdit `unsafe_code` (`deny`) : ce module le leve (et la
//! racine de la crate `onglet`, pour le seul attribut de ses exports).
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

/// LE PROCESSUS `pid` EST-IL PARTI ? Vrai seulement si le noyau le dit : aucun processus ne porte ce numero
/// (`ERROR_INVALID_PARAMETER` a l'ouverture), ou celui qui le porte est fini. Un processus qu'on n'a pas le droit
/// d'ouvrir vit.
#[cfg(windows)]
pub fn processus_parti(pid: u32) -> bool {
    extern "system" {
        fn OpenProcess(acces: u32, heriter: i32, pid: u32) -> isize;
        fn WaitForSingleObject(objet: isize, millisecondes: u32) -> u32;
        fn CloseHandle(objet: isize) -> i32;
        fn GetLastError() -> u32;
    }
    const SYNCHRONIZE: u32 = 0x0010_0000;
    const ERROR_INVALID_PARAMETER: u32 = 87;
    // SAFETY : appels du noyau sur un numero de processus ; la poignee ouverte est refermee.
    unsafe {
        let h = OpenProcess(SYNCHRONIZE, 0, pid);
        if h == 0 {
            return GetLastError() == ERROR_INVALID_PARAMETER;
        }
        let r = WaitForSingleObject(h, 0);
        CloseHandle(h);
        r == 0
    }
}

/// LE PROCESSUS `pid` EST-IL PARTI ? Vrai seulement si le noyau le dit : le signal nul (`kill(pid, 0)`, qui ne
/// signale rien) n'y trouve aucun processus (`ESRCH`). Un processus qu'on n'a pas le droit de signaler vit ; 0 et
/// les numeros au-dela d'un `pid_t` ne designent aucun processus seul, et ne se disent pas partis.
#[cfg(unix)]
pub fn processus_parti(pid: u32) -> bool {
    extern "C" {
        fn kill(pid: i32, signal: i32) -> i32;
    }
    const ESRCH: i32 = 3;
    let Ok(numero) = i32::try_from(pid) else { return false };
    if numero <= 0 {
        return false;
    }
    // SAFETY : le signal nul ne fait que demander au noyau si le processus existe.
    match unsafe { kill(numero, 0) } {
        0 => false,
        _ => std::io::Error::last_os_error().raw_os_error() == Some(ESRCH),
    }
}

/// Dans le navigateur (WASI), le logiciel est seul dans son onglet (`processus::numero`) : aucun autre processus ne se
/// dit parti.
#[cfg(target_os = "wasi")]
pub fn processus_parti(_pid: u32) -> bool {
    false
}

/// LE NOM DE CE POSTE, tel que le noyau le donne (`GetComputerNameW`) ; aucun s'il ne le donne pas.
#[cfg(windows)]
pub fn nom_du_poste() -> Option<String> {
    extern "system" {
        fn GetComputerNameW(nom: *mut u16, longueur: *mut u32) -> i32;
    }
    let mut nom = [0u16; 256];
    let mut longueur = nom.len() as u32;
    // SAFETY : un tampon vivant et sa longueur en caracteres ; l'appel y ecrit le nom et pose sa longueur, sans le zero.
    match unsafe { GetComputerNameW(nom.as_mut_ptr(), &mut longueur) } != 0 {
        true => Some(String::from_utf16_lossy(&nom[..(longueur as usize).min(nom.len())])),
        false => None,
    }
}

/// LE NOM DE CE POSTE, tel que le noyau le donne (`gethostname`) ; aucun s'il ne le donne pas.
#[cfg(unix)]
pub fn nom_du_poste() -> Option<String> {
    extern "C" {
        fn gethostname(nom: *mut u8, longueur: usize) -> i32;
    }
    let mut nom = [0u8; 256];
    // SAFETY : un tampon vivant et sa longueur ; l'appel y ecrit le nom, termine par zero s'il y tient.
    if unsafe { gethostname(nom.as_mut_ptr(), nom.len()) } != 0 {
        return None;
    }
    let fin = nom.iter().position(|&o| o == 0)?;
    Some(String::from_utf8_lossy(&nom[..fin]).into_owned())
}

/// Dans le navigateur (WASI), le logiciel est seul dans son onglet : aucun poste ne se nomme.
#[cfg(target_os = "wasi")]
pub fn nom_du_poste() -> Option<String> {
    None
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
