//! UNE PAGE ECRITE, ET CE QUI S'Y SUIT : ses lignes, ses colonnes et ses pages rejointes en paragraphes et en rangees.
use std::collections::BTreeSet;

/// Le debut d'un paragraphe, dans un texte qu'on lit.
pub(crate) const BORD: char = '\u{2}';
/// La ou s'ouvre et se ferme la rangee d'un tableau.
pub(crate) const RANGEE: char = '\u{3}';
pub(crate) const FIN_DE_RANGEE: char = '\u{4}';

/// Les mots apres lesquels une phrase ne s'arrete pas.
const LIANTS: [&str; 52] = [
    "le", "la", "les", "l'", "de", "du", "des", "d'", "à", "au", "aux", "en", "et", "ou", "par", "pour", "sur", "dans", "article", "articles", "art.", "que", "qui", "un", "une", "son",
    "sa", "ses", "ce", "cet", "cette", "ces", "est", "sont", "avec", "sans", "sous", "n°", "entre", "selon", "dont", "ne", "leur", "leurs",
    "pas", "l.", "r.", "d.", "dépassant", "soit", "mensuellement", "part",
];

/// Ceux par lesquels une phrase continue.
const SUITES: [&str; 4] = ["à", "et", "ou", "soit"];

/// CE QUI OUVRE L'ELEMENT D'UNE LISTE : un tiret, une puce, un numero (« 19° », « 2) », « b) »).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Marque {
    Tiret(char),
    Puce,
    Chiffre(char, u32),
    Lettre(char),
}

pub(crate) const TIRETS: [char; 4] = ['-', '–', '—', '―'];

impl Marque {
    pub(crate) fn du_mot(mot: &str) -> Option<Marque> {
        if let Some(tiret) = mot.chars().next().filter(|c| TIRETS.contains(c)) {
            return Some(Marque::Tiret(tiret));
        }
        let signe = mot.chars().next_back().filter(|c| ['°', ')'].contains(c))?;
        let rang = mot.strip_suffix(signe)?;
        let mut lettres = rang.chars();
        match (lettres.next()?, lettres.next()) {
            (c, None) if c.is_ascii_lowercase() && signe == ')' => Some(Marque::Lettre(c)),
            // « 1° », « 1) », et « 1°) ».
            _ => rang.trim_end_matches('°').parse().ok().map(|n| Marque::Chiffre(signe, n)),
        }
    }

    /// Ouvrent-elles deux elements d'une meme liste ?
    pub(crate) fn est_de_la_liste_de(self, autre: Marque) -> bool {
        match (self, autre) {
            (Marque::Chiffre(a, _), Marque::Chiffre(b, _)) => a == b,
            (Marque::Lettre(_), Marque::Lettre(_)) => true,
            _ => self == autre,
        }
    }

    /// L'element qui vient juste apres `avant`, ou qui en porte encore le numero (« 5° bis »).
    pub(crate) fn suit(self, avant: Marque) -> bool {
        match (avant, self) {
            (Marque::Chiffre(a, n), Marque::Chiffre(b, m)) => a == b && (m == n || Some(m) == n.checked_add(1)),
            (Marque::Lettre(a), Marque::Lettre(b)) => a == b || u32::from(b) == u32::from(a) + 1,
            _ => false,
        }
    }
}

fn appelle_une_suite(ligne: &str) -> bool {
    let ligne = ligne.trim_end();
    let elidee = ligne.strip_suffix(['’', '\'']).is_some_and(|avant| avant.ends_with(char::is_alphabetic));
    ligne.ends_with(',') || elidee || ligne.rsplit([' ', '’', '\'']).next().is_some_and(|m| LIANTS.contains(&m.to_lowercase().as_str()))
}

fn commence_une_ligne(l: &str) -> bool {
    let l = l.trim_start();
    let incise = l.strip_prefix('(').is_some_and(|l| l.starts_with(char::is_lowercase));
    !incise && l.starts_with(|c: char| c.is_uppercase() || c.is_ascii_digit() || matches!(c, '•' | '#' | '|' | '«' | '"' | '*' | '(')) || l.split_whitespace().next().and_then(Marque::du_mot).is_some()
}

/// Cette ligne ouvre-t-elle un element, un titre, une rangee : « 1° … », « 02 - … », « # … », « CCH-11 : … », « Article 154. … » ?
fn ouvre_un_element(l: &str) -> bool {
    let mut mots = l.split_whitespace();
    let premier = mots.next();
    let controle = |m: &str| m.split_once('-').is_some_and(|(c, n)| c.len() == 3 && c.chars().all(|c| c.is_ascii_uppercase()) && n.starts_with(|c: char| c.is_ascii_digit()));
    let suivant = mots.next();
    let un_article = premier == Some("Article") && suivant.is_some_and(|m| m.ends_with('.') && m.starts_with(|c: char| c.is_ascii_digit()));
    un_article || premier.is_some_and(|m| m.starts_with(['•', '#', '|', '*', '○']) || controle(m) || Marque::du_mot(m).is_some()) || suivant.is_some_and(|m| TIRETS.iter().any(|t| m.strip_prefix(*t) == Some("")))
}

/// Une ligne, ou une case, qui n'a que la marque de son element : la suite est sur la suivante.
fn n_a_qu_une_marque(l: &str) -> bool {
    match Marque::du_mot(l) {
        Some(Marque::Tiret(t)) => l.strip_prefix(t) == Some(""),
        marque => marque.is_some(),
    }
}

/// Une parenthese ou un guillemet que ce texte ouvre sans le fermer.
fn laisse_ouvert(l: &str) -> bool {
    l.rfind('«') > l.rfind('»') || l.rfind('(') > l.rfind(')')
}

/// Un mot de liaison, un guillemet qui s'ouvre, une parenthese ou une citation qui ne se ferme pas.
pub(crate) fn finit_au_milieu(dite: &str) -> bool {
    let citation_ouverte = laisse_ouvert(dite) && !dite.ends_with(['.', ';', ':', '!', '?']);
    citation_ouverte || dite.ends_with(['«', '“', '(']) || dite.ends_with(" \"") || appelle_une_suite(dite)
}

/// Une phrase sans majuscule ; une adresse, une lettre d'une formule en sont.
pub(crate) fn commence_au_milieu(dite: &str) -> bool {
    let mut mots = dite.split_whitespace();
    let premier = mots.next().filter(|m| m.trim_matches(|c: char| !c.is_alphanumeric()).starts_with(char::is_lowercase));
    premier.is_some_and(|m| m.len() > 1) && mots.next().is_some()
}

/// Une date que la fin de la ligne coupe : « 1er janvier », puis « 2026). ».
fn coupe_une_date(avant: &str, l: &str) -> bool {
    let chiffres = l.chars().take_while(char::is_ascii_digit).count();
    chiffres == 4 && avant.split_whitespace().next_back().is_some_and(|m| socle::mois::MOIS_ACCENTUE.contains(&m))
}

/// LE TEXTE D'UNE PAGE A L'AUTRE, sans le numero ni l'en-tete qui les separent.
fn sans_sauts_de_page(t: &str) -> Vec<&str> {
    let numero = |l: &str| l.split_once(" / ").is_some_and(|(n, sur)| [n, sur].iter().all(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit())));
    // Ce qu'un navigateur imprime en bas et en haut de chaque page : son adresse et le numero, le jour et l'heure.
    let imprime = |l: &str| {
        let mots: Vec<&str> = l.split_whitespace().collect();
        let [premier, second, ..] = mots[..] else { return false };
        let dernier = mots[mots.len() - 1];
        let chiffres = |m: &str, signe: char, n: usize| m.split(signe).count() == n && m.split(signe).all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()));
        premier.starts_with("https://") && chiffres(dernier, '/', 2) || chiffres(premier, '/', 3) && chiffres(second, ':', 2)
    };
    let pied = |l: &str| numero(l) || imprime(l) || l.starts_with("Exporté le : ") || l.starts_with("Identifiant juridique : ") || l.starts_with("Date de publication : ") || l.strip_prefix("Page ").and_then(|l| l.split_whitespace().next()).is_some_and(|n| n.contains('/'));
    let mut lignes: Vec<&str> = Vec::new();
    let (mut saute, mut en_tete) = (false, false);
    for l in t.lines() {
        let dite = l.trim_matches([' ', '\u{c}']);
        if pied(dite) {
            saute = true;
        } else if saute && dite.starts_with("--- p. ") {
            en_tete = true;
        } else if dite.is_empty() && saute {
            en_tete = false;
        } else if !en_tete {
            // La phrase qu'une page coupe continue sur la suivante.
            while saute && lignes.last().is_some_and(|l| l.trim().is_empty()) {
                lignes.pop();
            }
            if saute && lignes.last().is_none_or(|l| l.trim_end().ends_with(['.', ';', ':', '!', '?'])) {
                lignes.push("");
            }
            saute = false;
            lignes.push(l);
        }
    }
    lignes
}

/// LES TABLEAUX QU'UN FILET ENCADRE (« ------ ----- ») : ses tirets disent ou sont les colonnes. Une rangee tient sur une ligne, ou va
/// jusqu'a la ligne vide quand le tableau en a.
fn tableaux_a_filets(lignes: &[&str]) -> Vec<String> {
    let colonnes = |l: &str| {
        let mots: Vec<&str> = l.split_whitespace().collect();
        (mots.len() > 1 && mots.iter().all(|m| m.len() > 2 && m.chars().all(|c| c == '-'))).then(|| {
            let traits: Vec<char> = l.chars().collect();
            (0..traits.len()).filter(|n| traits[*n] == '-' && (*n == 0 || traits[*n - 1] != '-')).collect::<Vec<usize>>()
        })
    };
    let cases = |l: &str, debuts: &[usize]| {
        let lettres: Vec<char> = l.chars().collect();
        let fins = debuts.iter().skip(1).copied().chain([lettres.len()]);
        debuts.iter().zip(fins).map(|(d, f)| lettres.iter().take(f).skip(*d).collect::<String>().trim().to_string()).collect::<Vec<_>>()
    };
    let mut ecrites = Vec::new();
    let mut n = 0;
    while n < lignes.len() {
        let cadre = colonnes(lignes[n]).and_then(|debuts| Some((debuts, n + 1 + lignes[n + 1..].iter().position(|l| colonnes(l).is_some())?)));
        let Some((debuts, fin)) = cadre else {
            ecrites.push(lignes[n].to_string());
            n += 1;
            continue;
        };
        let dedans = &lignes[n + 1..fin];
        let a_vides = dedans.iter().any(|l| l.trim().is_empty());
        let rangees: Vec<&[&str]> = if a_vides { dedans.split(|l| l.trim().is_empty()).collect() } else { dedans.chunks(1).collect() };
        for r in rangees.into_iter().filter(|r| !r.is_empty()) {
            let par_ligne: Vec<Vec<String>> = r.iter().map(|l| cases(l, &debuts)).collect();
            let entieres: Vec<String> = (0..debuts.len()).map(|c| par_ligne.iter().map(|l| l[c].as_str()).filter(|m| !m.is_empty()).collect::<Vec<_>>().join(" ")).collect();
            // Une seule case remplie n'est pas une rangee : c'est un paragraphe.
            match entieres.iter().filter(|c| !c.is_empty()).collect::<Vec<_>>()[..] {
                [seule] => ecrites.extend([String::new(), seule.clone(), String::new()]),
                _ => ecrites.push(format!("| {} |", entieres.join(" | "))),
            }
        }
        // Un filet separe l'en-tete des rangees ; celui que suit une ligne vide ferme le tableau.
        n = if lignes.get(fin + 1).is_some_and(|l| !l.trim().is_empty()) { fin } else { fin + 1 };
    }
    ecrites
}

/// LES CASES D'UNE MISE EN COLONNES : ce qu'une case continue sur la ligne d'apres, sous elle, la rejoint.
fn colonnes_recollees(lignes: &[&str]) -> Vec<String> {
    struct Case {
        de: usize,
        a: usize,
        texte: String,
        /// La case qu'elle continue.
        chez: Option<(usize, usize)>,
    }
    let cases = |l: &str| {
        let mut out: Vec<Case> = Vec::new();
        let mut blancs = 3;
        for (n, c) in l.chars().enumerate() {
            if c == ' ' {
                blancs += 1;
                continue;
            }
            match out.last_mut().filter(|_| blancs < 3) {
                Some(case) => {
                    case.texte.extend(std::iter::repeat_n(' ', blancs));
                    case.texte.push(c);
                    case.a = n + 1;
                }
                None => out.push(Case { de: n, a: n + 1, texte: c.to_string(), chez: None }),
            }
            blancs = 0;
        }
        out
    };
    let mut lues: Vec<Vec<Case>> = lignes.iter().map(|l| if l.trim_start().starts_with('|') { Vec::new() } else { cases(l) }).collect();
    let mut recollees = BTreeSet::new();
    for n in 1..lues.len() {
        if lues[n - 1].len() < 2 || lues[n].first().is_none_or(|c| n_a_qu_une_marque(&c.texte)) {
            continue;
        }
        for k in 0..lues[n].len() {
            let (de, a, texte) = (lues[n][k].de, lues[n][k].a, lues[n][k].texte.clone());
            let dessus: Vec<usize> = (0..lues[n - 1].len()).filter(|c| lues[n - 1][*c].de < a && de < lues[n - 1][*c].a).collect();
            let [dessus] = dessus[..] else { continue };
            let chez = match lues[n - 1][dessus].chez {
                Some(chez) => chez,
                None => (n - 1, dessus),
            };
            let finie = lues[chez.0][chez.1].texte.ends_with(['.', ';', ':', '!', '?']);
            let un_mot = texte.split(' ').next().is_some_and(|m| m.chars().all(|c| c.is_alphabetic() || matches!(c, '\'' | '’' | '-' | ',')));
            if texte.starts_with(char::is_lowercase) && !finie && un_mot {
                lues[chez.0][chez.1].texte.extend([" ", &texte]);
                lues[n][k].chez = Some(chez);
                recollees.extend([chez.0, n]);
            }
        }
    }
    let ecrite = |n: usize| lues[n].iter().filter(|c| c.chez.is_none()).map(|c| c.texte.as_str()).collect::<Vec<_>>().join("   ");
    lignes.iter().enumerate().map(|(n, l)| if recollees.contains(&n) { ecrite(n) } else { l.to_string() }).enumerate().filter(|(n, l)| !l.is_empty() || !recollees.contains(n)).map(|(_, l)| l).collect()
}

/// LES LIGNES QU'UN PARAGRAPHE REMPLIT : le premier mot de la suivante n'y tenait plus, la phrase continue donc sur elle.
fn lignes_pleines(lignes: &[&str]) -> Vec<bool> {
    let long = |l: &str| l.trim_end().chars().count();
    let mut longueurs: Vec<usize> = lignes.iter().map(|l| long(l)).filter(|n| *n > 0).collect();
    longueurs.sort_unstable();
    let page = longueurs.get(longueurs.len() * 97 / 100).copied().filter(|n| *n <= 200);
    let premier_mot = |l: &str| l.split_whitespace().next().map(|m| m.chars().count());
    let pleine = |n: usize| {
        let suivant = lignes.get(n + 1).and_then(|l| premier_mot(l))?;
        Some(long(lignes[n]) + 1 + suivant >= page?)
    };
    (0..lignes.len()).map(|n| pleine(n) == Some(true)).collect()
}

/// Les lignes d'un tableau de donnees, une par rangee, meme quand une de ses cases a plusieurs lignes.
pub(crate) fn lignes_du_tableau(brut: &str) -> String {
    let mut dans_une_case = false;
    let mut t = String::with_capacity(brut.len() * 2);
    t.push(RANGEE);
    for c in brut.chars() {
        dans_une_case ^= c == '"';
        match c {
            '\n' if dans_une_case => t.push(' '),
            '\n' => t.extend([FIN_DE_RANGEE, '\n', RANGEE]),
            autre => t.push(autre),
        }
    }
    t.push(FIN_DE_RANGEE);
    t
}

/// Un texte dont un lien ne garde que ses mots.
pub(crate) fn sans_adresses(brut: &str) -> String {
    let mut morceaux = brut.split("](");
    let mut t: String = morceaux.next().into_iter().collect();
    for m in morceaux {
        match (t.rfind('['), m.split_once(')')) {
            (Some(crochet), Some((_, suite))) => {
                t.remove(crochet);
                t.push_str(suite);
            }
            _ => t.extend(["](", m]),
        }
    }
    t
}

/// Une page, sans ses programmes.
pub(crate) fn page_ecrite(brut: &str) -> String {
    let mut page = brut.to_string();
    for (ouvre, ferme) in [("<title", "</title>"), ("<script", "</script>"), ("<style", "</style>"), ("<!--", "-->")] {
        while let Some(debut) = page.find(ouvre) {
            let fin = match page[debut..].find(ferme) {
                Some(f) => debut + f + ferme.len(),
                None => page.len(),
            };
            page.replace_range(debut..fin, "");
        }
    }
    page
}

/// « § 2 - La prise en charge », jamais « § 2 de l'article ».
fn ouvre_un_paragraphe(l: &str) -> bool {
    let apres = l.strip_prefix('§').map(|l| l.trim_start().trim_start_matches(|c: char| c.is_ascii_digit()));
    apres.is_some_and(|l| l.trim_start_matches("er").trim_start().starts_with(TIRETS))
}

/// Les lignes d'un texte, chaque paragraphe a son bord.
pub(crate) fn paragraphes(t: &str) -> String {
    let mut s = String::with_capacity(t.len());
    let ecrites = tableaux_a_filets(&sans_sauts_de_page(t));
    let ecrites = colonnes_recollees(&ecrites.iter().map(String::as_str).collect::<Vec<_>>());
    let ecrites: Vec<&str> = ecrites.iter().map(String::as_str).collect();
    let pleines = lignes_pleines(&ecrites);
    let mut lignes = ecrites.iter().map(|l| l.trim_start().trim_start_matches('>')).enumerate().peekable();
    let mut colle = false;
    let mut avant = "";
    let mut derniere = "";
    // Entre deux guillemets, une ligne neuve continue la phrase.
    let mut entre_guillemets = false;
    while let Some((n, l)) = lignes.next() {
        let l = l.trim_start();
        // Une ligne pleine, que rien ne finit, continue sur la suivante, comme celle que suit un guillemet.
        let continue_la_ligne = n > 0
            && (pleines[n - 1] || l.starts_with(['"', '«', '“']) || laisse_ouvert(avant) && !ouvre_un_element(l) || avant.rfind('«') > avant.rfind('»'))
            && ![avant, l.trim_end()].iter().any(|l| l.contains("   "))
            && !avant.trim_end_matches(['"', '»', '”', ')', ' ']).ends_with(['.', ';', ':', '!', '?', '|'])
            && (!ouvre_un_element(l) || laisse_ouvert(avant))
            && !ouvre_un_paragraphe(l);
        // La puce d'un PDF s'ecrit « x » ou « o ».
        let puce = l.strip_prefix("x ").or(l.strip_prefix("o ")).filter(|l| l.starts_with(char::is_alphabetic));
        let l = match puce {
            Some(element) => {
                s.extend([BORD, '•', ' ']);
                element
            }
            None => l,
        };
        let rangee = l.starts_with('|');
        // Apres « : », une ligne neuve est le premier element, meme sans signe.
        if !colle && !n_a_qu_une_marque(derniere) && (l.is_empty() || avant.ends_with(':') || ouvre_un_paragraphe(l) || (!entre_guillemets && commence_une_ligne(l) && (avant.is_empty() || !appelle_une_suite(avant) && !coupe_une_date(avant, l) && !continue_la_ligne))) {
            s.push(BORD);
            entre_guillemets = false;
        }
        entre_guillemets = l.match_indices('"').fold(entre_guillemets, |_, (i, _)| l[i + 1..].starts_with(char::is_alphanumeric) && !l[..i].ends_with(char::is_alphanumeric));
        // Un mot a trait d'union coupe en fin de ligne se recolle.
        colle = l.trim_end().strip_suffix('-').is_some_and(|avant| avant.ends_with(char::is_alphabetic)) && lignes.peek().is_some_and(|(_, l)| l.trim_start().starts_with(char::is_alphabetic));
        let l = if colle { l.trim_end() } else { l };
        if rangee {
            s.push(RANGEE);
        }
        let mut cases = l.split("   ").filter(|c| !c.trim().is_empty()).peekable();
        while let Some(case) = cases.next() {
            s.push_str(case);
            // Une case d'un tableau est un paragraphe ; une phrase que sa colonne coupe n'y finit pas.
            if cases.peek().is_some() {
                let continue_la_phrase = cases.peek().and_then(|c| c.split_whitespace().next()).is_some_and(|m| SUITES.contains(&m));
                s.push(if continue_la_phrase || appelle_une_suite(case) || n_a_qu_une_marque(case.trim()) { ' ' } else { BORD });
            }
        }
        if rangee {
            s.push(FIN_DE_RANGEE);
        }
        avant = l.trim();
        derniere = if avant.is_empty() { derniere } else { avant };
        if !colle {
            s.push(' ');
        }
    }
    s
}

/// Un texte balise, sans ses balises : chaque element a son bord, chaque rangee la sienne ; une case qui en couvre d'autres les laisse vides.
pub(crate) fn sans_balises(t: &str) -> String {
    let s = t.lines().collect::<Vec<_>>().join(" ").replace("<sup>", "").replace("</sup>", "");
    let mut sans = String::with_capacity(s.len());
    // Les rangees que chaque colonne couvre encore, la colonne ou l'on est, et les cases que la derniere couvre a sa droite.
    let (mut couvertes, mut colonne, mut a_droite): (Vec<usize>, usize, usize) = (Vec::new(), 0, 0);
    for (i, morceau) in s.split('<').enumerate() {
        let Some((balise, texte)) = morceau.split_once('>').filter(|_| i > 0) else {
            sans.push_str(if i == 0 { morceau } else { "" });
            continue;
        };
        let ferme = balise.starts_with('/');
        let nom = balise.trim_start_matches('/').split([' ', '/']).next().map(str::to_lowercase);
        let case = !ferme && matches!(nom.as_deref(), Some("td" | "th"));
        if case || ferme && nom.as_deref() == Some("tr") {
            sans.extend(std::iter::repeat_n("| ", std::mem::take(&mut a_droite)));
            while let Some(n) = couvertes.get_mut(colonne).filter(|n| **n > 0) {
                *n -= 1;
                colonne += 1;
                sans.push_str("| ");
            }
        }
        if case {
            let couvre = |quoi: &str| match balise.split_once(quoi).and_then(|(_, n)| n.split('"').nth(1)?.parse::<usize>().ok()) {
                Some(n) => n.max(1),
                None => 1,
            };
            let (large, haute) = (couvre("colspan="), couvre("rowspan="));
            couvertes.resize(couvertes.len().max(colonne + large), 0);
            couvertes[colonne..colonne + large].fill(haute - 1);
            colonne += large;
            a_droite = large - 1;
        }
        match nom.as_deref() {
            Some("table") => couvertes.clear(),
            Some("tr") => {
                colonne = 0;
                if ferme {
                    sans.push('|');
                }
            }
            _ => {}
        }
        sans.push(match nom.as_deref() {
            Some("a" | "b" | "i" | "u" | "em" | "strong" | "span" | "font" | "sub" | "lien_art" | "abbr") => ' ',
            Some("tr") if ferme => FIN_DE_RANGEE,
            Some("tr") => RANGEE,
            Some("td" | "th") if !ferme => '|',
            _ => BORD,
        });
        sans.push_str(texte);
    }
    sans
}

/// Les signes qu'une page ecrit par leur nom ou leur numero.
pub(crate) fn sans_entites(s: &str) -> String {
    let mut morceaux = s.split('&');
    let mut t = String::with_capacity(s.len());
    t.extend(morceaux.next());
    for m in morceaux {
        let signe = m.split_once(';').and_then(|(nom, suite)| {
            let signe = match nom {
                "amp" => '&',
                "lt" => '<',
                "gt" => '>',
                "quot" => '"',
                "apos" => '\'',
                "nbsp" => '\u{a0}',
                numero => numero.strip_prefix('#').and_then(|n| n.parse().ok()).and_then(char::from_u32)?,
            };
            Some((signe, suite))
        });
        match signe {
            Some((signe, suite)) => {
                t.push(signe);
                t.push_str(suite);
            }
            None => t.extend(["&", m]),
        }
    }
    t
}
