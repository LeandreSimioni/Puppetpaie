//! LA LECTURE D'UN DOSSIER DE PIECES, LA MEME POUR LA PAGE DES DROITS ET POUR L'IMPORT (Léandre, 12/12/2026 : « je veux
//! que ça soit la même lecture »). Le dossier se trie (`import::tri`), puis chaque fichier se lit par les lecteurs de
//! l'import : un PDF a texte page par page (ses certificats Congés Spectacles, ses AEM ou l'AER qu'il est, ses autres
//! pages comme des bulletins) ; une piece qui se lit sur son image (un PDF scanne, une photo, un PDF dont le texte ne
//! fait reconnaitre aucune piece) page par page, sur les mots qu'on y a reconnus hors du moteur ; un contrat par son
//! texte. CE QUI SE LIT SE GARDE ENTIER, tel que chaque lecteur le rend : la page des droits n'en prend que ce qu'elle
//! compte (`accueil::droits_des_pieces`), l'import en ecrit l'historique de la compagnie, et seulement ce qui est sur
//! (`importation::bulletins`). Une DSN et une AEM deposees en fichier se lisent par leur lecteur (`import::dsn_aem`), que
//! chaque route appelle.

use std::path::Path;

use droit::catalogue::Catalogues;
use droit::fiche::Nir;
use import::bulletin_lu::{BulletinLu, Refus, Table, ValeursDUneImage};
use import::lu_sur_image::{MotLuSurImage, PageLueSurImage};
use import::tri::{Fichier, Sorte, Tri};
use socle::echec::{Classe, Echec, R};

/// LE DOSSIER LU : son tri, et ce que chacun de ses fichiers donne, au meme rang (`fichiers[i]` lit `tri.fichiers[i]`).
pub(crate) struct LectureDuDossier {
    pub(crate) tri: Tri,
    pub(crate) fichiers: Vec<LectureDUnFichier>,
}

/// CE QU'UN FICHIER DU DOSSIER DONNE.
pub(crate) enum LectureDUnFichier {
    /// Un PDF a texte (`PdfLu`).
    Texte(PdfLu),
    /// Une piece qui se lit sur son image d'emblee : un PDF scanne, une photo (`ImageLue`).
    Image(ImageLue),
    /// Un contrat de PuppetPaie, lu par son texte ; aucun : il ne se lit pas en entier.
    Contrat(Option<import::contrat_lu::ContratImprime>),
    /// Un contrat de PuppetPaie dont le releve ne se fait pas : ce qui l'empeche.
    Illisible(Echec),
    /// Un fichier que la lecture ne lit pas : une DSN, une AEM deposee en fichier, une archive, une copie, un PDF sans
    /// page, un fichier d'une autre sorte. Sa sorte (`tri`) dit ce qu'il est.
    Autre,
}

/// UN PDF A TEXTE LU : ce qu'en lisent les lecteurs du certificat, de l'AEM et de l'AER (`PdfOuvert`), ou celui d'entre
/// eux qui ne l'ouvre pas ; ses autres pages lues comme des bulletins (`bulletin_lu`), ou ce qui empeche de les lire ; et
/// ce qu'il est quand son texte ne fait reconnaitre aucune piece (`SansSonTexte`).
pub(crate) struct PdfLu {
    pub(crate) lu: Result<PdfOuvert, Echec>,
    pub(crate) bulletins: Result<Vec<import::bulletin_lu::Lecture>, Echec>,
    pub(crate) sans_son_texte: Option<SansSonTexte>,
}

/// CE QUE LES LECTEURS DU CERTIFICAT, DE L'AEM ET DES FORMULAIRES A CASES LISENT D'UN PDF A TEXTE : ses pages de
/// certificat Congés Spectacles (`certificat_lu`) ; ses pages d'AEM et la notice du formulaire (`aem_lu`), ou les periodes
/// du formulaire qu'il est (`formulaire` : l'AER, le feuillet du GUSO, `aem_lu::lire_un_formulaire`, et le fichier n'est
/// rien d'autre).
pub(crate) struct PdfOuvert {
    pub(crate) certificats: Vec<import::certificat_lu::PageCertificat>,
    pub(crate) aem: Vec<import::aem_lu::PageAem>,
    pub(crate) formulaire: Option<import::aem_lu::Formulaire>,
}

/// UN PDF A TEXTE DONT LE TEXTE NE FAIT RECONNAITRE AUCUNE PIECE (ni certificat, ni AEM, et chaque page sans le tableau
/// d'un bulletin, ou son annexe ; une au moins sans tableau) : un contrat, quand le lecteur des contrats en lit un
/// (`est_un_contrat`) ; sinon la piece se lit sur son image, comme un scan, avec les mots de son texte
/// (`avec_son_texte`) ; ou son releve ne se fait pas.
pub(crate) enum SansSonTexte {
    Contrat(import::contrat_lu::ContratImprime),
    Image(ImageLue),
    Illisible(Echec),
}

/// UNE PIECE QUI SE LIT SUR SON IMAGE, de `pages` page(s). `lues` : chaque page lue sur les mots qu'on y a reconnus, dans
/// l'ordre, ou pourquoi aucune (ses mots ne sont pas la, ou ne se relisent pas).
pub(crate) struct ImageLue {
    pub(crate) pages: usize,
    pub(crate) lues: import::lu_sur_image::MotsDeLaPiece<PageSurSonImage>,
}

/// UNE PAGE LUE SUR SON IMAGE : ses mots (pour un PDF a texte, ceux du texte places sur l'image et les mots reconnus
/// qu'ils ne recouvrent pas, `avec_son_texte`), et ce qu'elle dit.
pub(crate) struct PageSurSonImage {
    pub(crate) mots: PageLueSurImage,
    pub(crate) dit: CeQueDitLaPage,
}

/// CE QUE DIT UNE PAGE LUE SUR SON IMAGE : l'AEM, quand c'est son formulaire (`aem_lu::lire_sur_image`), chaque valeur
/// sure, a verifier ou absente ; sinon un bulletin (`bulletin_lu::lire_sur_image`), et ce qu'il apporte
/// (`bulletin_sur_image`) ; ou ce qui empeche de la lire comme un bulletin. La page d'un PDF a texte dont le texte ne se
/// place pas sur l'image (la page relevee n'a pas de taille) ne se lit pas (`SansPlace`).
pub(crate) enum CeQueDitLaPage {
    Aem(Box<import::aem_lu::Aem>, ValeursDUneImage),
    Bulletin(Box<BulletinLu>, Result<(Nir, ValeursDUneImage), String>),
    Refusee(Refus),
    SansPlace,
}

/// Les mots reconnus sur une piece qui se lit sur son image, par son fichier ; aucun : ils ne sont pas la.
pub(crate) type MotsReconnus<'a> = &'a dyn Fn(&Fichier) -> R<import::lu_sur_image::MotsDeLaPiece>;

/// QUI LIT LE DOSSIER : la page des droits prend tout ce que la lecture rend ; l'import ne reprend ni un contrat, ni ce
/// qu'un PDF a texte ou rien ne se reconnait dirait sur son image (`SansSonTexte`) : ils ne se lisent pas pour lui.
///
/// Lecture d'un dossier de pièces, la même pour `droits-des-pieces` et pour l'import : le tri, et ce que chaque fichier
/// donne, chaque lecteur rendant sa pièce entière (un PDF à texte : ce qu'en lisent les lecteurs du certificat, de
/// l'AEM et de l'AER, ses autres pages comme des bulletins, et ce qu'il est quand son texte ne fait reconnaître aucune
/// pièce : un contrat, une pièce en image, ou un relevé qui ne se fait pas ; une pièce en image : ses pages, chacune
/// ses mots et ce qu'elle dit, l'AEM, le bulletin et ce qu'il apporte, ou ce qui empêche de la lire ; un contrat de
/// PuppetPaie ; un fichier que la lecture ne lit pas) ; pour qui elle lit : l'import ne fait lire ni les contrats ni
/// l'image d'un PDF à texte où rien ne se reconnaît.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PourQui {
    LesDroits,
    LImport,
}

/// LIT LE DOSSIER `dossier` pour `pour` (`PourQui`) : le tri (ses archives ouvertes dans `travail`, que l'appelant efface), puis chaque fichier,
/// les pieces en image sur leurs mots reconnus (`mots`). `catalogues` : ceux de l'installation, pour ce qu'un bulletin lu
/// sur son image apporte. Une erreur du disque ou du logiciel remonte ; ce qu'un lecteur refuse d'un fichier reste a ce
/// fichier.
pub(crate) fn lire(pour: PourQui, dossier: &Path, travail: &Path, mots: MotsReconnus<'_>, catalogues: R<&Catalogues>) -> R<LectureDuDossier> {
    // Chaque PDF se releve une fois pour toute la lecture : le tri, ses lecteurs, et les mots du texte d'un PDF qui se lit
    // sur son image.
    let _releves = import::releve::Releves::ouvrir();
    let tri = import::tri::trier(dossier, travail)?;
    let table = Table::livree().map_err(|m| m.reformuler(|p| format!("La table de lecture des bulletins ne se lit pas : {}", p)).reclasser(Classe::Refuse))?;
    let lecteur = import::contrat_lu::LecteurDeContrats::livre()?;
    let mut fichiers = Vec::with_capacity(tri.fichiers.len());
    for f in &tri.fichiers {
        let lu = match f.sorte {
            Sorte::PdfTexte => LectureDUnFichier::Texte(pdf_a_texte(pour, f, &table, &lecteur, mots, catalogues.clone())?),
            Sorte::PdfSansTexte if !f.pages.is_empty() => LectureDUnFichier::Image(sur_son_image(f, f.pages.len(), None, mots, &table, catalogues.clone())?),
            Sorte::Autre if est_une_image(&f.disque)? => LectureDUnFichier::Image(sur_son_image(f, 1, None, mots, &table, catalogues.clone())?),
            Sorte::Contrat if pour == PourQui::LImport => LectureDUnFichier::Autre,
            Sorte::Contrat => match import::releve::du_pdf(&f.disque) {
                Ok(r) => LectureDUnFichier::Contrat(lecteur.lire_le_releve(&r)?),
                Err(r) => LectureDUnFichier::Illisible(r.en_echec()),
            },
            Sorte::PdfSansTexte | Sorte::Autre | Sorte::Dsn | Sorte::Aem | Sorte::Archive | Sorte::ArchiveTropProfonde | Sorte::Doublon | Sorte::Illisible => LectureDUnFichier::Autre,
        };
        fichiers.push(lu);
    }
    Ok(LectureDuDossier { tri, fichiers })
}

/// LE PDF A TEXTE `f`, PAGE PAR PAGE (`PdfLu`) : les pages de certificat, d'AEM ou de l'AER ne se lisent pas comme des
/// bulletins.
fn pdf_a_texte(pour: PourQui, f: &Fichier, table: &Table, lecteur: &import::contrat_lu::LecteurDeContrats, mots: MotsReconnus<'_>, catalogues: R<&Catalogues>) -> R<PdfLu> {
    let bulletins = import::bulletin_lu::lire_avec(&f.disque, table);
    let octets = disque::fichiers::octets(&f.disque).map_err(|e| socle::echec::du_disque(&f.disque, &e).reclasser(Classe::Disque))?;
    let lu = match (import::certificat_lu::lire(&f.disque), import::aem_lu::lire(&f.disque), import::aem_lu::lire_un_formulaire(&octets)) {
        (Ok(certificats), Ok(aem), Ok(formulaire)) => Ok(match formulaire {
            Some((quoi, periodes)) => PdfOuvert { certificats, aem: periodes, formulaire: Some(quoi) },
            None => PdfOuvert { certificats, aem, formulaire: None },
        }),
        (Err(e), _, _) | (_, Err(e), _) | (_, _, Err(e)) => Err(e),
    };
    let Ok(o) = &lu else { return Ok(PdfLu { lu, bulletins, sans_son_texte: None }) };
    let mut prises: std::collections::HashSet<usize> = o.certificats.iter().map(|c| c.page).collect();
    match o.formulaire {
        Some(_) => prises.extend(1..=f.pages.len()),
        None => prises.extend(o.aem.iter().map(|a| a.page)),
    }
    let bulletins = bulletins.map(|l| l.into_iter().filter(|l| !prises.contains(&l.page)).collect::<Vec<_>>());
    let rien = match &bulletins {
        Ok(pages) => {
            o.certificats.is_empty()
                && o.aem.is_empty()
                && pages.iter().any(|l| matches!(l.resultat, Err(Refus::SansEntetes(_))))
                && pages.iter().all(|l| matches!(l.resultat, Err(Refus::SansEntetes(_) | Refus::Annexe)))
        }
        Err(_) => false,
    };
    // L'import ne lit pas une piece a texte sur son image : il n'y cherche qu'un contrat, qu'il dit tel sans le lire.
    let sans_son_texte = match (rien, pour) {
        (false, _) => None,
        (true, _) => match import::releve::du_pdf(&f.disque) {
            Err(r) => Some(SansSonTexte::Illisible(r.en_echec())),
            Ok(r) => match (lecteur.lire_le_releve(&r)?.filter(est_un_contrat), pour) {
                (Some(c), _) => Some(SansSonTexte::Contrat(c)),
                (None, PourQui::LesDroits) => Some(SansSonTexte::Image(sur_son_image(f, f.pages.len(), Some(&r.releve.pages), mots, table, catalogues)?)),
                (None, PourQui::LImport) => None,
            },
        },
    };
    Ok(PdfLu { lu, bulletins, sans_son_texte })
}

/// CE QUE LE LECTEUR DES CONTRATS A LU EST-IL UN CONTRAT ? Il en porte la marque (un titre de contrat en tete d'une
/// ligne, et aucune mention que seul un bulletin imprime, `ContratImprime::marque`), et il y lit ce qui annonce
/// l'employeur ou l'emploi (L1242-12, 4°) et une de ses dates (2°) : une piece que ni le lecteur des bulletins, ni ceux
/// de l'AEM et du certificat ne reconnaissent, et ou rien de cela ne se lit, n'en est pas un.
fn est_un_contrat(c: &import::contrat_lu::ContratImprime) -> bool {
    c.marque && (c.emploi.is_some() || c.employeur.is_some()) && (c.debut.is_some() || c.fin.is_some())
}

/// UNE IMAGE D'UNE PAGE, telle qu'un appareil ou un scanner l'ecrit : un JPEG (ses trois premiers octets `FF D8 FF`) ou un
/// PNG (sa signature, ISO/CEI 15948, 5.2).
///
/// Sorte d'image qu'est un fichier posé hors d'un PDF : JPEG ou PNG, reconnue à ses premiers octets) : son extension et
/// son type quand la fenêtre la sert au lecteur.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ImageDUnePage {
    Jpeg,
    Png,
}

impl ImageDUnePage {
    /// L'extension de sa copie dans l'historique de l'import (`importation::bulletins::nom_copie`).
    pub(crate) fn extension(self) -> &'static str {
        match self {
            ImageDUnePage::Jpeg => "jpg",
            ImageDUnePage::Png => "png",
        }
    }

    /// Ce qu'elle est pour le navigateur.
    pub(crate) fn mime(self) -> &'static str {
        match self {
            ImageDUnePage::Jpeg => "image/jpeg",
            ImageDUnePage::Png => "image/png",
        }
    }
}

/// L'IMAGE D'UNE PAGE QU'EST LE FICHIER `chemin` (`ImageDUnePage`), par ses premiers octets ; aucune : ce n'en est pas
/// une. Une erreur du disque remonte.
pub(crate) fn image_d_une_page(chemin: &Path) -> R<Option<ImageDUnePage>> {
    use std::io::Read;
    let mut tete = [0u8; 8];
    let lus = disque::fichiers::ouvrir(chemin)
        .and_then(|mut f| f.read(&mut tete))
        .map_err(|e| socle::echec::du_disque(chemin, &e).reclasser(Classe::Disque))?;
    let tete = &tete[..lus];
    if tete.starts_with(&[0xFF, 0xD8, 0xFF]) {
        return Ok(Some(ImageDUnePage::Jpeg));
    }
    if tete.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        return Ok(Some(ImageDUnePage::Png));
    }
    Ok(None)
}

/// UNE IMAGE D'UNE PAGE (`image_d_une_page`) ; une erreur du disque remonte.
pub(crate) fn est_une_image(chemin: &Path) -> R<bool> {
    Ok(image_d_une_page(chemin)?.is_some())
}

/// LA PIECE `f` SUR SON IMAGE, de `pages` page(s) : chaque page sur les mots reconnus que `mots` donne, et pour un PDF a
/// texte (`texte`, le releve de ses pages) sur les mots de son texte places sur l'image (`avec_son_texte`).
fn sur_son_image(f: &Fichier, pages: usize, texte: Option<&[import::releve::PageRelevee]>, mots: MotsReconnus<'_>, table: &Table, catalogues: R<&Catalogues>) -> R<ImageLue> {
    let reconnues = match mots(f)? {
        import::lu_sur_image::MotsDeLaPiece::Lus(r) => r,
        import::lu_sur_image::MotsDeLaPiece::PasLue => return Ok(ImageLue { pages, lues: import::lu_sur_image::MotsDeLaPiece::PasLue }),
        import::lu_sur_image::MotsDeLaPiece::Illisibles => return Ok(ImageLue { pages, lues: import::lu_sur_image::MotsDeLaPiece::Illisibles }),
    };
    let mut lues = Vec::with_capacity(reconnues.len());
    for (i, p) in reconnues.into_iter().enumerate() {
        let page = i + 1;
        let p = match texte.and_then(|t| t.get(i)) {
            Some(t) => match avec_son_texte(&p, t) {
                Some(x) => x,
                None => {
                    lues.push(PageSurSonImage { mots: p, dit: CeQueDitLaPage::SansPlace });
                    continue;
                }
            },
            None => p,
        };
        let dit = ce_que_dit_la_page(&p, page, table, catalogues.clone())?;
        lues.push(PageSurSonImage { mots: p, dit });
    }
    Ok(ImageLue { pages, lues: import::lu_sur_image::MotsDeLaPiece::Lus(lues) })
}

/// LA PAGE `page`, SUR SES MOTS `p` : l'AEM, quand c'est son formulaire, sinon un bulletin (`CeQueDitLaPage`).
fn ce_que_dit_la_page(p: &PageLueSurImage, page: usize, table: &Table, catalogues: R<&Catalogues>) -> R<CeQueDitLaPage> {
    let mots = p.mots();
    if let Some((a, v)) = import::aem_lu::lire_sur_image(p.largeur, &mots, page) {
        return Ok(CeQueDitLaPage::Aem(Box::new(a), v));
    }
    Ok(match import::bulletin_lu::lire_sur_image(p.largeur, p.hauteur, &mots, page, table) {
        Err(r) => CeQueDitLaPage::Refusee(r),
        Ok(b) => {
            let pris = bulletin_sur_image(&b, catalogues)?;
            CeQueDitLaPage::Bulletin(Box::new(b), pris)
        }
    })
}

/// CE QU'UNE PAGE DE BULLETIN LUE SUR SON IMAGE APPORTE (une lettre mal reconnue ne fait jamais une valeur sure) : la
/// personne, par son NIR lu avec sa cle (verifiee a la lecture), et l'employeur, par son Siret que sa cle verifie (une
/// raison sociale mal reconnue ferait un autre employeur, et le meme contrat compterait deux fois) ; alors ses valeurs,
/// chacune sure, a verifier ou absente (`bulletin_lu::ce_qu_une_image_dit`). `Err` : ce qui ne se lit pas, en mots ; une
/// erreur du disque ou du logiciel remonte.
fn bulletin_sur_image(b: &BulletinLu, catalogues: R<&Catalogues>) -> R<Result<(Nir, ValeursDUneImage), String>> {
    let nir = match crate::importation::bulletins::nir_lu(b) {
        Ok(Some((nir, Some(_)))) => nir,
        Ok(Some((_, None))) | Ok(None) => return Ok(Err("le numéro de sécurité sociale ne se lit pas".into())),
        Err(e) if matches!(e.classe, Some(Classe::Disque | Classe::DefautDuLogiciel)) => return Err(e),
        Err(_) => return Ok(Err("le numéro de sécurité sociale ne se lit pas".into())),
    };
    if !b.entreprise.employeur.siret.as_ref().is_some_and(droit::fiche::Siret::cle_juste) || b.entreprise.faute_siret.is_some() {
        return Ok(Err("le Siret de l'employeur ne se lit pas".into()));
    }
    Ok(Ok((nir, import::bulletin_lu::ce_qu_une_image_dit(b, catalogues)?)))
}

/// LES MOTS D'UNE PAGE D'UN PDF A TEXTE LUE SUR SON IMAGE (une AEM imprimee : le formulaire vierge en image, les valeurs
/// en texte) : les mots du texte de la page (`texte`, son releve), places sur l'image que la page a reconnue (`p`), et les
/// mots reconnus sur l'image que le texte ne recouvre pas (les intitules du formulaire). Le texte dit ses valeurs
/// exactement, la reconnaissance non (un 3 lu 5, un nombre isole manque) : la ou les deux disent un mot, c'est le texte.
///
/// Un mot du texte se place a l'echelle de l'image : son abscisse fois la largeur de l'image en pixels sur celle de la
/// page en points, son ordonnee de meme par les hauteurs ; sa boite, relevee dans la page non tournee, tourne d'abord
/// avec la page (`/Rotate`, ISO 32000-1, table 30, dans le sens des aiguilles d'une montre), comme l'image est dessinee.
/// Un mot reconnu est recouvert quand un mot du texte couvre plus de la moitie de la largeur du plus etroit des deux, et
/// au moins la moitie de la hauteur du plus bas. `None` : la page relevee n'a pas de taille, son texte ne se place pas.
fn avec_son_texte(p: &PageLueSurImage, texte: &import::releve::PageRelevee) -> Option<PageLueSurImage> {
    use fabrique_pdf::inspection::Rotation;
    use import::releve::Mesure;
    let (l, h) = (texte.largeur, texte.hauteur);
    // Les dimensions de la page non tournee : celles de la page tournee d'un quart de tour sont echangees.
    let (lu, hu) = match texte.rotation {
        Rotation::Aucune | Rotation::DemiTour => (l, h),
        Rotation::QuartDeTour | Rotation::TroisQuartsDeTour => (h, l),
    };
    if l.est_nulle() || h.est_nulle() {
        return None;
    }
    let (lx, hy) = (Mesure::par_son_texte(p.largeur)?, Mesure::par_son_texte(p.hauteur)?);
    let en_pixels = |v: Mesure, image: Mesure, page: Mesure| -> Option<u32> { v.fois_rapport(image, page)?.en_pixels() };
    let mut places: Vec<MotLuSurImage> = Vec::new();
    for m in texte.mots.iter().filter(|m| !m.texte.trim().is_empty()) {
        let [x0, y0, x1, y1] = m.rect.connue();
        let [a, b, c, d] = match texte.rotation {
            Rotation::Aucune => [x0, y0, x1, y1],
            Rotation::QuartDeTour => [hu - y1, x0, hu - y0, x1],
            Rotation::DemiTour => [lu - x1, hu - y1, lu - x0, hu - y0],
            Rotation::TroisQuartsDeTour => [y0, lu - x1, y1, lu - x0],
        };
        // Un mot du texte hors de l'image (sous zero, au-dela d'un u32) ne s'y place pas : il ne se lit pas sur elle.
        let (Some(x0), Some(y0), Some(x1), Some(y1)) = (en_pixels(a, lx, l), en_pixels(b, hy, h), en_pixels(c, lx, l), en_pixels(d, hy, h)) else { continue };
        places.push(MotLuSurImage { texte: m.texte.clone(), boite: [x0, y0, x1, y1] });
    }
    let recouvre = |a: &[u32; 4], b: &[u32; 4]| {
        let large = a[2].min(b[2]).saturating_sub(a[0].max(b[0]));
        let haut = a[3].min(b[3]).checked_sub(a[1].max(b[1]));
        let etroite = a[2].saturating_sub(a[0]).min(b[2].saturating_sub(b[0]));
        let basse = a[3].saturating_sub(a[1]).min(b[3].saturating_sub(b[1]));
        2 * large > etroite && haut.is_some_and(|haut| 2 * haut >= basse)
    };
    let reconnus = p.mots.iter().filter(|m| !places.iter().any(|t| recouvre(&t.boite, &m.boite))).cloned().collect::<Vec<_>>();
    places.extend(reconnus);
    Some(PageLueSurImage { largeur: p.largeur, hauteur: p.hauteur, mots: places })
}
