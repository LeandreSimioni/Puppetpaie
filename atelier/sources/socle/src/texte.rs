//! Le texte : le blanc, les accents, la cle de recherche.

/// UNE PHRASE DITE AUX GENS : ce que le moteur compose pour qu'une personne le lise (la phrase que rend une route,
/// un avis). Elle se compose par `socle::phrase!` (comme `format!`), ou d'un texte fixe (`fixe`) ; un nombre y entre par l'ecriture de sa grandeur (`euros`, `virgule`, `par_milliers`…). Elle s'ecrit en
/// texte, telle quelle (serde, `Display`), et ne se rouvre pas : une phrase en cite une autre par `Display`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Phrase(String);

impl Phrase {
    /// Une phrase ecrite telle quelle dans le moteur.
    pub fn fixe(t: &'static str) -> Phrase {
        Phrase(t.to_string())
    }

    /// Une phrase composee : la porte de `socle::phrase!`, qui seule l'appelle (`format_args!`).
    #[doc(hidden)]
    pub fn de_format(a: std::fmt::Arguments<'_>) -> Phrase {
        Phrase(a.to_string())
    }

    /// Ne dit-elle rien (vide, ou des blancs seuls) ?
    pub fn est_vide(&self) -> bool {
        self.0.trim().is_empty()
    }

    /// LES PHRASES `phrases` MISES BOUT A BOUT, separees par `separateur` : une phrase en suit une autre sans se rouvrir.
    pub fn jointes(phrases: impl IntoIterator<Item = Phrase>, separateur: &str) -> Phrase {
        Phrase(phrases.into_iter().map(|p| p.0).collect::<Vec<_>>().join(separateur))
    }
}

impl std::fmt::Display for Phrase {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl serde::Serialize for Phrase {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.0)
    }
}

impl<'de> serde::Deserialize<'de> for Phrase {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Phrase, D::Error> {
        <String as serde::Deserialize>::deserialize(d).map(Phrase)
    }
}

/// Le blanc d'Unicode (`char::is_whitespace`), plus `\x1c` a `\x1f` : ce qu'on retire autour d'une valeur lue et ce qui
/// separe les mots.
pub fn blanc(c: char) -> bool {
    matches!(c, '\u{9}'..='\u{d}' | '\u{1c}'..='\u{20}' | '\u{85}' | '\u{a0}' | '\u{1680}' | '\u{2000}'..='\u{200a}' | '\u{2028}' | '\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}')
}

/// UNE PHRASE FINIE PAR SON POINT : celle d'un refus qu'un avertissement reprend avant de poursuivre (« … : {phrase}
/// Ses écritures restent hors du journal. »).
pub fn avec_son_point(phrase: &str) -> String {
    let p = phrase.trim_end();
    match p.ends_with(['.', '!', '?', '…']) {
        true => p.to_string(),
        false => format!("{}.", p),
    }
}

/// UNE SAISIE SANS SES BLANCS DE BORD, EN CAPITALES : la forme rangee d'un code que son texte ecrit en capitales (un code
/// pays ISO 3166, `pays::CodePays::rangee` ; un code INSEE de commune : 2A, 2B).
pub fn en_capitales(texte: &str) -> String {
    texte.trim_matches(blanc).to_uppercase()
}

/// Un chiffre decimal d'Unicode (`str.isdigit()` : la table `nfkd_ascii::CHIFFRES`).
pub fn est_chiffre(c: char) -> bool {
    dans_les_plages(crate::nfkd_ascii::CHIFFRES, c)
}

/// `c` est-il dans une des plages `[a, b]` de `table`, triee, ses plages disjointes ? La premiere plage qui ne finit pas
/// avant lui le contient, ou aucune.
pub fn dans_les_plages(table: &[(u32, u32)], c: char) -> bool {
    let n = c as u32;
    table.get(table.partition_point(|&(_, b)| b < n)).is_some_and(|&(a, _)| a <= n)
}

/// Le texte sans le blanc autour (`blanc`).
pub fn strip(s: &str) -> &str {
    s.trim_matches(blanc)
}

/// Les lettres accentuees du latin (Latin-1 et Latin etendu A) que
/// `unicodedata.normalize("NFD")` decompose en lettre de base + diacritique.
/// Pas de crate de normalisation : la table suffit aux noms de personnes.
const ACCENTS: [(&str, char); 38] = [
    ("àáâãäåāăą", 'a'),
    ("ÀÁÂÃÄÅĀĂĄ", 'A'),
    ("çćĉċč", 'c'),
    ("ÇĆĈĊČ", 'C'),
    ("ď", 'd'),
    ("Ď", 'D'),
    ("èéêëēĕėęě", 'e'),
    ("ÈÉÊËĒĔĖĘĚ", 'E'),
    ("ĝğġģ", 'g'),
    ("ĜĞĠĢ", 'G'),
    ("ĥ", 'h'),
    ("Ĥ", 'H'),
    ("ìíîïĩīĭį", 'i'),
    ("ÌÍÎÏĨĪĬĮİ", 'I'),
    ("ĵ", 'j'),
    ("Ĵ", 'J'),
    ("ķ", 'k'),
    ("Ķ", 'K'),
    ("ĺļľ", 'l'),
    ("ĹĻĽ", 'L'),
    ("ñńņň", 'n'),
    ("ÑŃŅŇ", 'N'),
    ("òóôõöōŏő", 'o'),
    ("ÒÓÔÕÖŌŎŐ", 'O'),
    ("ŕŗř", 'r'),
    ("ŔŖŘ", 'R'),
    ("śŝşš", 's'),
    ("ŚŜŞŠ", 'S'),
    ("ţť", 't'),
    ("ŢŤ", 'T'),
    ("ùúûüũūŭůűų", 'u'),
    ("ÙÚÛÜŨŪŬŮŰŲ", 'U'),
    ("ŵ", 'w'),
    ("Ŵ", 'W'),
    ("ŷÿý", 'y'),
    ("ŶŸÝ", 'Y'),
    ("źżž", 'z'),
    ("ŹŻŽ", 'Z'),
];

/// La lettre de base d'un caractere accentue (NFD sans les marques), ou lui-meme.
fn sans_diacritique(c: char) -> char {
    match ACCENTS.iter().find(|(lettres, _)| lettres.contains(c)) {
        Some((_, base)) => *base,
        None => c,
    }
}

/// Sans les accents (NFD, marques retirees). Les lettres
/// hors du latin courant sont gardees telles quelles.
pub fn sans_accent(s: &str) -> String {
    s.chars().filter(|c| !('\u{300}'..='\u{36f}').contains(c)).map(sans_diacritique).collect()
}

/// La cle de recherche : minuscules, sans accent, sans ponctuation, espaces simples.
pub fn cle_recherche(s: &str) -> String {
    let bas: String = sans_accent(s).chars().flat_map(char::to_lowercase).collect();
    let net: String = bas.chars().map(|c| if c.is_alphanumeric() { c } else { ' ' }).collect();
    net.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Le sigle : « Scène Ensemble » -> « SCENE ENSEMBLE » (NFKD, ASCII seul, majuscules).
pub fn sigle(s: &str) -> String {
    let ascii: String = sans_accent(s).chars().filter(char::is_ascii).collect();
    ascii.to_uppercase().split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Les lignes d'un texte, coupées à toute fin de ligne d'Unicode (le numéro qu'on affiche les compte ainsi) : `\n`,
/// `\r`, `\r\n`, et les séparateurs `\x0b`, `\x0c`, `\x1c`-`\x1e`, `\u{85}`, `\u{2028}`, `\u{2029}` ; une fin de ligne
/// finale ne fait pas de ligne vide. La seule copie du moteur (DSN, retours, DILA, garde avant commit).
pub fn lignes_du_texte(t: &str) -> Vec<&str> {
    let mut v = Vec::new();
    let mut debut = 0;
    let mut it = t.char_indices().peekable();
    while let Some((i, c)) = it.next() {
        if matches!(c, '\n' | '\r' | '\x0b' | '\x0c' | '\x1c' | '\x1d' | '\x1e' | '\u{85}' | '\u{2028}' | '\u{2029}') {
            v.push(&t[debut..i]);
            debut = i + c.len_utf8();
            if c == '\r' && it.peek().is_some_and(|&(_, d)| d == '\n') {
                it.next();
                debut += 1;
            }
        }
    }
    if debut < t.len() {
        v.push(&t[debut..]);
    }
    v
}

/// Des octets lus en Latin-1 (ISO 8859-1) : chaque octet est le caractere de meme code (la DSN, les retours).
pub fn texte_latin1(o: &[u8]) -> String {
    o.iter().map(|&b| b as char).collect()
}


/// LE CARACTERE D'UN OCTET DE WINDOWS-1252, comme le HTML le lit : un octet que la page n'attribue pas garde son code.
pub fn de_windows_1252(o: u8) -> char {
    const CP1252: [char; 32] = [
        '\u{20ac}', '\u{81}', '\u{201a}', '\u{192}', '\u{201e}', '\u{2026}', '\u{2020}', '\u{2021}', '\u{2c6}', '\u{2030}', '\u{160}',
        '\u{2039}', '\u{152}', '\u{8d}', '\u{17d}', '\u{8f}', '\u{90}', '\u{2018}', '\u{2019}', '\u{201c}', '\u{201d}', '\u{2022}',
        '\u{2013}', '\u{2014}', '\u{2dc}', '\u{2122}', '\u{161}', '\u{203a}', '\u{153}', '\u{9d}', '\u{17e}', '\u{178}',
    ];
    match o {
        0x80..=0x9f => CP1252[usize::from(o - 0x80)],
        _ => char::from(o),
    }
}

/// LES LETTRES D'UN TEXTE DEPOSE : de l'UTF-8, et chaque octet qui n'en est pas, de windows-1252 (la table des parametres du
/// BOSS).
pub fn lettres(octets: &[u8]) -> String {
    let mut t = String::with_capacity(octets.len());
    for morceau in octets.utf8_chunks() {
        t.push_str(morceau.valid());
        t.extend(morceau.invalid().iter().copied().map(de_windows_1252));
    }
    t
}

/// `unicodedata.normalize("NFKD", v).encode("ascii", "ignore").decode("ascii")`.
pub fn ascii_nfkd(v: &str) -> String {
    let mut ascii = String::new();
    for c in v.chars() {
        if c.is_ascii() {
            ascii.push(c);
            continue;
        }
        let cp = c as u32;
        // La plage du caractere (la table est triee, ses plages disjointes : la premiere qui ne finit pas avant lui, si elle
        // le contient). Hors de la table, le caractere n'a pas d'ASCII : il tombe (`encode("ascii", "ignore")`).
        let table = &crate::nfkd_ascii::TABLE;
        let (a, t, avance) = match table.get(table.partition_point(|(_, b, _, _)| *b < cp)) {
            Some(&(a, _, t, avance)) if a <= cp => (a, t, avance),
            _ => continue,
        };
        if avance {
            // Une plage qui avance (`a` a `b` vers `t`, `t+1`...) : le caractere de meme rang depuis le premier de `t`.
            let decale = t.chars().next().and_then(|base| char::from_u32(base as u32 + (cp - a)));
            ascii.push(match decale {
                Some(c) => c,
                None => ' ',
            });
        } else {
            ascii.push_str(t);
        }
    }
    ascii
}
/// La première lettre en capitale, le reste en minuscules.
pub fn capitaliser(t: &str) -> String {
    let mut c = t.chars();
    let tete: String = c.next().into_iter().flat_map(char::to_uppercase).collect();
    tete + &c.as_str().to_lowercase()
}

/// « de » devant `mot`, elide devant une voyelle : « de mars 2026 », « d'avril 2026 », « d'absence non rémunérée ».
pub fn de(mot: &str) -> String {
    let voyelle = mot.chars().next().is_some_and(|c| "aàâeéèêëiîïoôuùûyAÀÂEÉÈÊIÎOÔUÛY".contains(c));
    format!("{}{}", if voyelle { "d'" } else { "de " }, mot)
}

/// LE SALARIE TEL QUE L'ECRAN LE NOMME, partout ou le moteur parle de lui (refus, avis, listes, phrases d'un envoi) :
/// « NOM Prénom » comme la page le montre : le nom avec ses accents (`nom_affichage`, sinon `nom`) en capitales, puis le
/// prénom d'usage (`prenom_affichage`, sinon `prenom`). `None` si la fiche ne porte ni nom ni prénom.
pub fn salarie_nomme(nom: Option<&str>, nom_affichage: Option<&str>, prenom: Option<&str>, prenom_affichage: Option<&str>) -> Option<String> {
    fn l_un_ou_l_autre<'a>(usage: Option<&'a str>, etat_civil: Option<&'a str>) -> Option<&'a str> {
        [usage, etat_civil].into_iter().flatten().map(strip).find(|t| !t.is_empty())
    }
    let parts: Vec<String> = [l_un_ou_l_autre(nom_affichage, nom).map(str::to_uppercase), l_un_ou_l_autre(prenom_affichage, prenom).map(str::to_string)]
        .into_iter()
        .flatten()
        .collect();
    (!parts.is_empty()).then(|| parts.join(" "))
}

/// UN MONTANT TEL QU'ON LE LIT, et le seul endroit qui en écrit un (une phrase du moteur, une ligne d'écran, un
/// document imprimé) : « 1 234,50 € », au centime (`Montant::au_centime`), la virgule décimale, les milliers et l'euro
/// séparés par une espace insécable (le montant ne se coupe pas en fin de ligne ; U+00A0, que toute police d'un PDF
/// porte). Un fichier déclaré (DSN, bordereau, format d'un organisme) écrit ses montants dans la forme que sa norme impose.
pub fn euros<E: EnEuros>(x: E) -> String {
    // Le signe est celui du montant au centime : ce qui s'arrondit a zero n'en a plus.
    let c = au_centime(x.decimal_ecrit(scelle::JETON));
    format!("{}\u{a0}€", aux_centimes(c.is_sign_negative(), c.abs(), '\u{a0}'))
}

/// UN MONTANT TEL QUE LE BULLETIN ET LES DOCUMENTS DU CONTRAT L'IMPRIMENT, dans leurs colonnes et leurs marqueurs :
/// « 1 234,50 », au centime (`Montant::au_centime`), la virgule décimale, les milliers séparés par une espace ordinaire,
/// sans « € » ; le signe est celui de l'original (`-0,00` pour un retrait qui s'arrondit à zéro).
pub fn chiffres_en_euros<E: EnEuros>(x: E) -> String {
    chiffres(x.decimal_ecrit(scelle::JETON))
}

/// LE TAUX D'UNE LIGNE DE PAIE TEL QU'ON LE LIT, et le seul endroit qui en écrit un (le bulletin, le contrat, l'avenant,
/// les phrases d'une carte) : le montant d'une unité tel qu'il est appliqué, « 13,7903 € » (C. trav. R. 3243-1, 5° : « le
/// ou les taux appliqués », `atelier/reference/sources/code-du-travail/xml/R3243-1.xml`). Deux décimales au moins
/// (« 13,79 € », jamais « 13,7900 € ») ; au plus quatre, le dix-millième où « Viser » le cherche
/// (`MontantUnitaire::a_quatre_decimales`) : un taux qu'une division donne (une indemnité sur ses jours) n'a pas de fin.
/// Les milliers et l'euro séparés par une espace insécable, comme `euros`.
pub fn euros_du_taux(u: impl EnEuros) -> String {
    format!("{}\u{a0}€", taux_ecrit(u, '\u{a0}'))
}

/// LE TAUX D'UNE LIGNE DE PAIE DANS UNE COLONNE DU BULLETIN OU UN MARQUEUR DES DOCUMENTS DU CONTRAT : écrit comme
/// `euros_du_taux`, sans « € », les milliers séparés par une espace ordinaire, comme `chiffres_en_euros` (« 13,7903 »).
pub fn chiffres_du_taux(u: impl EnEuros) -> String {
    taux_ecrit(u, ' ')
}

/// L'écriture de `euros_du_taux` et de `chiffres_du_taux` : au dix-millième au plus, sans zéro inutile au-delà du
/// centième, le signe de ce qui s'écrit.
fn taux_ecrit(u: impl EnEuros, separateur: char) -> String {
    let mut d = u.decimal_ecrit(scelle::JETON).round_dp(4).normalize();
    if d.scale() < 2 {
        d.rescale(2);
    }
    aux_centimes(d.is_sign_negative() && !d.is_zero(), d.abs(), separateur)
}

/// DES HEURES DANS UNE COLONNE DE MONTANTS DU BULLETIN (la base d'une ligne de cotisation qui compte des heures), écrites
/// comme `chiffres_en_euros` : « 1 234,50 », au centième, sans unité.
pub fn chiffres_d_heures(h: crate::grandeurs::Heures) -> String {
    chiffres(crate::grandeurs::decimal(h))
}

/// UN TAUX DANS UNE COLONNE DE MONTANTS D'UN BULLETIN (le taux personnalisé du prélèvement à la source), écrit comme
/// `chiffres_en_euros` : « 7,50 », au centième, sans « % ».
pub fn chiffres_de_taux(t: crate::grandeurs::Taux) -> String {
    chiffres(crate::grandeurs::decimal(t))
}

/// UN TAUX TEL QUE LE BULLETIN L'IMPRIME dans sa colonne de taux : trois décimales écrites, la moitié au pair (aucun
/// texte déposé ne dit l'arrondi d'un taux imprimé), la virgule décimale, le signe de l'original (« 9,100 », « -0,500 »).
pub fn taux_au_millieme(t: crate::grandeurs::Taux) -> String {
    let x = crate::grandeurs::decimal(t);
    let mut r = x.abs().round_dp_with_strategy(3, rust_decimal::RoundingStrategy::MidpointNearestEven);
    r.rescale(3);
    format!("{}{}", if x.is_sign_negative() { "-" } else { "" }, r.to_string().replace('.', ","))
}

/// L'écriture de `chiffres_en_euros` et de `chiffres_d_heures` : au centième, le signe de l'original, les milliers
/// séparés par une espace ordinaire.
fn chiffres(d: rust_decimal::Decimal) -> String {
    aux_centimes(d.is_sign_negative(), au_centime(d.abs()), ' ')
}

/// Le decimal `d` au centime, par l'arrondi d'un montant (`Montant::au_centime`), ses deux decimales ecrites.
fn au_centime(d: rust_decimal::Decimal) -> rust_decimal::Decimal {
    crate::grandeurs::decimal(crate::grandeurs::du_decimal::<crate::grandeurs::Montant>(d).au_centime())
}

/// Les chiffres d'un montant au centime `c` (ou d'un taux, `taux_ecrit` : ses decimales telles qu'elles sont ecrites),
/// positif, precedes de « - » si `negatif`, les milliers separes par `separateur`, la virgule decimale : l'ecriture de
/// `euros`, de `chiffres_en_euros` et des taux.
fn aux_centimes(negatif: bool, c: rust_decimal::Decimal, separateur: char) -> String {
    let t = c.to_string();
    let (entier, centimes) = match t.split_once('.') {
        Some(e_c) => e_c,
        None => (t.as_str(), "00"),
    };
    format!("{}{},{}", if negatif { "-" } else { "" }, milliers(entier, separateur), centimes)
}

/// CE QUI SE DIT EN EUROS (`euros`, `chiffres_en_euros`) : un montant, ou un montant unitaire (le SMIC horaire, le
/// plafond horaire, le taux d'un cachet), et rien d'autre ; scelle (`scelle::EnEuros` ne se nomme pas dehors).
pub trait EnEuros: scelle::EnEuros {}

mod scelle {
    /// Le jeton de `decimal_ecrit` : il ne se fabrique qu'ici (`JETON`), et la methode ne s'appelle pas hors de ce
    /// module, meme par un generique qui prend `EnEuros`.
    pub struct Jeton(());

    pub(super) const JETON: Jeton = Jeton(());

    /// Son decimal, que seuls `euros` et `chiffres_en_euros` ecrivent.
    pub trait EnEuros {
        fn decimal_ecrit(self, jeton: Jeton) -> rust_decimal::Decimal;
    }

    impl EnEuros for crate::grandeurs::Montant {
        fn decimal_ecrit(self, _: Jeton) -> rust_decimal::Decimal {
            crate::grandeurs::decimal(self)
        }
    }

    impl<B: crate::grandeurs::Grandeur> EnEuros for crate::grandeurs::Par<crate::grandeurs::Montant, B> {
        fn decimal_ecrit(self, _: Jeton) -> rust_decimal::Decimal {
            crate::grandeurs::decimal(self)
        }
    }

    impl EnEuros for crate::grandeurs::MontantUnitaire {
        fn decimal_ecrit(self, _: Jeton) -> rust_decimal::Decimal {
            crate::grandeurs::decimal(self)
        }
    }
}

impl EnEuros for crate::grandeurs::Montant {}
impl<B: crate::grandeurs::Grandeur> EnEuros for crate::grandeurs::Par<crate::grandeurs::Montant, B> {}
impl EnEuros for crate::grandeurs::MontantUnitaire {}

/// UN POURCENTAGE TEL QU'ON LE LIT, et le seul endroit qui en écrit un dans une phrase : « 1,50 % », à deux décimales (la
/// moitié au pair), la virgule décimale.
pub fn pourcent(t: crate::grandeurs::Taux) -> String {
    let mut t = crate::grandeurs::decimal(t).round_dp(2);
    t.rescale(2);
    format!("{} %", t.to_string().replace('.', ","))
}

/// Des chiffres, les milliers separes par `separateur` (« 1 500 »).
fn milliers(entier: &str, separateur: char) -> String {
    let mut dit = String::new();
    for (i, c) in entier.chars().enumerate() {
        if i > 0 && (entier.len() - i) % 3 == 0 {
            dit.push(separateur);
        }
        dit.push(c);
    }
    dit
}

/// UNE GRANDEUR TELLE QU'ON LA LIT dans une phrase (des heures, des jours, un effectif, un taux) : la virgule décimale,
/// sans zéro inutile (« 151,67 », « 8 », « 2,5 »).
pub fn virgule<G: crate::grandeurs::Grandeur>(g: G) -> String {
    nombre_dit(crate::grandeurs::decimal(g))
}

/// DES HEURES DITES dans une phrase, au centieme, la moitie au pair (`Heures::a_deux_decimales`), sans zero inutile :
/// « 151,67 h », « 11 h ».
pub fn heures(h: crate::grandeurs::Heures) -> String {
    format!("{} h", virgule(h.a_deux_decimales()))
}

/// UNE QUANTITE SE DIT AU PLURIEL dès deux (« 1,5 journée », « 2 cachets »).
pub fn au_pluriel<G: crate::grandeurs::Grandeur>(g: G) -> bool {
    crate::grandeurs::decimal(g) >= rust_decimal::Decimal::TWO
}

/// UN NOMBRE TEL QU'ON LE LIT dans une phrase, et le seul endroit qui l'écrit ainsi : la virgule décimale, sans zéro
/// inutile (« 151,67 », « 8 », « 2,5 »).
pub(crate) fn nombre_dit(x: rust_decimal::Decimal) -> String {
    x.normalize().to_string().replace('.', ",")
}

/// UN NOMBRE DANS LA CASE D'UNE FICHE, tel que la route le rend et que la personne le retape (`grandeurs::lu::tapee`) :
/// exact (rien ne s'arrondit : la case enregistrée sans rien changer ne change pas), la virgule décimale, les milliers
/// séparés par une espace fine insécable, comme la carte les écrit (« fr-FR » du navigateur, `enEuros` de
/// `logiciel/interface/js/avance.js`), `decimales` décimales au moins (un montant, un taux : « 29 848,68 », « 1,50 » ;
/// des jours : « 17,5 »).
pub fn dans_sa_case(x: rust_decimal::Decimal, decimales: u32) -> String {
    let mut d = x.normalize();
    if d.scale() < decimales {
        d.rescale(decimales);
    }
    let t = d.abs().to_string();
    let signe = if d.is_sign_negative() && !d.is_zero() { "-" } else { "" };
    match t.split_once('.') {
        Some((entier, fraction)) => format!("{}{},{}", signe, milliers(entier, '\u{202f}'), fraction),
        None => format!("{}{}", signe, milliers(&t, '\u{202f}')),
    }
}

/// UNE GRANDEUR TELLE QU'ELLE S'ECRIT, LA VIRGULE DECIMALE, son échelle gardée (`ecrit::texte` : « 12,50 », « 1,5 ») :
/// un taux, un abattement cité dans une phrase, la case d'un état ou d'un CSV à la française.
pub fn a_virgule<G: crate::grandeurs::Grandeur>(g: G) -> String {
    crate::grandeurs::ecrit::texte::dit(g).replace('.', ",")
}

/// UNE GRANDEUR DITE ENVIRON, à l'unité (« 21 081 »), comme `par_milliers`.
pub fn a_l_unite<G: crate::grandeurs::Grandeur>(g: G) -> String {
    par_milliers(crate::grandeurs::arrondie(g, |d| d.round_dp_with_strategy(0, rust_decimal::RoundingStrategy::MidpointAwayFromZero)))
}

/// UNE GRANDEUR CITÉE PAR UNE PHRASE (« 1 234,5 », « 15,5 ») : au centième, la moitié loin de zéro, sans zéro inutile, les
/// milliers séparés par une espace insécable, la virgule décimale. Son arrondi est celui d'un affichage.
pub fn par_milliers<G: crate::grandeurs::Grandeur>(g: G) -> String {
    let s = crate::grandeurs::decimal(g).round_dp_with_strategy(2, rust_decimal::RoundingStrategy::MidpointAwayFromZero).normalize().to_string();
    let (signe, s) = match s.strip_prefix('-') {
        Some(r) => ("-", r),
        None => ("", s.as_str()),
    };
    match s.split_once('.') {
        Some((e, f)) => format!("{}{},{}", signe, milliers(e, '\u{a0}'), f),
        None => format!("{}{}", signe, milliers(s, '\u{a0}')),
    }
}

/// La premiere lettre en capitale, le reste tel quel (« Janvier 2026 »).
pub fn majuscule(t: &str) -> String {
    let mut c = t.chars();
    c.next().into_iter().flat_map(char::to_uppercase).chain(c).collect()
}

/// UN COMPTE DIT DANS UNE PHRASE (« 3 », « 1 200 ») : les milliers séparés par une espace insécable, comme
/// `par_milliers`.
pub fn compte(n: usize) -> String {
    milliers(&n.to_string(), '\u{a0}')
}


/// Le même, les milliers séparés par une espace insécable, dans une phrase qui cite une valeur d'un fichier (« 1 500 »,
/// « 12,5 ») : `forme::Court::dit`.
pub(crate) fn nombre_dit_par_milliers(x: rust_decimal::Decimal) -> String {
    let t = nombre_dit(x);
    let (signe, t) = match t.strip_prefix('-') {
        Some(r) => ("-", r),
        None => ("", t.as_str()),
    };
    let (entier, decimales) = match t.split_once(',') {
        Some((e, d)) => (e, format!(",{}", d)),
        None => (t, String::new()),
    };
    format!("{}{}{}", signe, milliers(entier, '\u{a0}'), decimales)
}

/// UN ENTIER ECRIT DANS UN TEXTE, que le petit langage d'un modele reecrit (`str.format` : le code salarie du compte
/// individuel « 421{code:03} », `documents::plan_comptable`) : son signe et ses chiffres, lus une fois, et ses
/// ecritures (en base dix, seize, huit ou deux ; le caractere qu'il code). Il ne s'ouvre pas en nombre.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EntierEcrit(i64);

impl EntierEcrit {
    /// Zero.
    pub const ZERO: EntierEcrit = EntierEcrit(0);
    /// Un.
    pub const UN: EntierEcrit = EntierEcrit(1);

    /// L'entier que `t` ecrit : le signe, les chiffres, un tiret bas entre deux chiffres ; `None` pour un texte qui n'est
    /// pas un entier (il se lit alors en texte). Un entier trop grand se refuse, par la raison de sa lecture.
    pub fn lu(t: &str) -> Result<Option<EntierEcrit>, std::num::ParseIntError> {
        let (neg, reste) = if let Some(r) = t.strip_prefix('-') {
            (true, r)
        } else if let Some(r) = t.strip_prefix('+') {
            (false, r)
        } else {
            (false, t)
        };
        let bords_sans_tiret = reste.chars().next().is_some_and(|c| c != '_') && reste.chars().last().is_some_and(|c| c != '_');
        if !bords_sans_tiret || reste.contains("__") {
            return Ok(None);
        }
        let chiffres: String = reste.chars().filter(|c| *c != '_').collect();
        if !chiffres.chars().all(|c| c.is_ascii_digit()) {
            return Ok(None);
        }
        chiffres.parse::<i64>().map(|n| Some(EntierEcrit(if neg { -n } else { n })))
    }

    /// Est-il negatif ?
    pub fn negatif(self) -> bool {
        self.0 < 0
    }

    /// Sa valeur absolue, ecrite en base `base` : `'x'` (seize, minuscules), `'X'` (seize, capitales), `'o'` (huit),
    /// `'b'` (deux) ; toute autre, en base dix.
    pub fn absolu_en(self, base: char) -> String {
        let valeur = self.0.unsigned_abs();
        match base {
            'x' => format!("{:x}", valeur),
            'X' => format!("{:X}", valeur),
            'o' => format!("{:o}", valeur),
            'b' => format!("{:b}", valeur),
            _ => valeur.to_string(),
        }
    }

    /// Le caractere qu'il code (`%c`), s'il en code un.
    pub fn caractere(self) -> Option<char> {
        u32::try_from(self.0).ok().and_then(char::from_u32)
    }
}

/// Ecrit en base dix, signe compris.
impl std::fmt::Display for EntierEcrit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(&self.0, f)
    }
}


/// Les jetons d'un texte pour comparer : minuscules, sans accents, apostrophe typographique lue droite, tiret lu
/// comme un espace, deux-points colle retire (un « : » isole reste un jeton).
pub fn jetons(texte: &str) -> Vec<String> {
    let t = texte.replace(['\u{2019}', '\u{2018}'], "'");
    ascii_nfkd(&t)
        .to_lowercase()
        .replace('-', " ")
        .split_whitespace()
        .filter_map(|m| {
            let m = if m == ":" { m } else { m.trim_end_matches(':') };
            (!m.is_empty()).then(|| m.to_string())
        })
        .collect()
}

/// Des mots qu'une phrase lue par une personne n'écrit jamais sans leurs accents.
const MOTS_A_ACCENTS: [&str; 30] = [
    "deja", "apres", "etre", "etait", "ete", "meme", "annee", "duree", "periode", "numero", "arret", "conge", "conges", "salarie", "salaries",
    "declaree", "deposee", "enregistree", "validee", "ecrite", "premiere", "derniere", "etablissement", "indemnite", "metier", "bareme",
    "declaration", "cle", "donnee", "donnees",
];

/// UN TEXTE NOMME A LA MAIN : « L. 1234-5 », « L1234-5 », « art. », « BOSS », « § », « CCH-12 »... Ce qu'une main ecrirait la
/// ne serait relie a rien, et ne sonnerait pas le jour ou le texte change.
pub const fn nomme_un_texte(dit: &str) -> bool {
    let b = dit.as_bytes();
    article_de_code(b) || porte(b, b" art. ") || porte(b, b"(art. ") || article_numerote(b) || porte(b, b"BOSS") || porte(b, b"BOFiP") || porte(b, b"CCH") || porte(b, b"CCN") || porte(b, b"ANI ") || porte(b, b"Cass.") || porte(b, "§".as_bytes()) || porte(b, b"ode du travail") || porte(b, b"CSS") || porte(b, b"CGI") || porte(b, b"ahier technique")
}

/// Un article d'un code, nomme dans une phrase deja composee : la valeur qu'elle a prise en porte un.
pub const fn nomme_un_article(dit: &str) -> bool {
    article_de_code(dit.as_bytes())
}

/// Un article d'un code : une lettre L, R ou D qui n'est pas dans un mot, puis « . » ou au moins trois chiffres.
const fn article_de_code(b: &[u8]) -> bool {
    let mut i = 0;
    while i + 3 < b.len() {
        let seule = i == 0 || !(b[i - 1].is_ascii_alphanumeric() || b[i - 1] >= 0x80);
        if seule && matches!(b[i], b'L' | b'R' | b'D') {
            let mut j = i + 1;
            while j < b.len() && matches!(b[j], b'.' | b' ') {
                j += 1;
            }
            if j + 2 < b.len() && b[j].is_ascii_digit() && b[j + 1].is_ascii_digit() && b[j + 2].is_ascii_digit() {
                return true;
            }
        }
        i += 1;
    }
    false
}

/// « article » suivi de son numero, ou de la valeur qui le donnera (`{}`).
const fn article_numerote(b: &[u8]) -> bool {
    let mot = b"article ";
    let mut i = 0;
    while i + mot.len() < b.len() {
        let mut j = 0;
        while j < mot.len() && b[i + j] == mot[j] {
            j += 1;
        }
        if j == mot.len() && (b[i + j].is_ascii_digit() || b[i + j].is_ascii_uppercase() || b[i + j] == b'{') {
            return true;
        }
        i += 1;
    }
    false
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

/// CE QUI SE DIT AUX GENS (`refus!`, `phrase!`), juge a la compilation : a ses accents, ne nomme aucun texte a la main, et
/// tout endroit qu'il nomme y mene. Un texte se lie, avec ses mots et sa page (`Echec::selon`, un avis).
pub const fn exiger_une_phrase(dit: &str) {
    exiger_les_accents(dit);
    assert!(!nomme_un_texte(dit), "Une phrase ne nomme pas un texte, elle le lie : `Echec::selon`, ou un avis.");
    exiger_des_nombres_pris_a_leur_regle(dit);
    exiger_un_lien(dit);
}

/// UN NOMBRE DU DEHORS NE S'ECRIT PAS DANS UNE PHRASE : une duree, un montant, un taux, une distance, un nombre de salaries
/// se prend (`{}`) a la regle qui le porte avec son texte, ou se lit dans le texte que la phrase ouvre.
pub const fn exiger_des_nombres_pris_a_leur_regle(dit: &str) {
    assert!(!dit_une_mesure(dit), "Une phrase n'écrit pas un nombre et son unité : elle le prend à la règle qui le porte avec son texte.");
}

/// Un nombre, en chiffres ou en lettres, y est-il suivi de son unite (« 30 % », « cinq jours », « 9 mois ») ? « un » et
/// « une » sont des articles.
const fn dit_une_mesure(dit: &str) -> bool {
    const UNITES: [&str; 17] = ["%", "€", "EUR", "Smic", "SMIC", "trimestre", "euro", "jour", "mois", "an", "année", "heure", "semaine", "minute", "salarié", "kilomètre", "km"];
    let t = dit.as_bytes();
    let mut i = 1;
    while i < t.len() {
        let mut u = 0;
        while u < UNITES.len() {
            let unite = UNITES[u].as_bytes();
            if commence_par(t, i, unite) && finit_un_mot(t, i + unite.len()) && suit_un_nombre(t, i) {
                return true;
            }
            u += 1;
        }
        i += 1;
    }
    false
}

/// `mot` commence-t-il a l'octet `i` de `t` ?
const fn commence_par(t: &[u8], i: usize, mot: &[u8]) -> bool {
    let mut j = 0;
    while j < mot.len() {
        if i + j >= t.len() || t[i + j] != mot[j] {
            return false;
        }
        j += 1;
    }
    true
}

/// Le mot finit-il a l'octet `i`, ou apres la marque de son pluriel ?
const fn finit_un_mot(t: &[u8], i: usize) -> bool {
    const fn lettre(t: &[u8], i: usize) -> bool {
        // 0xC3 ouvre une lettre accentuee.
        i < t.len() && (t[i].is_ascii_alphabetic() || t[i] == 0xC3)
    }
    !lettre(t, i) || (t[i] == b's' && !lettre(t, i + 1))
}

/// Le mot qui precede l'octet `i`, un blanc entre eux, est-il un nombre ?
const fn suit_un_nombre(t: &[u8], i: usize) -> bool {
    const NOMBRES: [&str; 24] = [
        "deux", "trois", "quatre", "cinq", "six", "sept", "huit", "neuf", "dix", "onze", "douze", "treize", "quatorze", "quinze", "seize", "vingt", "vingts", "trente",
        "quarante", "cinquante", "soixante", "cent", "cents", "mille",
    ];
    let blancs: [&[u8]; 3] = [b" ", "\u{a0}".as_bytes(), "\u{202f}".as_bytes()];
    let (mut b, mut fin) = (0, i);
    while b < blancs.len() {
        if i >= blancs[b].len() && commence_par(t, i - blancs[b].len(), blancs[b]) {
            fin = i - blancs[b].len();
        }
        b += 1;
    }
    let mut debut = fin;
    while debut > 0 && t[debut - 1].is_ascii_alphanumeric() {
        debut -= 1;
    }
    if debut == fin {
        return false;
    }
    if t[debut].is_ascii_digit() {
        return true;
    }
    // « vingt et un ».
    if est_le_mot(t, debut, fin, "un") || est_le_mot(t, debut, fin, "une") {
        return debut >= 4 && commence_par(t, debut - 4, b" et ") && suit_un_nombre(t, debut - 3);
    }
    let mut n = 0;
    while n < NOMBRES.len() {
        if est_le_mot(t, debut, fin, NOMBRES[n]) && fin < i {
            return true;
        }
        n += 1;
    }
    // « les douze derniers mois », « les cinq premiers jours ».
    fin < i && (est_le_mot(t, debut, fin, "derniers") || est_le_mot(t, debut, fin, "premiers")) && suit_un_nombre(t, debut)
}

/// Le mot de l'octet `debut` a l'octet `fin` est-il `mot`, capitales comprises (« Cinq jours ») ?
const fn est_le_mot(t: &[u8], debut: usize, fin: usize, mot: &str) -> bool {
    let mot = mot.as_bytes();
    if fin - debut != mot.len() {
        return false;
    }
    let mut j = 0;
    while j < mot.len() {
        if t[debut + j].to_ascii_lowercase() != mot[j] {
            return false;
        }
        j += 1;
    }
    true
}

/// La fiche de l'employeur, dans une phrase : la page en fait un lien (`droit::page`).
pub const FICHE_EMPLOYEUR: &str = "fiche Employeur";

/// UN ENDROIT DU LOGICIEL QU'UNE PHRASE NOMME EST UN LIEN : elle l'ecrit par son nom (`droit::page!`), ou « la fiche
/// Employeur », et rien d'autre ne s'ouvrirait d'un clic.
pub const fn exiger_un_lien(dit: &str) {
    let b = dit.as_bytes();
    assert!(!porte(b, b"fiche de l'employeur"), "Cette fiche s'appelle « fiche Employeur » : c'est ce nom qui est un lien.");
    assert!(!porte(b, b"Configuration >") && !porte(b, b"dans l'import,"), "Une page se nomme par `droit::page!` : c'est ce nom qui est un lien.");
}

/// CE QUE DIT UNE PHRASE SANS CASE A PART (un avis, un `refus!`) de la fiche d'un salarie : ou elle s'ouvre, entre
/// parentheses (`droit::page!(Salaries)`). Un refus qui porte sa case (`CaseARemplir`) y mene deja.
pub const fn exiger_ou_est_la_fiche(dit: &str) {
    let b = dit.as_bytes();
    assert!(!porte(b, b"sa fiche") || porte(b, b"sa fiche ({})"), "« sa fiche » dit où elle s'ouvre, entre parenthèses : `droit::page!(Salaries)`.");
    assert!(!porte(b, "fiche du salarié".as_bytes()) || porte(b, "fiche du salarié ({})".as_bytes()), "« la fiche du salarié » dit où elle s'ouvre, entre parenthèses : `droit::page!(Salaries)`.");
}

/// UNE PHRASE QUI S'AFFICHE A SES ACCENTS. Ce qui est entre accolades ou entre accents graves est un nom du code, et ne se
/// juge pas.
const fn exiger_les_accents(dit: &str) {
    const fn du_mot(o: u8) -> bool {
        o.is_ascii_alphanumeric() || o == b'_' || o == b'-' || o == b'.' || o == b'/' || o >= 128
    }
    let t = dit.as_bytes();
    let (mut i, mut accolade, mut code) = (0, false, false);
    while i < t.len() {
        match t[i] {
            b'{' => accolade = true,
            b'}' => accolade = false,
            b'`' => code = !code,
            _ => {}
        }
        let debut = i;
        while i < t.len() && du_mot(t[i]) {
            i += 1;
        }
        let mut long = i - debut;
        while long > 0 && t[debut + long - 1] == b'.' {
            long -= 1;
        }
        let mut m = 0;
        while !accolade && !code && long > 0 && m < MOTS_A_ACCENTS.len() {
            let mot = MOTS_A_ACCENTS[m].as_bytes();
            let mut k = 0;
            while k < long && long == mot.len() && t[debut + k].to_ascii_lowercase() == mot[k] {
                k += 1;
            }
            assert!(k < long, "Une phrase qui s'affiche s'écrit avec ses accents.");
            m += 1;
        }
        if i == debut {
            i += 1;
        }
    }
}
