//! LE MOIS CIVIL `AAAA-MM` : la cle d'un mois de paie, d'un fichier d'engagements (`engagements/2026-11.json`), d'un
//! dossier de documents, d'une echeance. Il se lit une fois, a sa porte : `serde` (la meme chaine dans le JSON), le nom
//! d'un fichier ou d'un dossier lu sur le disque (`fichiers::nommes_d_un_mois`), un argument tape (`socle::ligne::Argument`), une zone d'une
//! piece lue (`socle::piece::Zone`) ; un texte n'en devient pas un ailleurs (`lire` n'est pas publique). Il ne s'ecrit
//! que sous cette forme ; son annee, son numero, son nom, le suivant et le precedent se lisent de lui.
//!
//! Quatre chiffres, un tiret, un numero de 01 a 12, rien d'autre : le mois d'une paie est celui que sa DSN declare, « le
//! premier jour du mois civil au titre duquel est etablie la paie », de forme `(01)(0[1-9]|1[0-2])(20)[0-9]{2}`
//! (S20.G00.05.005, `atelier/reference/norme-dsn/texte-2027/bloc-S20.G00.05.txt` l. 122-129). La norme n'admet « 00 »
//! qu'au mois d'une date de naissance inconnue (S21.G00.30.006, `bloc-S21.G00.30.txt` l. 143-148), ce que
//! `declarations::champs` lit du mois de naissance d'un NIR : jamais au mois d'une paie. Un mois nomme aussi un fichier ou
//! un dossier : `../config` ou `2026-06/envoi` n'en sont pas.

use crate::date::{jours_du_mois, repr_texte, Duree, EnMois, Jour};
use crate::echec::{refus, R};

/// Un mois civil, de 0001-01 a 9999-12. L'ordre est celui du calendrier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Mois {
    an: i32,
    numero: u32,
}

/// UN MOIS TEL QU'UNE PHRASE LE CITE (`Mois::dit`) : « octobre 2026 », ou « d'octobre 2026 » (`precede_de`), en clair.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MoisDit {
    mois: Mois,
    graphie: Graphie,
    de: bool,
}

impl MoisDit {
    /// Le mois precede de « de », elide devant une voyelle (`texte::de`).
    pub fn precede_de(self) -> MoisDit {
        MoisDit { de: true, ..self }
    }
}

impl std::fmt::Display for MoisDit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let l = self.mois.libelle(self.graphie);
        if self.de { f.write_str(&crate::texte::de(&l)) } else { f.write_str(&l) }
    }
}

impl crate::forme::Citable for MoisDit {
    fn citation(&self) -> crate::forme::Citation {
        crate::forme::Citation::en_clair(self)
    }
}

/// Les graphies d'un nom de mois que le moteur ecrit :
/// - `Titre` (« Aout ») : sans accent, la majuscule en tete : noms de fichiers (`DSN_Aout2026.dsn`), libelles des
///   ecritures comptables, en-tetes des colonnes d'un mois (abreges) ;
/// - `TitreAccentue` (« Août ») : avec ses accents, la majuscule en tete : periodes, titres et sections des etats
///   (`documents::tableaux_export::libelle_mois`) ;
/// - `Accentuee` (« août ») : dans une phrase en francais (courriels, contrats, avenants, ecrans) ;
/// - `Abregee` (« janv. ») : sous les jours d'une carte de la page Paie (une carte importee) ;
/// - `TroisLettres` (« aou ») : dans le motif d'un virement de salaire (`documents::motif_de_virement`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Graphie {
    Titre,
    TitreAccentue,
    Accentuee,
    Abregee,
    TroisLettres,
}

const MOIS_TITRE: [&str; 12] = ["Janvier", "Fevrier", "Mars", "Avril", "Mai", "Juin", "Juillet", "Aout", "Septembre", "Octobre", "Novembre", "Decembre"];
const MOIS_TITRE_ACCENTUE: [&str; 12] = ["Janvier", "Février", "Mars", "Avril", "Mai", "Juin", "Juillet", "Août", "Septembre", "Octobre", "Novembre", "Décembre"];
const MOIS_ACCENTUE: [&str; 12] = ["janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre"];
const MOIS_ABREGE: [&str; 12] = ["janv.", "févr.", "mars", "avril", "mai", "juin", "juil.", "août", "sept.", "oct.", "nov.", "déc."];
/// Trois lettres sans accent, le choix de l'editeur (Leandre, 02/12/2026), aucun texte ne les fixant : les trois
/// premieres lettres du nom, sans accent ; juin et juillet, qui les partagent (« jui »), gardent leurs
/// deux premieres et la lettre qui les distingue, la derniere de juin (« jun ») et la quatrieme de juillet (« jul »).
const MOIS_TROIS_LETTRES: [&str; 12] = ["jan", "fev", "mar", "avr", "mai", "jun", "jul", "aou", "sep", "oct", "nov", "dec"];

/// UNE ANNEE OU UN MOIS QU'UN TEXTE DEPOSE FIXE, ecrit dans le code : `socle::annee!("2026")`, `socle::mois!("2026-03")`.
/// Le texte est une constante (`TEXTE`), lue a la compilation : aucun texte lu a l'execution ne devient une annee ou un
/// mois par ce chemin.
pub trait DateEcrite {
    const TEXTE: &'static str;
    const ANNEE: Annee = Annee::constante(Self::TEXTE);
    const MOIS: Mois = Mois::constante(Self::TEXTE);
}

/// L'annee ecrite `AAAA` dans le code, lue a la compilation (`DateEcrite`).
#[macro_export]
macro_rules! annee {
    ($texte:literal) => {{
        enum Ecrite {}
        impl $crate::mois::DateEcrite for Ecrite {
            const TEXTE: &'static str = $texte;
        }
        const LUE: $crate::mois::Annee = <Ecrite as $crate::mois::DateEcrite>::ANNEE;
        LUE
    }};
}

/// Le mois ecrit `AAAA-MM` dans le code, lu a la compilation (`DateEcrite`).
#[macro_export]
macro_rules! mois {
    ($texte:literal) => {{
        enum Ecrit {}
        impl $crate::mois::DateEcrite for Ecrit {
            const TEXTE: &'static str = $texte;
        }
        const LU: $crate::mois::Mois = <Ecrit as $crate::mois::DateEcrite>::MOIS;
        LU
    }};
}

/// Le nombre que les `n` chiffres de `o` ecrivent a partir de `de`, a la compilation (`DateEcrite`) : un octet qui
/// n'est pas un chiffre ne compile pas.
const fn chiffres_constants(o: &[u8], de: usize, n: usize) -> u32 {
    let mut v = 0;
    let mut i = de;
    while i < de + n {
        assert!(o[i].is_ascii_digit(), "une date constante s'écrit en chiffres");
        v = v * 10 + (o[i] - b'0') as u32;
        i += 1;
    }
    v
}

/// Le refus d'un numero de mois hors de 1 a 12 : « 00 » n'est pas decembre, « 13 » n'est pas janvier.
pub fn mois_impossible(mois: impl crate::forme::Citable) -> crate::forme::PhraseQuiCite {
    crate::cite!("mois impossible : {}", mois)
}

impl Mois {
    /// Le mois `numero` (1 a 12) de l'annee `an` (1 a 9999) ; refus sinon.
    pub(crate) fn nouveau(an: i32, numero: u32) -> R<Mois> {
        if !(1..=9999).contains(&an) {
            return Err(refus(crate::date::annee_impossible(an)));
        }
        if !(1..=12).contains(&numero) {
            return Err(refus(mois_impossible(numero)));
        }
        Ok(Mois { an, numero })
    }

    /// Le mois ecrit `AAAA-MM` dans le code (`DateEcrite::MOIS`) : une autre ecriture, ou un mois hors du calendrier,
    /// arrete la compilation.
    const fn constante(texte: &str) -> Mois {
        let o = texte.as_bytes();
        assert!(o.len() == 7 && o[4] == b'-', "un mois constant s'ecrit AAAA-MM");
        let (an, numero) = (chiffres_constants(o, 0, 4), chiffres_constants(o, 5, 2));
        assert!(1 <= an && an <= 9999 && 1 <= numero && numero <= 12, "mois hors du calendrier");
        Mois { an: an as i32, numero }
    }

    /// Un mois ecrit `AAAA-MM` ; toute autre forme se refuse.
    pub(crate) fn lire(texte: &str) -> R<Mois> {
        let b = texte.as_bytes();
        if !(b.len() == 7 && b[4] == b'-' && b[..4].iter().chain(&b[5..]).all(u8::is_ascii_digit)) {
            return Err(refus(crate::cite!("mois illisible : {} (attendu : AAAA-MM)", repr_texte(texte))));
        }
        Mois::nouveau(texte[..4].parse().map_err(|_| refus(crate::date::HORS_CALENDRIER))?, texte[5..].parse().map_err(|_| refus(crate::date::HORS_CALENDRIER))?)
    }

    /// Le mois ecrit `AAAA-MM`, s'il en est un (`lire` dit pourquoi un texte n'en est pas un).
    pub(crate) fn du_texte(texte: &str) -> Option<Mois> {
        let b = texte.as_bytes();
        if !(b.len() == 7 && b[4] == b'-' && b[..4].iter().chain(&b[5..]).all(u8::is_ascii_digit)) {
            return None;
        }
        let nombre = |s: &[u8]| s.iter().fold(0u32, |n, c| n * 10 + u32::from(c - b'0'));
        let (an, numero) = (nombre(&b[..4]) as i32, nombre(&b[5..]));
        ((1..=9999).contains(&an) && (1..=12).contains(&numero)).then_some(Mois { an, numero })
    }

    /// Le mois tel qu'une DSN le declare (S20.G00.05.005) : `01MMAAAA`, le premier jour du mois ; toute autre forme se
    /// refuse.
    pub(crate) fn de_la_dsn(texte: &str) -> R<Mois> {
        let b = texte.as_bytes();
        if !(b.len() == 8 && b.starts_with(b"01") && b.iter().all(u8::is_ascii_digit)) {
            return Err(refus(crate::cite!("mois de DSN illisible : {} (attendu : 01MMAAAA)", repr_texte(texte))));
        }
        Mois::nouveau(texte[4..].parse().map_err(|_| refus(crate::date::HORS_CALENDRIER))?, texte[2..4].parse().map_err(|_| refus(crate::date::HORS_CALENDRIER))?)
    }

    /// Le mois que nomme un fichier ou un dossier du disque, sans son extension (`engagements/2026-11.json`,
    /// `sorties/2026-11/`), lu par `fichiers::nommes_d_un_mois` et par ce que la fenetre sert (`/fichier-ecrit`) ; `None` :
    /// ce nom n'est pas un mois.
    pub fn du_nom(nom: &std::ffi::OsStr) -> Option<Mois> {
        nom.to_str().and_then(Mois::du_texte)
    }

    /// Le mois du jour `j`.
    pub fn du_jour(j: &Jour) -> Mois {
        Mois { an: j.an, numero: j.mois }
    }

    /// Son annee civile.
    pub fn annee(self) -> Annee {
        Annee(self.an)
    }

    /// Le numero du mois, de 1 a 12.
    pub fn numero(self) -> u32 {
        self.numero
    }

    /// Le nom du mois dans la graphie `g`.
    pub fn nom(self, g: Graphie) -> &'static str {
        self.de_l_annee().nom(g)
    }

    /// Le mois de l'annee qu'il est, sans son annee.
    pub fn de_l_annee(self) -> MoisDeLAnnee {
        MoisDeLAnnee(self.numero)
    }

    /// « octobre 2026 », dans la graphie `g`.
    pub fn libelle(self, g: Graphie) -> String {
        format!("{} {:04}", self.nom(g), self.an)
    }

    /// « octobre 2026 », dans la graphie `g`, tel qu'une phrase le cite (`forme::Citable`) : en clair.
    pub fn dit(self, g: Graphie) -> MoisDit {
        MoisDit { mois: self, graphie: g, de: false }
    }

    /// `MM`, son numero sur deux chiffres (« 05 »).
    pub fn mm(self) -> String {
        format!("{:02}", self.numero)
    }

    /// `MM/AAAA` (« 05/2026 »).
    pub fn mm_aaaa(self) -> String {
        format!("{:02}/{:04}", self.numero, self.an)
    }

    /// L'etiquette du mois dans le nom d'un fichier : « Aout2026 » (le nom en titre, sans accent).
    pub fn etiquette(self) -> String {
        format!("{}{:04}", self.nom(Graphie::Titre), self.an)
    }

    /// LE MOIS QUI SUIT DE `d` CELUI-CI ; refus hors des annees 1 a 9999.
    #[track_caller]
    pub fn apres(self, d: Duree<EnMois>) -> R<Mois> {
        self.plus(d.nombre_de_mois())
    }

    /// LE MOIS QUI PRECEDE DE `d` CELUI-CI ; refus hors des annees 1 a 9999.
    #[track_caller]
    pub fn avant(self, d: Duree<EnMois>) -> R<Mois> {
        self.plus(-d.nombre_de_mois())
    }

    /// Le mois `n` mois plus loin (en arriere si `n` est negatif) ; refus hors des annees 1 a 9999.
    fn plus(self, n: i64) -> R<Mois> {
        let rang = i64::from(self.an) * 12 + i64::from(self.numero) - 1 + n;
        let an = i32::try_from(rang.div_euclid(12)).map_err(|_| refus(crate::date::HORS_CALENDRIER))?;
        Mois::nouveau(an, (rang.rem_euclid(12) + 1) as u32).map_err(|_| refus(crate::date::HORS_CALENDRIER))
    }

    /// Le mois suivant (decembre 9999 n'en a pas : il se rend lui-meme, aucun mois de paie n'y va).
    pub fn suivant(self) -> Mois {
        match (self.an, self.numero) {
            (9999, 12) => self,
            (an, 12) => Mois { an: an + 1, numero: 1 },
            (an, numero) => Mois { an, numero: numero + 1 },
        }
    }

    /// Le mois precedent (janvier de l'an 1 n'en a pas : il se rend lui-meme).
    pub fn precedent(self) -> Mois {
        match (self.an, self.numero) {
            (1, 1) => self,
            (an, 1) => Mois { an: an - 1, numero: 12 },
            (an, numero) => Mois { an, numero: numero - 1 },
        }
    }

    /// Le nombre de jours du mois.
    pub fn jours(self) -> u32 {
        jours_du_mois(self.an, self.numero)
    }

    /// Le premier jour du mois.
    pub fn premier_jour(self) -> Jour {
        Jour { an: self.an, mois: self.numero, jour: 1 }
    }

    /// Le dernier jour du mois.
    pub fn dernier_jour(self) -> Jour {
        Jour { an: self.an, mois: self.numero, jour: self.jours() }
    }

    /// Le jour `jour` du mois, s'il existe.
    pub fn jour(self, jour: u32) -> Option<Jour> {
        Jour::nouveau(self.an, self.numero, jour)
    }

    /// Le jour `jour` du mois, ou le refus qui dit la date impossible.
    #[track_caller]
    pub fn jour_exige(self, jour: u32) -> R<Jour> {
        match self.jour(jour) {
            Some(j) => Ok(j),
            None => Err(refus(crate::date::jour_impossible(self.an, self.numero, jour))),
        }
    }

    /// Le jour `j` est-il dans ce mois ?
    pub fn contient(self, j: &Jour) -> bool {
        Mois::du_jour(j) == self
    }

    /// Les mois de celui-ci a `dernier` inclus ; aucun si `dernier` le precede.
    pub fn jusqu_a(self, dernier: Mois) -> Vec<Mois> {
        let mut m = self;
        let mut sortie = Vec::new();
        while m <= dernier {
            sortie.push(m);
            if m.suivant() == m {
                break;
            }
            m = m.suivant();
        }
        sortie
    }
}

/// UN MOIS DE L'ANNEE, sans annee : janvier a decembre (la colonne d'un mois au recapitulatif annuel). Il ne se
/// fabrique que d'un mois civil (`Mois::de_l_annee`) ou parmi les douze (`MoisDeLAnnee::TOUS`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MoisDeLAnnee(u32);

impl MoisDeLAnnee {
    /// Les douze, de janvier a decembre.
    pub const TOUS: [MoisDeLAnnee; 12] = [
        MoisDeLAnnee(1), MoisDeLAnnee(2), MoisDeLAnnee(3), MoisDeLAnnee(4), MoisDeLAnnee(5), MoisDeLAnnee(6),
        MoisDeLAnnee(7), MoisDeLAnnee(8), MoisDeLAnnee(9), MoisDeLAnnee(10), MoisDeLAnnee(11), MoisDeLAnnee(12),
    ];

    /// Mars (le 31 mars borne l'annee de conges des certificats Congés Spectacles).
    pub const MARS: MoisDeLAnnee = MoisDeLAnnee(3);

    /// Son numero, de 1 a 12.
    pub fn numero(self) -> u32 {
        self.0
    }

    /// Son nom dans la graphie `g` : la seule table des noms de mois du moteur.
    pub fn nom(self, g: Graphie) -> &'static str {
        let table = match g {
            Graphie::Titre => &MOIS_TITRE,
            Graphie::TitreAccentue => &MOIS_TITRE_ACCENTUE,
            Graphie::Accentuee => &MOIS_ACCENTUE,
            Graphie::Abregee => &MOIS_ABREGE,
            Graphie::TroisLettres => &MOIS_TROIS_LETTRES,
        };
        table[(self.0 - 1) as usize]
    }
}

/// La lecture de serde : un mois de l'annee s'ecrit par son numero (`3` : mars) dans un fichier qui le dit ainsi
/// (`echeancier-base.json`) ; hors de 1 a 12, refus.
impl<'de> serde::Deserialize<'de> for MoisDeLAnnee {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<MoisDeLAnnee, D::Error> {
        let n = <u32 as serde::Deserialize>::deserialize(d)?;
        match (1..=12).contains(&n) {
            true => Ok(MoisDeLAnnee(n)),
            false => Err(crate::forme::refus_qui_cite(crate::forme::PhraseQuiCite::citee(n.to_string()).puis_mots(" n'est pas un mois de l'année (1 à 12)"))),
        }
    }
}

/// UNE ANNEE CIVILE, de 0001 a 9999 : la cle d'une annee de salaires (la CASC-SVP se regularise et se taxe par annee,
/// `donnees/casc-svp-base.json`). Elle se lit une fois (`serde`) et s'ecrit en nombre dans le JSON (`2025`) ; cle d'un
/// objet, en texte, comme toute cle (`"2025"`) ; l'ordre est celui du calendrier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Annee(i32);

impl Annee {
    /// L'annee `an` (1 a 9999) ; refus sinon.
    pub(crate) fn nouvelle(an: i64) -> R<Annee> {
        if !(1..=9999).contains(&an) {
            return Err(refus(crate::date::annee_impossible(an)));
        }
        // De 1 a 9999, l'annee tient sur 32 bits.
        Ok(Annee(an as i32))
    }

    /// L'annee du mois `m`.
    pub fn du_mois(m: Mois) -> Annee {
        Annee(m.an)
    }

    /// L'annee ecrite `AAAA` dans le code (`DateEcrite::ANNEE`) : une autre ecriture, ou une annee hors de 1 a 9999,
    /// arrete la compilation.
    const fn constante(texte: &str) -> Annee {
        let o = texte.as_bytes();
        assert!(o.len() == 4, "une année constante s'écrit AAAA");
        let an = chiffres_constants(o, 0, 4);
        assert!(1 <= an && an <= 9999, "année hors du calendrier");
        Annee(an as i32)
    }

    /// Son millesime, au calcul du calendrier (`feries`) et aux ecritures du socle.
    pub(crate) fn nombre(self) -> i32 {
        self.0
    }

    /// L'annee du jour `j`.
    pub fn du_jour(j: &Jour) -> Annee {
        Annee(j.an)
    }

    /// L'annee `n` ans plus loin (en arriere si `n` est negatif) ; refus hors des annees 1 a 9999.
    fn plus(self, n: i32) -> R<Annee> {
        Annee::nouvelle(i64::from(self.0) + i64::from(n))
    }

    /// L'annee d'avant ; refus avant l'an 1.
    pub fn precedente(self) -> R<Annee> {
        self.plus(-1)
    }

    /// L'annee d'apres ; refus apres 9999.
    pub fn suivante(self) -> R<Annee> {
        self.plus(1)
    }

    /// Les annees de celle-ci a `derniere` incluse ; aucune si `derniere` la precede.
    pub fn jusqu_a(self, derniere: Annee) -> Vec<Annee> {
        (self.0..=derniere.0).map(Annee).collect()
    }

    /// LES ANNEES CIVILES ENTIERES QUE LA DUREE `d` COUVRE AVANT CELLE-CI (cinq ans : les cinq d'avant), de la plus
    /// ancienne a celle d'avant ; celles d'avant l'an 1 n'existent pas.
    pub fn les_precedentes(self, d: Duree<EnMois>) -> Vec<Annee> {
        let debut = match self.premier_jour().avant(d) {
            Ok(j) if j.mois == 1 && j.jour == 1 => j.an,
            Ok(j) => j.an + 1,
            // Plus loin que le 1er janvier de l'an 1 : il est la premiere annee.
            Err(_) => 1,
        };
        (debut..self.0).map(Annee).collect()
    }

    /// Le mois `m` de l'annee.
    pub fn mois(self, m: MoisDeLAnnee) -> Mois {
        Mois { an: self.0, numero: m.0 }
    }

    /// Ses douze mois, de janvier a decembre.
    pub fn les_mois(self) -> [Mois; 12] {
        MoisDeLAnnee::TOUS.map(|m| self.mois(m))
    }

    /// Janvier de l'annee.
    pub fn janvier(self) -> Mois {
        Mois { an: self.0, numero: 1 }
    }

    /// Decembre de l'annee.
    pub fn decembre(self) -> Mois {
        Mois { an: self.0, numero: 12 }
    }

    /// Le 1er janvier ; ecrit en constante, le premier jour d'une annee qu'un texte fixe.
    pub const fn premier_jour(self) -> Jour {
        Jour { an: self.0, mois: 1, jour: 1 }
    }

    /// `AA`, ses deux derniers chiffres (« 26 »).
    pub fn aa(self) -> String {
        format!("{:02}", self.0 % 100)
    }

    /// Le 31 decembre.
    pub fn dernier_jour(self) -> Jour {
        self.decembre().dernier_jour()
    }

    /// Est-elle bissextile ?
    pub fn bissextile(self) -> bool {
        crate::date::bissextile(self.0)
    }
}

impl std::fmt::Display for Annee {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:04}", self.0)
    }
}

impl serde::Serialize for Annee {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_i32(self.0)
    }
}

/// La lecture de serde, un nombre (une cle d'objet, son texte), dont le refus se dit dans le sien ; dans la charge d'une
/// route (`forme::lire_saisie`), aussi l'annee qu'une personne a tapee (`grandeurs::lu::entier`, « 2026 »).
impl<'de> serde::Deserialize<'de> for Annee {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Annee, D::Error> {
        match crate::forme::en_saisie() {
            true => {
                let n = crate::grandeurs::lu::entier(d, "une année")?;
                let an = i64::try_from(n).map_err(serde::de::Error::custom)?;
                Annee::nouvelle(an).map_err(|e| serde::de::Error::custom(e))
            }
            false => Annee::nouvelle(<i64 as serde::Deserialize>::deserialize(d)?).map_err(serde::de::Error::custom),
        }
    }
}

/// LA PERIODE DEMANDEE : un mois, une annee, ou toutes les annees (ce qu'un etat exporte, ce que porte le dossier d'un
/// salarie). Elle s'ecrit en un texte et se lit de lui, a sa porte : `AAAA-MM` (un mois), `AAAA` (une annee), `toutes` ;
/// tout autre texte se refuse en le disant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PeriodeDemandee {
    Mois(Mois),
    Annee(Annee),
    Toutes,
}

/// Le texte de toutes les annees.
const TOUTES: &str = "toutes";

impl PeriodeDemandee {
    /// La periode ecrite `AAAA-MM`, `AAAA` ou `toutes` ; toute autre forme se refuse.
    pub(crate) fn lire(texte: &str) -> R<PeriodeDemandee> {
        let b = texte.as_bytes();
        if texte == TOUTES {
            Ok(PeriodeDemandee::Toutes)
        } else if b.len() == 4 && b.iter().all(u8::is_ascii_digit) {
            Ok(PeriodeDemandee::Annee(Annee::nouvelle(texte.parse().map_err(|_| refus(crate::date::HORS_CALENDRIER))?)?))
        } else if b.len() == 7 {
            Ok(PeriodeDemandee::Mois(Mois::lire(texte)?))
        } else {
            Err(refus(crate::cite!("période illisible : {} (attendu : un mois AAAA-MM, une année AAAA, ou toutes)", repr_texte(texte))))
        }
    }

    /// La periode que disent le mois, l'annee et « toutes les annees » d'une demande qui les porte a part : une seule des
    /// trois, sinon le refus `phrase`.
    pub fn des_trois(mois: Option<Mois>, annee: Option<Annee>, toutes: bool, phrase: &'static str) -> R<PeriodeDemandee> {
        match (mois, annee, toutes) {
            (Some(m), None, false) => Ok(PeriodeDemandee::Mois(m)),
            (None, Some(a), false) => Ok(PeriodeDemandee::Annee(a)),
            (None, None, true) => Ok(PeriodeDemandee::Toutes),
            _ => Err(refus(phrase)),
        }
    }

    /// Le mois, l'annee et « toutes les annees », tels qu'une demande qui les porte a part les prend.
    pub fn en_trois(&self) -> (Option<Mois>, Option<Annee>, bool) {
        match self {
            PeriodeDemandee::Mois(m) => (Some(*m), None, false),
            PeriodeDemandee::Annee(a) => (None, Some(*a), false),
            PeriodeDemandee::Toutes => (None, None, true),
        }
    }

    /// Le dernier mois de la periode ; `None` : toutes les annees.
    pub fn dernier_mois(&self) -> Option<Mois> {
        match self {
            PeriodeDemandee::Mois(m) => Some(*m),
            PeriodeDemandee::Annee(a) => Some(a.les_mois()[11]),
            PeriodeDemandee::Toutes => None,
        }
    }

    /// Le mois `m` est-il de la periode ?
    pub fn contient(&self, m: Mois) -> bool {
        match self {
            PeriodeDemandee::Toutes => true,
            PeriodeDemandee::Mois(u) => m == *u,
            PeriodeDemandee::Annee(a) => Annee::du_mois(m) == *a,
        }
    }

    /// Ce qui entre dans le nom d'un fichier d'export.
    pub fn nom(&self) -> crate::fichiers::NomDeFichier {
        match self {
            PeriodeDemandee::Toutes => const { crate::fichiers::NomDeFichier::du_moteur("toutes-les-annees") },
            PeriodeDemandee::Mois(m) => crate::fichiers::NomDeFichier::from(*m),
            PeriodeDemandee::Annee(a) => crate::fichiers::NomDeFichier::from(*a),
        }
    }
}

impl std::fmt::Display for PeriodeDemandee {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PeriodeDemandee::Mois(m) => write!(f, "{}", m),
            PeriodeDemandee::Annee(a) => write!(f, "{}", a),
            PeriodeDemandee::Toutes => f.write_str(TOUTES),
        }
    }
}

impl serde::Serialize for PeriodeDemandee {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> serde::Deserialize<'de> for PeriodeDemandee {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<PeriodeDemandee, D::Error> {
        PeriodeDemandee::lire(&String::deserialize(d)?).map_err(serde::de::Error::custom)
    }
}

/// LE RANG D'UN NUMERO DANS LA SUITE DE SON ANNEE : celui d'un numero de contrat (`FA1.26.16` : 16) ou d'un numero de
/// bulletin (`12/2026` : 12). La suite commence au premier (`PREMIER`) et chaque rang donne le suivant ; il se lit d'une
/// zone ecrite en chiffres (`piece::format::Rang`) et s'ecrit par `Display` (qui suit la largeur demandee : `{:02}`).
/// L'ordre est celui de la suite.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RangDansLAnnee(u32);

impl RangDansLAnnee {
    /// Le premier de l'annee.
    pub const PREMIER: RangDansLAnnee = RangDansLAnnee(1);

    /// Le rang ecrit `n` (une zone lue, `piece::format::Rang`).
    pub(crate) fn lu(n: u32) -> RangDansLAnnee {
        RangDansLAnnee(n)
    }

    /// Le rang qui le suit.
    pub fn suivant(self) -> RangDansLAnnee {
        RangDansLAnnee(self.0 + 1)
    }
}

impl std::fmt::Display for RangDansLAnnee {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(&self.0, f)
    }
}

/// Le mois dont parle un acte, ou le jour qui le date (l'evenement d'un signalement) : ecrit `AAAA-MM` ou `AAAA-MM-JJ`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoisOuJour {
    Mois(Mois),
    Jour(Jour),
}

impl MoisOuJour {
    /// Son mois : le mois meme, ou celui du jour.
    pub fn mois(self) -> Mois {
        match self {
            MoisOuJour::Mois(m) => m,
            MoisOuJour::Jour(j) => j.mois_civil(),
        }
    }
}

impl std::fmt::Display for MoisOuJour {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MoisOuJour::Mois(m) => m.fmt(f),
            MoisOuJour::Jour(j) => f.write_str(&j.iso()),
        }
    }
}

/// Deux se comparent comme leurs textes : un mois precede les jours de ce mois.
impl PartialOrd for MoisOuJour {
    fn partial_cmp(&self, autre: &MoisOuJour) -> Option<std::cmp::Ordering> {
        Some(self.cmp(autre))
    }
}

impl Ord for MoisOuJour {
    fn cmp(&self, autre: &MoisOuJour) -> std::cmp::Ordering {
        self.to_string().cmp(&autre.to_string())
    }
}

impl serde::Serialize for MoisOuJour {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        crate::masque::en_clair(self.to_string().as_str(), s)
    }
}

/// Lu dans son ecriture, et elle seule : `AAAA-MM` un mois, `AAAA-MM-JJ` un jour.
impl<'de> serde::Deserialize<'de> for MoisOuJour {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<MoisOuJour, D::Error> {
        let s = String::deserialize(d)?;
        if let Ok(m) = Mois::lire(&s) {
            return Ok(MoisOuJour::Mois(m));
        }
        match crate::date::Jour::lire(&s) {
            Ok(j) if j.iso() == s => Ok(MoisOuJour::Jour(j)),
            _ => Err(crate::forme::refus_qui_cite(crate::forme::PhraseQuiCite::mots("« ").puis_citee(s).puis_mots(" » n'est ni un mois AAAA-MM ni un jour AAAA-MM-JJ"))),
        }
    }
}

impl std::fmt::Display for Mois {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:04}-{:02}", self.an, self.numero)
    }
}

impl serde::Serialize for Mois {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        // Un mois est en clair (`forme::Citable`) : le masque de l'editeur le prend tel quel (`masque::EN_CLAIR`).
        crate::masque::en_clair(self.to_string().as_str(), s)
    }
}

/// La lecture de serde, dont le refus se dit dans le sien.
impl<'de> serde::Deserialize<'de> for Mois {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Mois, D::Error> {
        Mois::lire(&String::deserialize(d)?).map_err(serde::de::Error::custom)
    }
}

impl From<Mois> for String {
    fn from(m: Mois) -> String {
        m.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Un mois se lit `AAAA-MM`, de 01 a 12, et rien d'autre (S20.G00.05.005) ; le JSON garde la meme chaine.
    #[test]
    fn un_mois_se_lit_aaaa_mm_et_rien_d_autre() {
        let m = Mois::lire("2026-12").unwrap();
        assert_eq!((m.annee(), m.numero(), m.to_string()), (Annee::nouvelle(2026).unwrap(), 12, "2026-12".to_string()));
        assert_eq!(m.suivant().to_string(), "2027-01");
        assert_eq!(m.suivant().precedent(), m);
        for faux in ["2026-13", "2026-00", "2026-1", "../config", "2026-06/envoi", "2026-12-01", " 2026-12"] {
            assert!(Mois::lire(faux).is_err(), "{} n'est pas un mois", faux);
        }
        assert_eq!(serde_json::to_value(m).unwrap(), serde_json::json!("2026-12"));
        assert_eq!(serde_json::from_value::<Mois>(serde_json::json!("2026-02")).unwrap().dernier_jour().iso(), "2026-02-28");
        assert!(serde_json::from_value::<Mois>(serde_json::json!("2026-13")).is_err());
    }
}
