//! La mise en page d'un contrat CDDU : le modèle lu (`modele.rs`) devient des blocs.
//!
//! Chaque nombre ci-dessous est une mesure de la mise en page du contrat (le commentaire de
//! chaque constante dit laquelle).
//!
//! L'avenant et les deux papiers de fin de contrat (certificat de travail, reçu pour solde de
//! tout compte) ont le même papier, la même police et les mêmes titres : ce sont trois VARIANTES
//! de la même mise en page (`Variante`), qui ne diffèrent que par ce qui suit le préambule.

use crate::description::{Alignement, Bloc, BlocEtiquete, Logo, Morceau, Page, Police, Refus, Rvb, defaut, refus};
use crate::mesure;
use crate::mesure::Mesure;
use crate::modele::{self, Modele, Valeurs};

const Z: Mesure = Mesure::ZERO;

pub const COULEUR_TEXTE: Rvb = (0x2C, 0x3E, 0x50); // body
const ROUGE: Rvb = (0xB2, 0x22, 0x22); // h1, h2, .label
const GRIS: Rvb = (0x55, 0x55, 0x55); // .sub
const GRIS_CLAIR: Rvb = (0x77, 0x77, 0x77); // .pt
const FILET: Rvb = (0xCC, 0xCC, 0xCC); // .sign td
/// `.cite { margin-left: 12pt }`
const RETRAIT_CITATION: Mesure = Mesure::entier(12);
/// La largeur du cadre de la signature de l'employeur dans un contrat (`documents::SorteDImage::largeur_imprimee`) ; sa
/// hauteur est celle de la mention de l'artiste (`MENTION_HAUTEUR`).
pub const SIGNATURE_LARGEUR: Mesure = Mesure::entier(92);
/// La case de la mention de signature de l'artiste, dont le contrat garde la place (`signatures`), posée sur le contrat parti (`marquage::contresigner`) :
/// 46 pt de haut, filet gris à 0,5 pt, texte de 6,6 pt à 1,35, en retrait de 4 pt et 3 pt, 3 pt sous la ligne
/// « signature » de la case de l'artiste.
pub(crate) const MENTION_HAUTEUR: Mesure = Mesure::entier(46);
pub(crate) const MENTION_TAILLE: Mesure = mesure!("6.6");
pub(crate) const MENTION_INTERLIGNE: Mesure = mesure!("1.35");
pub(crate) const MENTION_FILET: Rvb = (0xB3, 0xB3, 0xB3);
pub(crate) const MENTION_MARGE: (Mesure, Mesure) = (Mesure::entier(4), Mesure::entier(3));
pub(crate) const MENTION_ECART: Mesure = Mesure::entier(3);
pub(crate) const LIBELLE_CASE_ARTISTE: &str = "signature";
const TAILLE_SOUS_LIBELLE: Mesure = Mesure::entier(7);

/// La phrase d'un contrat qui annule et remplace, quand le modèle n'a pas de clé `ANNULE:`.
const ANNULE_DEFAUT: &str = "Le présent contrat annule et remplace le contrat n° {{remplace.numero}} du {{remplace.date}}, qui est réputé n'avoir jamais produit d'effet.";
/// La même, pour un avenant refait sous son numéro (un modèle spécial copié avant que l'avenant de base ait sa clé).
const ANNULE_DEFAUT_AVENANT: &str = "Le présent avenant annule et remplace l'avenant n° {{remplace.numero}} du {{remplace.date}}, qui est réputé n'avoir jamais produit d'effet.";

/// La marge du contrat : 15 mm, la même des quatre côtés, logo ou non.
pub const MARGE: Mesure = mesure!("42.5");
/// Le logo du contrat (`documents::contrat::enveloppe`) : dans un carré de 48 pt, proportions gardées, en tête du
/// document, en haut à droite, son bord droit sur celui du texte, à 10 mm du haut de la page, dans la marge du haut et
/// à côté du titre (`en_tete`).
pub const LOGO_LARGEUR: Mesure = Mesure::entier(48);
pub const LOGO_HAUT: Mesure = mesure!("28.35");
/// L'écart entre le logo et le texte, à sa gauche (le titre) comme dessous (ce qui suit le titre).
const LOGO_ECART: Mesure = Mesure::entier(8);

/// La page du contrat : A4 (595 x 842), ses marges (`MARGE`).
pub fn page() -> Page {
    Page { largeur: Mesure::entier(595), hauteur: Mesure::entier(842), haut: MARGE, droite: MARGE, bas: MARGE, gauche: MARGE }
}

pub fn police() -> Police {
    Police { taille: CORPS, interligne: mesure!("1.25"), couleur: COULEUR_TEXTE }
}

/// Le corps ordinaire du texte courant. Quand la compagnie choisit un nombre de pages, le contrat s'écrit au corps qui les
/// remplit (`Contrat::corps`), et tout ce fichier, titres et espaces, suit ce corps (`Contrat::a_l_echelle`).
pub const CORPS: Mesure = mesure!("7.5");
/// L'espace sous un paragraphe du texte.
const APRES_PARAGRAPHE: Mesure = mesure!("1.5");
/// L'espace au-dessus du titre d'un article.
const AVANT_ARTICLE: Mesure = mesure!("2.5");

/// Les trois mises en page (le `style` de la description : « contrat », « avenant »,
/// « attestation »).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Variante {
    /// Titre, préambule, articles numérotés, mention finale, cases de signature.
    Contrat,
    /// Le contrat, plus un article « Modification de l'article n » par article modifié, qui cite
    /// l'ancien texte puis le nouveau ; les articles du modèle suivent,
    /// numérotés à la suite.
    Avenant,
    /// Certificat de travail, reçu pour solde de tout compte : des intitulés sans numéro, une
    /// valeur multiligne vaut plusieurs paragraphes, et pas de cases de signature — le reçu se
    /// signe de la main du salarié, sous sa mention.
    Attestation,
}

/// Un article du contrat modifié par l'avenant : son numéro et son titre dans le contrat, et les
/// paragraphes cités, l'ancien texte puis le nouveau, dans le même ordre ; un alinéa qui n'était pas écrit, ou ne l'est
/// plus, n'a pas de texte à citer de ce côté-là.
pub struct Modification {
    /// Aucun pour une modification dite en clair (`phrase`).
    pub numero: Option<usize>,
    pub article: String,
    pub avant: Vec<String>,
    pub apres: Vec<String>,
    /// La modification dite en clair, sans article cité (un contrat signé hors du logiciel) : seul le paragraphe du
    /// bloc MODIFICATION: qui porte `{{modification.phrase}}` la dit, sous le titre du terme.
    pub phrase: Option<String>,
}

/// Ce que le moteur envoie d'un document, en plus du chemin du modèle.
pub struct Contrat<'a> {
    pub variante: Variante,
    pub valeurs: &'a Valeurs,
    /// (numero, date) du contrat, ou de l'avenant, que celui-ci annule et remplace.
    pub remplace: Option<(&'a str, &'a str)>,
    /// L'image de la signature de l'employeur ; sans elle la case reste vide.
    pub signature: Option<&'a std::path::Path>,
    /// Les articles modifiés (avenant seulement).
    pub modifications: &'a [Modification],
    /// L'image de la signature de l'employeur, posée en fin de document, à droite (attestation
    /// seulement : le certificat de travail s'établit signé ; le reçu, lui, se signe du salarié).
    pub signature_employeur: Option<&'a std::path::Path>,
    /// La page du document.
    pub page: &'a Page,
    /// Le logo, posé en tête du document (`en_tete`) ; sans lui, rien en haut à droite.
    pub logo: Option<&'a Logo>,
    /// Le corps du texte courant.
    pub corps: Mesure,
}

impl Contrat<'_> {
    /// Une mesure de ce fichier, dite pour le corps ordinaire (`CORPS`), au corps de ce document.
    fn a_l_echelle(&self, mesure: Mesure) -> Mesure {
        mesure.fois(self.corps.en_millioniemes(), CORPS_NON_NUL)
    }
}

const CORPS_NON_NUL: std::num::NonZeroI64 = match std::num::NonZeroI64::new(CORPS.en_millioniemes()) {
    Some(n) => n,
    None => panic!("le corps du contrat n'est pas nul"),
};

fn para(
    morceaux: Vec<(String, bool)>,
    taille: Mesure,
    couleur: Rvb,
    alignement: Alignement,
    avant: Mesure,
    apres: Mesure,
) -> Bloc {
    Bloc::Paragraphe {
        morceaux: morceaux.into_iter().map(|(texte, gras)| Morceau { texte, gras, italique: false, couleur }).collect(),
        taille,
        alignement,
        espace_avant: avant,
        espace_apres: apres,
        retrait: Z,
        avec_suite: false,
    }
}

/// L'intitulé d'un article, qui ne reste pas seul en bas de sa page.
fn intitule_d_article(c: &Contrat, morceaux: Vec<(String, bool)>) -> Bloc {
    garde_avec_la_suite(para(morceaux, c.a_l_echelle(mesure!("7.7")), ROUGE, Alignement::Gauche, c.a_l_echelle(AVANT_ARTICLE), c.a_l_echelle(Mesure::UN)))
}

fn garde_avec_la_suite(mut b: Bloc) -> Bloc {
    if let Bloc::Paragraphe { avec_suite, .. } = &mut b {
        *avec_suite = true;
    }
    b
}

/// Une citation : le paragraphe en italique, en retrait de 12 pt (`.cite` de l'avenant).
fn cite(c: &Contrat, morceaux: Vec<(String, bool)>) -> Bloc {
    let mut b = para(morceaux, c.corps, COULEUR_TEXTE, Alignement::Justifie, Z, c.a_l_echelle(APRES_PARAGRAPHE));
    if let Bloc::Paragraphe { morceaux, retrait, .. } = &mut b {
        for m in morceaux.iter_mut() {
            m.italique = true;
        }
        *retrait = c.a_l_echelle(RETRAIT_CITATION);
    }
    b
}

fn valeur<'a>(v: &'a Valeurs, cle: &str) -> Result<&'a str, Refus> {
    match v.get(cle) {
        Some(s) => Ok(s),
        None => refus(format!(
            "marqueur inconnu dans le modèle de contrat : {{{{{}}}}} (le bloc de signatures le demande)",
            cle
        )),
    }
}

/// Le bloc de signatures : deux colonnes à filet, celle de l'employeur avec sa signature sous sa fonction, celle de
/// l'artiste avec la place de sa mention (`marquage::contresigner`). Sans fichier de signature, la case de l'employeur
/// reste vide et le contrat se signe à la main.
fn signatures(c: &Contrat) -> Result<Bloc, Refus> {
    let v = c.valeurs;
    let case = |libelle: &str, nom: &str, sous: &str| -> Vec<Bloc> {
        vec![
            para(vec![(libelle.to_string(), true)], c.a_l_echelle(mesure!("6.6")), ROUGE, Alignement::Gauche, Z, Z),
            para(vec![(nom.to_string(), false)], c.corps, COULEUR_TEXTE, Alignement::Gauche, Z, Z),
            para(vec![(sous.to_string(), false)], c.a_l_echelle(TAILLE_SOUS_LIBELLE), GRIS_CLAIR, Alignement::Gauche, Z, Z),
        ]
    };
    let mut employeur = case(
        "L'employeur",
        valeur(v, "employeur.signataire")?,
        valeur(v, "employeur.signataire_fonction")?,
    );
    // La case du salarie dit qui il est au contrat (`salarie.case_signature`) : « L'artiste » d'un engagement, « Le
    // salarié » d'un contrat de permanent ; le moteur le dit.
    let mut artiste = case(valeur(v, "salarie.case_signature")?, valeur(v, "salarie.nom_complet")?, LIBELLE_CASE_ARTISTE);
    if let Some(chemin) = c.signature {
        employeur.push(Bloc::Espace(MENTION_ECART));
        employeur.push(Bloc::Image { chemin: chemin.into(), largeur: SIGNATURE_LARGEUR, hauteur: MENTION_HAUTEUR });
    }
    artiste.push(Bloc::Espace(MENTION_ECART + MENTION_HAUTEUR));
    let etiquetter = |blocs: Vec<Bloc>, col: usize| -> Vec<BlocEtiquete> {
        blocs
            .into_iter()
            .enumerate()
            .map(|(j, bloc)| BlocEtiquete {
                etiquette: format!("signatures, colonne {}, bloc {}", col, j + 1),
                bloc,
            })
            .collect()
    };
    Ok(Bloc::Colonnes {
        filet: Some((FILET, mesure!("0.5"))),
        espace_avant: c.a_l_echelle(Mesure::entier(4)),
        marge_interne_haut: c.a_l_echelle(Mesure::entier(5)),
        colonnes: vec![(mesure!("0.5"), etiquetter(employeur, 1)), (mesure!("0.5"), etiquetter(artiste, 2))],
    })
}

/// Le bloc de l'employeur en fin d'attestation : nom, fonction, puis l'image (qui occupe sa
/// hauteur), dans la moitié droite de la page. Il ne se coupe pas entre deux pages.
fn signature_employeur(v: &Valeurs, image: &std::path::Path) -> Result<Bloc, Refus> {
    let etiquetter = |blocs: Vec<Bloc>| -> Vec<BlocEtiquete> {
        blocs
            .into_iter()
            .enumerate()
            .map(|(j, bloc)| BlocEtiquete { etiquette: format!("signature de l'employeur, bloc {}", j + 1), bloc })
            .collect()
    };
    let droite = vec![
        para(vec![(valeur(v, "employeur.signataire")?.to_string(), false)], CORPS, COULEUR_TEXTE, Alignement::Gauche, Z, Z),
        para(
            vec![(valeur(v, "employeur.signataire_fonction")?.to_string(), false)],
            Mesure::entier(7),
            GRIS_CLAIR,
            Alignement::Gauche,
            Z,
            Z,
        ),
        Bloc::Espace(Mesure::entier(3)),
        Bloc::Image { chemin: image.into(), largeur: SIGNATURE_LARGEUR, hauteur: MENTION_HAUTEUR },
    ];
    Ok(Bloc::Colonnes {
        filet: None,
        espace_avant: Mesure::entier(10),
        marge_interne_haut: Z,
        colonnes: vec![(mesure!("0.6"), Vec::new()), (mesure!("0.4"), etiquetter(droite))],
    })
}

/// LA TETE DU DOCUMENT : son titre et son sous-titre (`tete`), et le logo en haut à droite, dans la marge du haut. Le
/// titre commence à la marge, logo ou non, dans la largeur que le logo lui laisse ; ce qui suit ne descend que si le
/// logo dépasse le titre et son sous-titre, jusqu'à `LOGO_ECART` sous lui.
fn en_tete(tete: Vec<Bloc>, c: &Contrat) -> Result<Vec<Bloc>, Refus> {
    let Some(logo) = c.logo else { return Ok(tete) };
    let largeur = c.page.largeur_utile();
    let Some(cote) = (logo.largeur + LOGO_ECART).sur(largeur) else {
        return defaut("la page du contrat n'a aucune largeur pour son texte");
    };
    let sous_le_logo = (logo.marge_haut + logo.hauteur + LOGO_ECART - c.page.haut).max(Z);
    let etiquetter = |blocs: Vec<Bloc>, col: usize| -> Vec<BlocEtiquete> {
        blocs.into_iter().enumerate().map(|(j, bloc)| BlocEtiquete { etiquette: format!("tête, colonne {}, bloc {}", col, j + 1), bloc }).collect()
    };
    Ok(vec![
        // Le premier bloc du document : il se pose sur sa première page, ses coordonnées sont celles de la page.
        Bloc::ImageFixe {
            chemin: logo.chemin.clone(),
            x: c.page.largeur - logo.marge_droite - logo.largeur,
            y: logo.marge_haut,
            largeur: logo.largeur,
            hauteur: logo.hauteur,
            centree: false,
        },
        Bloc::Colonnes {
            filet: None,
            espace_avant: Z,
            marge_interne_haut: Z,
            colonnes: vec![(Mesure::UN - cote, etiquetter(tete, 1)), (cote, etiquetter(vec![Bloc::Espace(sous_le_logo)], 2))],
        },
    ])
}

/// Les blocs d'un document, dans l'ordre du modèle : titre, sous-titre, phrase d'annulation
/// (contrat), préambule, [articles modifiés (avenant),] articles, mention finale, [cases de
/// signature (contrat, avenant)]. `ou` préfixe les étiquettes d'erreur de mise en page
/// (« document 2 »).
pub fn blocs(m: &Modele, c: &Contrat, ou: &str) -> Result<Vec<BlocEtiquete>, Refus> {
    use Alignement::{Gauche, Justifie};
    let v = c.valeurs;
    let e = |mesure: Mesure| c.a_l_echelle(mesure);
    let attestation = c.variante == Variante::Attestation;
    // Un paragraphe du modèle : un seul, ou un par ligne que la substitution a produite
    // (attestation : l'inventaire du reçu).
    let corps = |texte: &str, v: &Valeurs, avant: Mesure| -> Result<Vec<Bloc>, Refus> {
        if attestation {
            Ok(modele::lignes_substituees(texte, v)?
                .iter()
                .map(|l| para(modele::morceaux_substitues(l, false), c.corps, COULEUR_TEXTE, Justifie, e(avant), e(APRES_PARAGRAPHE)))
                .collect())
        } else {
            Ok(vec![para(modele::morceaux(texte, v, false)?, c.corps, COULEUR_TEXTE, Justifie, e(avant), e(APRES_PARAGRAPHE))])
        }
    };
    let mut tete = Vec::new();
    if let Some(titre) = &m.titre {
        tete.push(para(modele::morceaux(titre, v, true)?, e(Mesure::entier(11)), ROUGE, Gauche, Z, e(Mesure::UN)));
    }
    if let Some(soustitre) = m.soustitre.as_deref().filter(|s| !s.is_empty()) {
        tete.push(para(modele::morceaux(soustitre, v, false)?, e(mesure!("6.8")), GRIS, Justifie, Z, e(Mesure::entier(7))));
    }
    let mut blocs = en_tete(tete, c)?;
    if let Some((numero, date)) = c.remplace {
        let mut vr = v.clone();
        vr.insert("remplace.numero".to_string(), numero.to_string());
        vr.insert("remplace.date".to_string(), date.to_string());
        let defaut = [if c.variante == Variante::Avenant { ANNULE_DEFAUT_AVENANT } else { ANNULE_DEFAUT }.to_string()];
        let phrases: &[String] = if m.annule.is_empty() { &defaut } else { &m.annule };
        for b in phrases {
            blocs.push(para(modele::morceaux(b, &vr, true)?, c.corps, COULEUR_TEXTE, Justifie, Z, e(Mesure::entier(6))));
        }
    }
    for b in &m.preambule {
        blocs.extend(corps(b, v, Z)?);
    }
    // Les articles modifiés prennent les premiers numéros ; ceux du modèle les suivent.
    let mut n = 0;
    for modif in c.modifications {
        n += 1;
        let mut vm = v.clone();
        if let Some(numero) = modif.numero {
            vm.insert("modification.numero".to_string(), numero.to_string());
        }
        vm.insert("modification.article".to_string(), modif.article.clone());
        if let Some(phrase) = &modif.phrase {
            vm.insert("modification.phrase".to_string(), phrase.clone());
            let intitule = format!("Article {} \u{2014} {{{{modification.article}}}}", n);
            blocs.push(intitule_d_article(c, modele::morceaux(&intitule, &vm, true)?));
            for b in m.modification.iter().filter(|b| b.contains("modification.phrase")) {
                blocs.push(para(modele::morceaux(b, &vm, false)?, c.corps, COULEUR_TEXTE, Justifie, Z, e(APRES_PARAGRAPHE)));
            }
            continue;
        }
        let intitule = format!(
            "Article {} \u{2014} Modification de l'article {{{{modification.numero}}}} \u{ab} {{{{modification.article}}}} \u{bb}",
            n
        );
        blocs.push(intitule_d_article(c, modele::morceaux(&intitule, &vm, true)?));
        for b in m.modification.iter().filter(|b| !b.contains("modification.phrase")) {
            // Un paragraphe qui porte l'ancien ou le nouveau texte se répète pour chaque
            // paragraphe cité ; les autres se posent une fois.
            let textes = if b.contains("modification.avant") {
                Some(&modif.avant)
            } else if b.contains("modification.apres") {
                Some(&modif.apres)
            } else {
                None
            };
            match textes {
                Some(textes) => {
                    for t in textes {
                        let mut vt = vm.clone();
                        vt.insert("modification.avant".to_string(), t.clone());
                        vt.insert("modification.apres".to_string(), t.clone());
                        blocs.push(cite(c, modele::morceaux(b, &vt, false)?));
                    }
                }
                None => blocs.push(para(modele::morceaux(b, &vm, false)?, c.corps, COULEUR_TEXTE, Justifie, Z, e(APRES_PARAGRAPHE))),
            }
        }
    }
    for (titre, paragraphes) in m.articles.iter() {
        n += 1;
        let intitule = if attestation { titre.clone() } else { format!("Article {} \u{2014} {}", n, titre) };
        blocs.push(intitule_d_article(c, modele::morceaux(&intitule, v, true)?));
        for b in paragraphes {
            blocs.extend(corps(b, v, Z)?);
        }
    }
    // Les signatures ne sont jamais seules sur une page : le dernier alinéa et la mention finale les accompagnent.
    let mut fin: Vec<Bloc> = blocs.pop().into_iter().collect();
    for b in &m.signatures {
        fin.extend(corps(b, v, Mesure::entier(6))?);
    }
    let signature = match c.signature_employeur {
        _ if !attestation => Some(signatures(c)?),
        Some(image) => Some(signature_employeur(v, image)?),
        None => None,
    };
    match signature {
        Some(signature) => {
            blocs.extend(fin.into_iter().map(garde_avec_la_suite));
            blocs.push(signature);
        }
        None => blocs.extend(fin),
    }
    Ok(blocs
        .into_iter()
        .enumerate()
        .map(|(i, bloc)| BlocEtiquete { etiquette: format!("{}bloc {}", ou, i + 1), bloc })
        .collect())
}
