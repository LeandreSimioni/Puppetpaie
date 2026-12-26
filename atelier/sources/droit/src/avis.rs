//! UN AVIS DE LA PAIE : une phrase courte, et le texte qui la fonde, avec ses mots et son lien (Leandre, 26/12/2026 :
//! « Chaque explication, elle doit être basée sur un texte, avec les mots du texte et avec un lien », « Tout doit être
//! prouvé, vérifié, vérifiable. Et contestable aussi »).
//!
//! LE VERROU EST DANS LES TYPES. Un avis ne se fabrique que de deux pieces :
//! - sa phrase (`PhraseCourte`), que seule `dit!` ecrit : trop longue, ou qui nomme un texte au lieu de le lier, elle ne
//!   se compile pas ;
//! - ce qui la fonde (`Selon`), jamais vide : un fondement d'une donnee livree, dont l'essai des sources verifie que les
//!   mots sont dans le texte depose, et qui ne se lit pas sans la page ou il s'ouvre (`source::Source`).
//!
//! Le detail d'un calcul, et les mots du texte, vont dans le « i » (`Avis::detail`).

use crate::source::{Fondement, PassagesLus, Source, TexteALire};

/// Ce qu'une phrase ecrite dans le code compte au plus, ses valeurs non comprises.
const PHRASE_AU_PLUS: usize = 150;
/// Ce qu'elle compte au plus une fois ses valeurs mises : elle tient en deux lignes de la carte.
const DITE_AU_PLUS: usize = 260;

/// LE VERROU D'UNE PHRASE, joue par le compilateur (`dit!`) : courte, et sans le nom d'un texte (« L. 1234 », « art. »,
/// « BOSS », « § »...), qui se lie (`Selon`) au lieu de se nommer.
#[doc(hidden)]
pub const fn verifier(phrase: &str) {
    let b = phrase.as_bytes();
    let (mut i, mut lettres, mut valeur) = (0, 0, false);
    while i < b.len() {
        if b[i] == b'{' {
            valeur = true;
        }
        // Une lettre accentuee compte pour une : ses octets de suite ne se comptent pas.
        if !valeur && b[i] & 0xC0 != 0x80 {
            lettres += 1;
        }
        if b[i] == b'}' {
            valeur = false;
        }
        i += 1;
    }
    assert!(lettres <= PHRASE_AU_PLUS, "un avis est une phrase courte : le détail va dans le « i » (`Avis::detail`)");
    let nomme = porte(b, b"L. ") || porte(b, b"R. ") || porte(b, b"D. ") || porte(b, b"art. ") || porte(b, b"BOSS") || porte(b, b"CCH") || porte(b, "§".as_bytes()) || porte(b, b"ode du travail") || porte(b, b"CSS") || porte(b, b"CGI");
    assert!(!nomme, "un avis ne nomme pas un texte, il le lie : `Selon`");
}

/// `mot` est-il dans `phrase` ?
const fn porte(phrase: &[u8], mot: &[u8]) -> bool {
    let mut i = 0;
    while i + mot.len() <= phrase.len() {
        let mut j = 0;
        while j < mot.len() && phrase[i + j] == mot[j] {
            j += 1;
        }
        if j == mot.len() {
            return true;
        }
        i += 1;
    }
    false
}

/// LA PHRASE D'UN AVIS, courte : ce qui se passe, ou ce que la personne a a faire. Seule `dit!` l'ecrit.
#[derive(Debug, Clone, PartialEq)]
pub struct PhraseCourte(String);

impl PhraseCourte {
    /// Ce que `dit!` a compose. Des valeurs trop longues (une liste entiere) font echouer l'essai qui les joue.
    #[doc(hidden)]
    pub fn composee(texte: String) -> PhraseCourte {
        debug_assert!(texte.chars().count() <= DITE_AU_PLUS, "avis trop long, le détail va dans le « i » : {}", texte);
        PhraseCourte(texte)
    }
}

/// UNE PHRASE D'AVIS : comme `format!`, d'un litteral que le compilateur verifie (`avis::verifier`).
#[macro_export]
macro_rules! dit {
    ($phrase:literal $($valeurs:tt)*) => {{
        const _: () = $crate::avis::verifier($phrase);
        $crate::avis::PhraseCourte::composee(format!($phrase $($valeurs)*))
    }};
}

/// CE QUI FONDE UN AVIS : les passages de texte qui le disent, au moins un.
#[derive(Debug, Clone)]
pub struct Selon(Vec<Source>);

impl From<&Fondement> for Selon {
    fn from(f: &Fondement) -> Selon {
        Selon(f.sources().into_iter().cloned().collect())
    }
}

impl From<&Source> for Selon {
    fn from(s: &Source) -> Selon {
        Selon(vec![s.clone()])
    }
}

impl From<&PassagesLus<'_>> for Selon {
    fn from(p: &PassagesLus<'_>) -> Selon {
        Selon(p.sources().iter().map(|s| (*s).clone()).collect())
    }
}

/// UN AVIS POSE SUR LA PAIE ; `info` : il renseigne sans rien demander, ou vient de la convention (un minimum), en gris
/// sur la carte ; sinon il demande de verifier ou de corriger. Il s'ecrit dans la paie et dans son compteur de conges,
/// `detail` et `liens` quand il en a : ce qui s'y relit est ce que la personne a vu.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(try_from = "AvisEcrit")]
pub struct Avis {
    texte: String,
    info: bool,
    #[serde(skip_serializing_if = "String::is_empty")]
    detail: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    liens: Vec<TexteALire>,
}

impl Avis {
    /// Un avis qui renseigne.
    pub fn info(phrase: PhraseCourte, selon: impl Into<Selon>) -> Avis {
        Avis::nouveau(phrase, true, selon.into())
    }

    /// Un avis qui demande de verifier ou de corriger.
    pub fn avertir(phrase: PhraseCourte, selon: impl Into<Selon>) -> Avis {
        Avis::nouveau(phrase, false, selon.into())
    }

    fn nouveau(PhraseCourte(texte): PhraseCourte, info: bool, selon: Selon) -> Avis {
        Avis { texte, info, detail: String::new(), liens: Vec::new() }.et_selon(selon)
    }

    /// Le meme, fonde aussi sur `selon` : ses mots a la suite dans le « i », son lien a la suite des autres.
    pub fn et_selon(mut self, selon: impl Into<Selon>) -> Avis {
        for s in selon.into().0 {
            let cite = s.recopie();
            if !self.detail.contains(&cite) {
                self.detail.push_str(if self.detail.is_empty() { "" } else { "\n" });
                self.detail.push_str(&cite);
            }
            let lien = TexteALire::nomme(&s);
            if !self.liens.contains(&lien) {
                self.liens.push(lien);
            }
        }
        self
    }

    /// Le meme, son detail en tete du « i », avant les mots des textes : le calcul, un cas de plus.
    pub fn en_detail(mut self, detail: impl AsRef<str>) -> Avis {
        if !detail.as_ref().is_empty() {
            self.detail = format!("{}\n{}", detail.as_ref(), self.detail);
        }
        self
    }

    pub fn texte(&self) -> &str {
        &self.texte
    }

    pub fn est_une_info(&self) -> bool {
        self.info
    }

    /// Ce que dit son « i » : le detail du calcul, et les mots de chaque texte. Vide pour un avis ecrit avant lui.
    pub fn detail(&self) -> &str {
        &self.detail
    }

    /// Les textes qui le fondent, chacun nomme et ouvert sur son passage. Vide pour un avis ecrit sans.
    pub fn liens(&self) -> &[TexteALire] {
        &self.liens
    }
}

/// UN AVIS TEL QU'IL S'ECRIT dans une paie ou un compteur. Ecrit avant, il se lit tel qu'il etait, et le premier
/// enregistrement le reecrit : sans `detail` ; sans lien ; avec un lien sans adresse (`LienEcrit`) ; ou avec
/// `convention`, l'adresse de sa seule convention (`TexteALire::la_convention_gardee`). L'avis du minimum conventionnel
/// s'est ecrit d'abord avec cette adresse collee au bout de sa phrase (« … vérifiez-le sur le texte de la convention :
/// https://… . ») : la phrase et l'adresse se separent. `convention` et `liens` ensemble se refusent : aucune ecriture ne
/// les a jamais portes ensemble.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct AvisEcrit {
    texte: String,
    info: bool,
    detail: Option<String>,
    convention: Option<socle::adresse::Url>,
    liens: Option<Vec<LienEcrit>>,
}

/// Un lien tel qu'il s'ecrit ; sans adresse, un passage recopie avant que chacun ait la sienne : ses mots vont au detail.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct LienEcrit {
    libelle: String,
    adresse: Option<String>,
}

impl TryFrom<AvisEcrit> for Avis {
    type Error = String;
    fn try_from(a: AvisEcrit) -> Result<Avis, String> {
        const AVANT: &str = " vérifiez-le sur le texte de la convention : ";
        let (texte, info) = (a.texte, a.info);
        let mut dits: Vec<String> = a.detail.into_iter().collect();
        match (a.convention, a.liens) {
            (None, Some(ecrits)) => {
                let mut liens = Vec::new();
                for l in ecrits {
                    match l.adresse {
                        Some(adresse) => liens.push(TexteALire::garde(l.libelle, adresse)),
                        None => dits.push(l.libelle),
                    }
                }
                Ok(Avis { texte, info, detail: dits.join("\n"), liens })
            }
            (Some(adresse), None) => Ok(Avis { texte, info, detail: dits.join("\n"), liens: vec![TexteALire::la_convention_gardee(&adresse)] }),
            (Some(_), Some(_)) => Err("un avis dit ses liens (`liens`) ou l'adresse de sa convention (`convention`), pas les deux".to_string()),
            (None, None) => {
                // L'ancienne phrase ecrivait « {phrase}{AVANT}{adresse}. » : seul ce dernier point se retire, et une
                // adresse qui finit elle-meme par un point le garde. Une adresse qui ne se lit pas laisse l'avis tel qu'il
                // s'ecrivait, la phrase entiere : le meme texte qu'avant, rien de perdu.
                let ancienne = || {
                    let (phrase, adresse) = texte.rsplit_once(AVANT)?;
                    let adresse = socle::adresse::Url::lire(adresse.strip_suffix('.')?).ok()?;
                    Some((format!("{} vérifiez-le sur le texte de la convention.", phrase), adresse))
                };
                let detail = dits.join("\n");
                Ok(match ancienne() {
                    Some((phrase, adresse)) => Avis { texte: phrase, info, detail, liens: vec![TexteALire::la_convention_gardee(&adresse)] },
                    None => Avis { texte, info, detail, liens: Vec::new() },
                })
            }
        }
    }
}
