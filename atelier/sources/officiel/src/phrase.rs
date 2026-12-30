//! UN TEXTE OFFICIEL LU, ET LA PHRASE ENTIERE QU'ON Y PREND.
use std::collections::BTreeSet;

use socle::echec::R;
use socle::refus;

/// Le debut d'un paragraphe, dans un texte qu'on lit.
const BORD: char = '\u{2}';
/// La ou s'ouvre et se ferme la rangee d'un tableau.
const RANGEE: char = '\u{3}';
const FIN_DE_RANGEE: char = '\u{4}';

/// Les mots apres lesquels une phrase ne s'arrete pas.
const LIANTS: [&str; 48] = [
    "le", "la", "les", "l'", "de", "du", "des", "d'", "à", "au", "aux", "en", "et", "ou", "par", "pour", "sur", "dans", "article", "articles", "art.", "que", "qui", "un", "une", "son",
    "sa", "ses", "ce", "cet", "cette", "ces", "est", "sont", "avec", "sans", "sous", "n°", "entre", "selon", "dont", "ne", "leur", "leurs",
    "pas", "l.", "r.", "d.",
];

const ABREGES: [&str; 14] = ["art", "al", "cf", "ex", "p", "mme", "mm", "etc", "env", "réf", "tél", "max", "min", "n"];

/// Un passage d'un texte : ou il commence, ou il finit.
type Passage = (usize, usize);

/// UN TEXTE LU : ses mots, sans casse ni mise en page, et la ou chacune de ses phrases commence.
pub struct Texte {
    mots: String,
    /// Chaque lettre telle que le texte l'ecrit, et sa place dans `mots`.
    lettres: Vec<(usize, char)>,
    /// La place ou commence un paragraphe, une ligne de liste, une case.
    bords: BTreeSet<usize>,
    /// Ceux qu'une puce ouvre.
    puces: BTreeSet<usize>,
    /// Les rangees de ses tableaux.
    rangees: Vec<Passage>,
    /// Un fichier de donnees, ses balises comprises.
    balises: Option<String>,
}

fn appelle_une_suite(ligne: &str) -> bool {
    let ligne = ligne.trim_end();
    let elidee = ligne.strip_suffix(['’', '\'']).is_some_and(|avant| avant.ends_with(char::is_alphabetic));
    ligne.ends_with(',') || elidee || ligne.rsplit([' ', '’', '\'']).next().is_some_and(|m| LIANTS.contains(&m.to_lowercase().as_str()))
}

fn commence_une_ligne(l: &str) -> bool {
    let l = l.trim_start();
    l.starts_with(|c: char| c.is_uppercase() || c.is_ascii_digit() || matches!(c, '-' | '–' | '—' | '―' | '•' | '#' | '|' | '«' | '"' | '*' | '(')) || l.split_whitespace().next().is_some_and(|m| m.ends_with(')'))
}

/// Les lignes d'un tableau de donnees, une par rangee, meme quand une de ses cases a plusieurs lignes.
fn lignes_du_tableau(brut: &str) -> String {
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

/// Une page, sans ses programmes.
fn page_ecrite(brut: &str) -> String {
    let mut page = brut.to_string();
    for (ouvre, ferme) in [("<script", "</script>"), ("<style", "</style>"), ("<!--", "-->")] {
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

/// Les lignes d'un texte, chaque paragraphe a son bord.
fn paragraphes(t: &str) -> String {
    let mut s = String::with_capacity(t.len());
    let mut lignes = t.lines().map(|l| l.trim_start().trim_start_matches('>')).peekable();
    let mut colle = false;
    let mut avant = "";
    // Entre deux guillemets, une ligne neuve continue la phrase.
    let mut entre_guillemets = false;
    while let Some(l) = lignes.next() {
        let l = l.trim_start();
        let rangee = l.starts_with('|');
        if !colle && (l.is_empty() || (!entre_guillemets && commence_une_ligne(l) && (avant.is_empty() || !appelle_une_suite(avant)))) {
            s.push(BORD);
            entre_guillemets = false;
        }
        entre_guillemets = l.match_indices('"').fold(entre_guillemets, |_, (i, _)| l[i + 1..].starts_with(char::is_alphanumeric) && !l[..i].ends_with(char::is_alphanumeric));
        // Un mot a trait d'union coupe en fin de ligne se recolle.
        colle = l.trim_end().strip_suffix('-').is_some_and(|avant| avant.ends_with(char::is_alphabetic)) && lignes.peek().is_some_and(|l| l.trim_start().starts_with(char::is_alphabetic));
        let l = if colle { l.trim_end() } else { l };
        if rangee {
            s.push(RANGEE);
        }
        let mut cases = l.split("   ").filter(|c| !c.trim().is_empty()).peekable();
        while let Some(case) = cases.next() {
            s.push_str(case);
            // Une case d'un tableau est un paragraphe ; une phrase que sa colonne coupe n'y finit pas.
            if cases.peek().is_some() {
                s.push(if appelle_une_suite(case) { ' ' } else { BORD });
            }
        }
        if rangee {
            s.push(FIN_DE_RANGEE);
        }
        avant = l.trim();
        if !colle {
            s.push(' ');
        }
    }
    s
}

/// Un texte balise, sans ses balises : chaque element a son bord, chaque rangee la sienne.
fn sans_balises(t: &str) -> String {
    let s = t.lines().collect::<Vec<_>>().join(" ").replace("<sup>", "").replace("</sup>", "");
    let mut sans = String::with_capacity(s.len());
    for (i, morceau) in s.split('<').enumerate() {
        let Some((balise, texte)) = morceau.split_once('>').filter(|_| i > 0) else {
            sans.push_str(if i == 0 { morceau } else { "" });
            continue;
        };
        let ferme = balise.starts_with('/');
        let nom = balise.trim_start_matches('/').split([' ', '/']).next().map(str::to_lowercase);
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

impl Texte {
    /// LE TEXTE D'UN FICHIER DEPOSE, lu selon sa sorte.
    pub fn du_fichier(nom: &str, octets: &[u8]) -> Texte {
        let brut = socle::texte::lettres(octets);
        match nom.rsplit('.').next() {
            Some("html") => Texte::lu(&sans_balises(&page_ecrite(&brut)), None),
            Some("xml") => Texte::balise(&brut),
            Some("csv") => Texte::lu(&lignes_du_tableau(&brut), None),
            _ => Texte::ecrit(&brut),
        }
    }

    /// Un texte balise de la DILA.
    pub fn balise(xml: &str) -> Texte {
        Texte::lu(&sans_balises(xml), Some(xml.to_string()))
    }

    /// Un texte sans balises.
    pub fn ecrit(texte: &str) -> Texte {
        Texte::lu(&paragraphes(texte), None)
    }

    /// L'ARTICLE D'UNE CONVENTION : le titre du texte qui le porte, son en-tete, puis ses alineas et ses tableaux.
    pub fn de_la_convention(texte: &crate::texte_de_convention::TexteDeLaConvention, article: &crate::dila::Kaliarti) -> Option<Texte> {
        use crate::texte_de_convention::BlocDuTexte;
        fn dans(blocs: &[BlocDuTexte], out: &mut String) {
            for b in blocs {
                match b {
                    BlocDuTexte::Paragraphe(a) | BlocDuTexte::Texte(a) => {
                        for l in &a.lignes {
                            out.push(BORD);
                            out.extend(l.iter().map(|m| m.texte.as_str()));
                        }
                    }
                    BlocDuTexte::Division(d) => dans(&d.blocs, out),
                    BlocDuTexte::Tableau(t) => {
                        for r in t.toutes() {
                            out.push(RANGEE);
                            for c in &r.cases {
                                out.push('|');
                                dans(&c.contenu().blocs, out);
                            }
                            out.push(FIN_DE_RANGEE);
                        }
                    }
                }
            }
        }
        let a = texte.article(article)?;
        let mut s = [texte.texte_qui_porte(article)?.titre.to_string(), texte.en_tete(article)?].join(&BORD.to_string());
        dans(&a.blocs, &mut s);
        dans(&a.nota, &mut s);
        Some(Texte::lu(&s, None))
    }

    fn lu(s: &str, balises: Option<String>) -> Texte {
        let s = s.replace("&amp;", "&").replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&#39;", "'");
        let mut lu = Texte { mots: String::with_capacity(s.len()), lettres: Vec::with_capacity(s.len()), bords: BTreeSet::new(), puces: BTreeSet::new(), rangees: Vec::new(), balises };
        let mut ouvertes = Vec::new();
        let mut blanc = false;
        let mut suivantes = s.chars().peekable();
        let mut precedente = ' ';
        while let Some(ecrite) = suivantes.next() {
            // L'etoile d'une multiplication ou d'un numero est un signe ; les autres sont de la mise en page.
            let d_un_calcul = ecrite == '*' && (precedente.is_alphanumeric() || matches!(precedente, '€' | '%')) && suivantes.peek().is_some_and(|c| c.is_alphanumeric());
            precedente = ecrite;
            if matches!(ecrite, BORD | RANGEE | FIN_DE_RANGEE | '|' | '•' | '\u{e000}'..='\u{f8ff}') {
                if ecrite == '|' {
                    lu.lettres.extend([(lu.mots.len(), ' '), (lu.mots.len(), '|')]);
                }
                if ecrite == FIN_DE_RANGEE {
                    lu.rangees.extend(ouvertes.pop().map(|debut| (debut, lu.mots.len())));
                }
                if !blanc {
                    lu.lettres.push((lu.mots.len(), ' '));
                    lu.mots.push(' ');
                }
                blanc = true;
                lu.bords.insert(lu.mots.len());
                if ecrite == RANGEE {
                    ouvertes.push(lu.mots.len());
                }
                if !matches!(ecrite, BORD | RANGEE | FIN_DE_RANGEE | '|') {
                    lu.puces.insert(lu.mots.len());
                }
                continue;
            }
            for c in ecrite.to_lowercase() {
                let c = match c {
                    '\u{2019}' => '\'',
                    '«' | '»' | '“' | '”' => '"',
                    '\u{a0}' | '\u{202f}' | '\u{2000}'..='\u{200a}' | '\t' | '\r' | '\n' => ' ',
                    '\u{ad}' | '\u{200b}' | '\\' => continue,
                    '*' if !d_un_calcul => continue,
                    autre => autre,
                };
                if c == ' ' && blanc {
                    continue;
                }
                blanc = c == ' ';
                lu.lettres.push((lu.mots.len(), if blanc { ' ' } else { ecrite }));
                lu.mots.push(c);
            }
        }
        lu
    }

    /// CE QU'ON CITE DU TEXTE : chaque phrase designee par ses premiers mots, entiere. L'element d'une liste vient avec la phrase
    /// qui l'introduit, une phrase qui annonce une liste avec sa liste, une case avec sa rangee.
    pub fn citation(&self, debuts: &[socle::forme::TexteDit]) -> R<String> {
        let mut passages: Vec<Passage> = Vec::new();
        let mut introductions = BTreeSet::new();
        let mut dits = Vec::new();
        for d in debuts {
            if d.starts_with('<') {
                dits.push(self.balise_entiere(d)?);
                continue;
            }
            let phrase = self.phrase_qui_commence_par(d)?;
            let introduction = Some(phrase.0).filter(|d| self.rangee(*d).is_none() && self.est_dans_une_liste(*d)).and_then(|d| self.introduction(d));
            introductions.extend(introduction);
            for p in introduction.into_iter().chain([phrase]) {
                if !passages.iter().any(|(d, f)| *d <= p.0 && p.1 <= *f) {
                    passages.push(p);
                }
            }
        }
        let debuts: Vec<usize> = passages.iter().map(|(d, _)| *d).collect();
        for (debut, fin) in passages.iter_mut().filter(|p| !introductions.contains(*p)) {
            let liste = self.fin_de_la_liste(*debut, *fin);
            if !debuts.iter().any(|d| *fin <= *d && *d < liste) {
                *fin = liste;
            }
        }
        let mut dite = String::new();
        let mut fini = None;
        for (debut, fin) in passages {
            let suit = fini.is_some_and(|f: usize| f <= debut && !self.mots[f..debut].contains(char::is_alphanumeric));
            if fini.is_some() {
                dite.push_str(if suit { " " } else { " […] " });
            }
            dite.push_str(&self.tel_qu_ecrit(debut, fin));
            fini = Some(fin);
        }
        dits.splice(0..0, Some(dite).filter(|d| !d.is_empty()));
        Ok(dits.join(" […] "))
    }

    /// Un element d'un fichier de donnees, de sa balise a celle qui la ferme.
    fn balise_entiere(&self, debut: &str) -> R<String> {
        let brut = self.balises.as_deref().ok_or_else(|| refus!("ce texte n'a pas de balises : « {} »", debut))?;
        let entier = |i: usize| {
            let nom = brut[i + 1..].split([' ', '>', '/']).next()?;
            let ferme = format!("</{}>", nom);
            brut[i..].find(&ferme).map(|f| &brut[i..i + f + ferme.len()])
        };
        let mut trouvees: Vec<&str> = brut.match_indices(debut).filter_map(|(i, _)| entier(i)).collect();
        trouvees.dedup();
        match trouvees[..] {
            [seule] => Ok(seule.to_string()),
            _ => Err(refus!("{} éléments du texte commencent par « {} »", trouvees.len(), debut)),
        }
    }

    /// LA PHRASE, ou la rangee, QUI COMMENCE PAR CES MOTS : une seule.
    pub fn phrase_qui_commence_par(&self, debut: &str) -> R<Passage> {
        let cherche = Texte::lu(debut, None).mots;
        let cherche = cherche.trim();
        if cherche.is_empty() {
            return Err(refus!("aucun mot ne désigne la phrase"));
        }
        let mot = |i: usize, f: usize| !self.mots[f..].starts_with(char::is_alphanumeric) || !self.mots[i..f].ends_with(char::is_alphanumeric);
        let mut trouvees: Vec<Passage> = self.mots.match_indices(cherche).filter(|(i, m)| mot(*i, i + m.len())).filter_map(|(i, _)| self.unite(i)).collect();
        let sans_marque = |p: &Passage| self.mots[p.0..p.1].trim_matches(|c: char| !c.is_alphanumeric()).to_string();
        let entiere = cherche.trim_matches(|c: char| !c.is_alphanumeric());
        if trouvees.iter().any(|p| sans_marque(p) == entiere) {
            trouvees.retain(|p| sans_marque(p) == entiere);
        }
        let mut vues = BTreeSet::new();
        trouvees.retain(|p| vues.insert(sans_marque(p)));
        match trouvees[..] {
            [seule] => Ok(seule),
            [] => Err(refus!("aucune phrase du texte ne commence par « {} »", debut)),
            _ => Err(refus!("{} phrases du texte commencent par « {} »", trouvees.len(), debut)),
        }
    }

    /// La phrase, ou la rangee, dont `i` est le debut.
    fn unite(&self, i: usize) -> Option<Passage> {
        let phrase = || {
            let debut = self.debut(i)?;
            Some((debut, self.fin(i + 1)?)).filter(|_| self.que_des_marques(debut, i))
        };
        match self.rangee(i) {
            Some(r) if self.que_des_marques(r.0, i) => Some(r),
            // Une vraie phrase dans une case se cite seule.
            Some(_) => phrase().filter(|(_, f)| self.mots[..*f].trim_end().ends_with(['.', ';', ':'])),
            None => phrase(),
        }
    }

    /// La rangee la plus courte ou se trouve `i`.
    fn rangee(&self, i: usize) -> Option<Passage> {
        self.rangees.iter().copied().filter(|(d, f)| *d <= i && i < *f).min_by_key(|(d, f)| f - d)
    }

    /// Une phrase finit-elle juste avant `i` ?
    fn finit(&self, i: usize) -> bool {
        let avant = self.mots[..i].trim_end();
        let apres = self.mots[i..].trim_start();
        let au_bord = apres.is_empty() || self.bords.range(i..=self.mots.len() - apres.len()).next().is_some();
        let Some(derniere) = avant.trim_end_matches(['"', ')', ' ']).chars().next_back() else { return true };
        match derniere {
            '!' | '?' => true,
            ';' => au_bord || !["et ", "ou ", "mais ", "que ", "qu'"].iter().any(|m| apres.starts_with(m)),
            ':' => au_bord || apres.starts_with(['-', '–', '—', '―']),
            '.' => {
                let mot = avant.trim_end_matches(['"', ')', ' ', '.']).rsplit([' ', '\'', '(']).next();
                let majuscule = self.lettre(self.mots.len() - apres.len()).is_none_or(|c| !c.is_lowercase() && !c.is_ascii_digit());
                au_bord || (i > avant.len() && majuscule && mot.is_none_or(|m| !ABREGES.contains(&m) && (m.chars().count() > 1 || !m.chars().all(char::is_alphabetic))))
            }
            ',' => self.puces.range(i..=self.mots.len() - apres.len()).next().is_some(),
            _ => au_bord,
        }
    }

    fn rang(&self, i: usize) -> usize {
        self.lettres.partition_point(|(ou, _)| *ou < i)
    }

    fn lettre(&self, i: usize) -> Option<char> {
        self.lettres.get(self.rang(i)).map(|(_, c)| *c)
    }

    /// Ce qui precede une phrase sans en etre : un guillemet, un tiret, un numero.
    fn que_des_marques(&self, de: usize, a: usize) -> bool {
        self.mots[de..a].split_whitespace().all(|m| m.chars().all(|c| !c.is_alphanumeric()) || m.chars().all(|c| c.is_ascii_digit()) || m.ends_with([')', ']', '°', '.', '-']) && m.chars().count() <= 6)
    }

    fn debut(&self, i: usize) -> Option<usize> {
        (0..=i).rev().find(|k| self.mots.is_char_boundary(*k) && self.commence(*k))
    }

    fn fin(&self, j: usize) -> Option<usize> {
        (j..=self.mots.len()).find(|k| self.mots.is_char_boundary(*k) && self.finit(*k))
    }

    /// Ou finit la liste qu'une phrase finie par « : » annonce ; `fin` : elle n'en annonce pas.
    fn fin_de_la_liste(&self, debut: usize, fin: usize) -> usize {
        let finie_par = |f: usize, signes: &[char]| self.mots[..f].trim_end().ends_with(signes);
        if !finie_par(fin, &[':']) || self.rangee(debut).is_some() {
            return fin;
        }
        // Les elements de la meme marque que la phrase la suivent, ils ne sont pas les siens.
        let (premier, sienne) = (self.marque(fin), self.marque(debut));
        let suit_la_phrase = |ou: usize| sienne.is_some() && self.marque(ou) == sienne;
        if suit_la_phrase(fin) {
            return fin;
        }
        let mut ici = fin;
        while let Some(suite) = (ici + 1..=self.mots.len()).find(|k| self.mots.is_char_boundary(*k) && self.finit(*k) && !self.mots[ici..*k].trim().is_empty()) {
            ici = suite;
            let suit_la_liste = premier.is_some() && self.marque(ici) == premier;
            if suit_la_phrase(ici) || (!finie_par(ici, &[';', ',', ':']) && !suit_la_liste) {
                break;
            }
        }
        ici
    }

    /// Sans le numero de son paragraphe, qui n'est pas dans la phrase.
    fn tel_qu_ecrit(&self, debut: usize, fin: usize) -> String {
        let dites: String = self.lettres[self.rang(debut)..self.rang(fin)].iter().map(|(_, c)| *c).collect();
        let dites = dites.split_whitespace().collect::<Vec<_>>().join(" ");
        let dites = dites.trim_matches(['|', ' ']);
        match dites.split_once(' ').filter(|(n, s)| self.rangee(debut).is_none() && n.chars().all(|c| c.is_ascii_digit()) && s.starts_with(char::is_uppercase)) {
            Some((_, sans)) => sans.to_string(),
            None => dites.to_string(),
        }
    }

    fn commence(&self, i: usize) -> bool {
        i == 0 || self.bords.contains(&i) || (self.mots[..i].ends_with(' ') && self.finit(i))
    }

    fn est_dans_une_liste(&self, debut: usize) -> bool {
        let suit = self.mots[..debut].trim_end_matches([' ', '-', '–', '—', '―', '"']).ends_with([';', ':', ',']);
        suit && (self.marque(debut).is_some() || self.lettres[self.rang(debut)..].iter().find(|(_, c)| c.is_alphanumeric()).is_some_and(|(_, c)| c.is_lowercase()))
    }

    /// La phrase qui introduit la liste ou se trouve cet element, et qui n'en est pas un autre element.
    fn introduction(&self, element: usize) -> Option<Passage> {
        let marque = self.marque(element);
        let phrases = self.mots[..element].match_indices(':').map(|(k, _)| k + 1).rev().filter(|k| self.finit(*k));
        let (debut, fin) = phrases.filter_map(|fin| Some((self.debut(fin - 1)?, fin))).find(|(debut, _)| marque.is_none() || self.marque(*debut) != marque)?;
        // « Ainsi : » continue la phrase d'avant.
        let seule = self.mots[debut..fin].split_whitespace().filter(|m| m.chars().any(char::is_alphanumeric)).count() > 1;
        match self.mots[..debut].trim_end().char_indices().next_back() {
            Some((derniere, _)) if !seule => Some((self.debut(derniere)?, fin)),
            _ => Some((debut, fin)),
        }
    }

    /// Le signe qui ouvre cet element d'une liste.
    fn marque(&self, debut: usize) -> Option<char> {
        let mot = self.mots[debut..].split_whitespace().next()?;
        let signe = mot.chars().next().filter(|c| ['-', '–', '—', '―'].contains(c));
        let numero = mot.chars().next_back().filter(|c| ['°', ')'].contains(c) && mot.chars().count() <= 4 && !mot.starts_with('('));
        signe.or(numero).or(self.puces.contains(&debut).then_some('•'))
    }
}
