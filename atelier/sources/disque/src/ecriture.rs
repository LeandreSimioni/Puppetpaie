//! ECRIRE UN FICHIER : le texte vient du bord (`socle::ecriture`), la place qu'il prend sur le disque est d'ici.

use serde::Serialize;
use socle::ecriture::json_direct;
use socle::echec::R;
use std::path::Path;

/// Ecrit `donnees` dans `chemin` : cree le dossier, ecrit en
/// LF, le JSON suivi d'un saut de ligne.
pub fn ecrire_json<T: Serialize + ?Sized>(chemin: &Path, donnees: &T, indent: usize) -> R<()> {
    ecrire_json_ainsi(chemin, donnees, indent, false)
}

/// Comme `ecrire_json`, pour une forme que `forme::partagee` lit : la forme ecrite est celle que sa prochaine lecture
/// rend, sans relire le fichier, tant que ses octets sont ceux qu'on vient d'ecrire (`forme::ecrite`).
pub fn ecrire_forme<T: Serialize + Send + Sync + 'static>(chemin: &Path, forme: std::sync::Arc<T>, indent: usize) -> R<()> {
    if let Some(dossier) = chemin.parent() {
        std::fs::create_dir_all(dossier).map_err(|e| socle::echec::du_disque(&dossier, &e))?;
    }
    let mut texte = json_direct(&*forme, indent);
    texte.push(b'\n');
    poser(chemin, &texte, false)?;
    crate::forme::ecrite(chemin, texte, forme);
    Ok(())
}

/// Comme `ecrire_json`, mais SUR LE DISQUE avant de rendre la main : le fichier provisoire est ecrit sur le disque
/// (`sync_all`) avant de prendre sa place ; sa place, il la prend sur le disque : sous Windows par un renommage ecrit au
/// travers (`systeme::renommer_sur_le_disque`), ailleurs en vidant aussi le dossier qui le porte, pour que son nouveau
/// nom tienne a une coupure de courant. Pour un journal qui doit etre sur le disque avant
/// une etape qui detruit (`compagnie::deplacement`).
pub fn ecrire_json_sur_le_disque<T: Serialize + ?Sized>(chemin: &Path, donnees: &T, indent: usize) -> R<()> {
    ecrire_json_ainsi(chemin, donnees, indent, true)
}

fn ecrire_json_ainsi<T: Serialize + ?Sized>(chemin: &Path, donnees: &T, indent: usize, sur_le_disque: bool) -> R<()> {
    if let Some(dossier) = chemin.parent() {
        std::fs::create_dir_all(dossier).map_err(|e| socle::echec::du_disque(&dossier, &e))?;
    }
    let mut texte = json_direct(donnees, indent);
    texte.push(b'\n');
    poser(chemin, &texte, sur_le_disque)
}

/// Comme `ecrire_json_sur_le_disque`, pour des octets tels quels : un fichier recu qui se garde octet pour octet (le
/// texte servi d'une convention, `routes::convention::tenir_a_jour`) ou fabrique d'un trait (`moteur-atelier
/// releve-conventions fichier`).
pub fn ecrire_octets_sur_le_disque(chemin: &Path, octets: &[u8]) -> R<()> {
    if let Some(dossier) = chemin.parent() {
        std::fs::create_dir_all(dossier).map_err(|e| socle::echec::du_disque(&dossier, &e))?;
    }
    poser(chemin, octets, true)
}

/// Pose `octets` a la place de `chemin`, d'un coup (le fichier provisoire d'a cote prend sa place), et, `sur_le_disque`,
/// sur le disque avant de rendre la main (`ecrire_json_sur_le_disque`).
fn poser(chemin: &Path, octets: &[u8], sur_le_disque: bool) -> R<()> {
    socle::compteurs::compter(socle::compteurs::Compteur::FichiersEcrits);
    if sur_le_disque {
        let provisoire = provisoire(chemin);
        let ecrit = std::fs::File::create(&provisoire).and_then(|mut f| {
            std::io::Write::write_all(&mut f, octets)?;
            f.sync_all()
        });
        ecrit.map_err(|e| socle::echec::du_disque(&provisoire, &e))?;
        #[cfg(windows)]
        crate::systeme::renommer_sur_le_disque(&provisoire, chemin).map_err(|e| socle::echec::du_disque(&chemin, &e))?;
        #[cfg(not(windows))]
        std::fs::rename(&provisoire, chemin).map_err(|e| socle::echec::du_disque(&chemin, &e))?;
        #[cfg(unix)]
        {
            if let Some(dossier) = chemin.parent() {
                std::fs::File::open(dossier).and_then(|d| d.sync_all()).map_err(|e| socle::echec::du_disque(&dossier, &e))?;
            }
        }
        crate::forme::change_pendant_le_geste(chemin);
        return Ok(());
    }
    // ATOMIQUE : le fichier s'ecrit a cote puis prend sa place d'un coup. `std::fs::write` tronque d'abord,
    // puis ecrit : une coupure entre les deux, ou un autre processus qui lit (la ligne de commande sur la compagnie que la
    // fenetre tient), laisserait un fichier vide, « EOF while parsing a value ». Un journal JSON ne se voit jamais a
    // moitie ecrit. Le fichier d'a cote est a cette ecriture seule (le processus, un numero). En `.tmp` :
    // ni l'empreinte de l'etat d'un mois ni la sauvegarde ne le voient le temps qu'il existe.
    let provisoire = provisoire(chemin);
    std::fs::write(&provisoire, octets).map_err(|e| socle::echec::du_disque(&provisoire, &e))?;
    std::fs::rename(&provisoire, chemin).map_err(|e| socle::echec::du_disque(&chemin, &e))?;
    crate::forme::change_pendant_le_geste(chemin);
    Ok(())
}

/// Le fichier provisoire d'une ecriture de `chemin` : a cote, `<nom>.<processus>-<numero>.tmp`, que nulle autre ecriture
/// ne prend (ni un autre fil, ni un autre processus).
pub fn provisoire(chemin: &Path) -> std::path::PathBuf {
    static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let nom: String = chemin.file_name().iter().map(|n| n.to_string_lossy()).collect();
    chemin.with_file_name(format!("{}.{}-{}.tmp", nom, socle::processus::numero(), n))
}


/// Efface `chemin` s'il existe : le geste qui l'avait lu le relit (`forme::change_pendant_le_geste`).
pub fn effacer(chemin: &Path) -> R<()> {
    match std::fs::remove_file(chemin) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(socle::echec::du_disque(&chemin, &e)),
        _ => {}
    }
    crate::forme::change_pendant_le_geste(chemin);
    Ok(())
}
