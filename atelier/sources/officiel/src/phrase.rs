//! UN TEXTE OFFICIEL LU, ET LA PHRASE ENTIERE QU'ON Y PREND.
use std::collections::{BTreeMap, BTreeSet};

use socle::echec::{Echec, R};
use socle::refus;
use socle::texte::COUPURE;

use crate::page::{BORD, FIN_DE_RANGEE, Marque, RANGEE, TIRETS, commence_au_milieu, finit_au_milieu, lignes_du_tableau, page_ecrite, paragraphes, sans_adresses, sans_balises, sans_entites};

const ABREGES: [&str; 14] = ["art", "al", "cf", "ex", "p", "mme", "mm", "etc", "env", "réf", "tél", "max", "min", "n"];

/// Un refus de la fabrique, qui montre les mots du texte tels quels.
fn mal_citee(phrase: String) -> Echec {
    Echec { classe: None, phrase, a_part: None, selon: None }
}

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
    /// Les rangees de ses tableaux, et leurs lettres.
    rangees: BTreeMap<Passage, Passage>,
    /// Un fichier de donnees, ses balises comprises.
    balises: Option<String>,
}

impl Texte {
    /// LE TEXTE D'UN FICHIER DEPOSE, lu selon sa sorte.
    pub fn du_fichier(nom: &str, octets: &[u8]) -> Texte {
        let brut = socle::texte::lettres(octets);
        match nom.rsplit('.').next() {
            Some("html") => Texte::lu(&sans_balises(&page_ecrite(&brut)), None),
            Some("xml") => Texte::balise(&brut),
            Some("csv") => Texte::lu(&lignes_du_tableau(&brut), None),
            Some("md") => Texte::ecrit(&sans_adresses(&brut)),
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
                            let ligne: String = l.iter().map(|m| m.texte.as_str()).collect();
                            // Une ligne sans majuscule continue celle d'avant, que rien ne finit.
                            let continue_la_ligne = ligne.trim_start().starts_with(char::is_lowercase) && out.trim_end().ends_with(|c: char| c.is_alphanumeric() || c == ',') && ligne.split_whitespace().next().and_then(Marque::du_mot).is_none();
                            out.push(if continue_la_ligne { ' ' } else { BORD });
                            out.push_str(&ligne);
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
                            out.extend(['|', FIN_DE_RANGEE]);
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
        let s = sans_entites(s);
        let mut lu = Texte { mots: String::with_capacity(s.len()), lettres: Vec::with_capacity(s.len()), bords: BTreeSet::new(), puces: BTreeSet::new(), rangees: BTreeMap::new(), balises };
        let mut ouvertes = Vec::new();
        let mut blanc = false;
        let mut suivantes = s.chars().peekable();
        let mut precedente = ' ';
        while let Some(ecrite) = suivantes.next() {
            // L'etoile d'une multiplication ou d'un numero est un signe ; les autres sont de la mise en page.
            let suit = suivantes.peek().copied();
            let d_un_calcul = ecrite == '*'
                && match precedente {
                    ' ' => suit.is_some_and(|c| c == ' ' || c.is_ascii_digit()),
                    c => (c.is_alphanumeric() || matches!(c, '€' | '%')) && suit.is_some_and(char::is_alphanumeric),
                };
            precedente = ecrite;
            if matches!(ecrite, BORD | RANGEE | FIN_DE_RANGEE | '•' | '\u{e000}'..='\u{f8ff}') || ecrite == '|' && !ouvertes.is_empty() {
                if ecrite == '|' {
                    lu.lettres.extend([(lu.mots.len(), ' '), (lu.mots.len(), '|')]);
                }
                if ecrite == FIN_DE_RANGEE {
                    lu.rangees.extend(ouvertes.pop().map(|(debut, lettre)| ((debut, lu.mots.len()), (lettre, lu.lettres.len()))));
                }
                if !blanc {
                    lu.lettres.push((lu.mots.len(), ' '));
                    lu.mots.push(' ');
                }
                blanc = true;
                lu.bords.insert(lu.mots.len());
                if ecrite == RANGEE {
                    ouvertes.push((lu.mots.len(), lu.lettres.len()));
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
    /// qui l'introduit, une phrase qui annonce une liste ou un tableau avec lui, une case avec sa rangee, et chaque rangee a sa ligne.
    pub fn citation(&self, debuts: &[socle::forme::TexteDit]) -> R<String> {
        let mut passages: Vec<Passage> = Vec::new();
        let mut introductions = BTreeSet::new();
        // Celles que la donnee designe par leur numero le gardent.
        let mut numerotees = BTreeSet::new();
        let (elements, debuts): (Vec<&str>, Vec<&str>) = debuts.iter().map(|d| &**d).partition(|d| d.starts_with('<'));
        if !elements.is_empty() && !debuts.is_empty() {
            return Err(refus!("un élément et une phrase ne se citent pas ensemble : « {} »", elements[0]));
        }
        if !elements.is_empty() {
            return self.element(&elements);
        }
        for (d, phrase) in debuts.iter().zip(self.designees(&debuts)?) {
            let introduction = self.son_introduction(phrase.0);
            introductions.extend(introduction);
            numerotees.extend(d.starts_with(|c: char| c.is_ascii_digit()).then_some(phrase.0));
            for p in introduction.into_iter().chain([phrase]) {
                self.est_entiere(p)?;
                if !passages.iter().any(|(d, f)| *d <= p.0 && p.1 <= *f) {
                    passages.retain(|(d, f)| *d < p.0 || p.1 < *f);
                    // Une introduction se lit avant ce qu'elle annonce, deja pris ou non.
                    let rang = passages.iter().take_while(|(d, _)| !(p.0 < *d && *d < phrase.0)).count();
                    passages.insert(rang, p);
                }
            }
        }
        let debuts: Vec<usize> = passages.iter().map(|(d, _)| *d).collect();
        for (debut, fin) in passages.iter_mut().filter(|p| !introductions.contains(*p)) {
            let liste = self.fin_de_la_liste(*debut, *fin);
            if !debuts.iter().any(|d| *fin <= *d && (*d < liste || self.introduction(*d) == Some((*debut, *fin)))) {
                *fin = liste;
            }
        }
        // Une phrase dont la donnee designe des rangees ne les prend pas toutes.
        let tableau = |p: Passage| Some(self.tableau_annonce(p)).filter(|t| !t.iter().any(|(d, _)| debuts.contains(d)));
        let passages: Vec<Passage> = passages.into_iter().flat_map(|p| std::iter::once(p).chain(tableau(p).into_iter().flatten())).collect();
        let mut dite = String::new();
        let mut fini: Option<Passage> = None;
        for p in passages {
            if let Some(avant) = fini {
                let suit = avant.1 <= p.0 && !self.mots[avant.1..p.0].contains(char::is_alphanumeric);
                // Chaque rangee d'un tableau sur sa ligne.
                match (self.rangees.contains_key(&avant) || self.rangees.contains_key(&p), suit) {
                    (true, true) => dite.push('\n'),
                    (true, false) => dite.extend(["\n", COUPURE, "\n"]),
                    (false, true) => dite.push(' '),
                    (false, false) => dite.extend([" ", COUPURE, " "]),
                }
            }
            // Le numero d'un paragraphe n'est pas dans sa phrase.
            let entiere = self.tel_qu_ecrit(p.0, p.1);
            dite.push_str(match entiere.split_once(' ') {
                Some((n, sans)) if !self.rangees.contains_key(&p) && !numerotees.contains(&p.0) && n.chars().all(|c| c.is_ascii_digit()) && sans.starts_with(char::is_uppercase) => sans,
                _ => &entiere,
            });
            fini = Some(p);
        }
        Ok(dite)
    }

    /// L'ELEMENT D'UN FICHIER DE DONNEES : chaque balise se cherche dans celle d'avant ; la derniere vient entiere.
    fn element(&self, balises: &[&str]) -> R<String> {
        let brut = self.balises.as_deref().ok_or_else(|| refus!("ce texte n'a pas de balises : « {} »", balises.join(" ")))?;
        let entier = |i: usize| {
            let ouvre = i + brut[i..].find('>')? + 1;
            if brut[..ouvre].ends_with("/>") {
                return Some((i, ouvre, ouvre));
            }
            let ferme = format!("</{}>", brut[i + 1..].split([' ', '>', '\n']).next()?);
            Some((i, ouvre, ouvre + brut[ouvre..].find(&ferme)? + ferme.len()))
        };
        let mut trouves = vec![(String::new(), 0, brut.len())];
        for (rang, b) in balises.iter().enumerate() {
            let dernier = rang + 1 == balises.len();
            let dans = |(dit, de, a): (String, usize, usize)| {
                let ici = brut[de..a].match_indices(b).filter_map(|(i, _)| entier(de + i)).collect::<Vec<_>>();
                ici.into_iter().map(move |(i, ouvre, fin)| (format!("{}{} ", dit, &brut[i..if dernier { fin } else { ouvre }]), ouvre, fin))
            };
            trouves = trouves.into_iter().flat_map(dans).collect();
        }
        let dits: BTreeSet<String> = trouves.iter().map(|(dit, ..)| dit.split_whitespace().collect::<Vec<_>>().join(" ")).collect();
        match dits.len() {
            1 => Ok(dits.into_iter().collect()),
            n => Err(refus!("{} éléments du texte se nomment « {} »", n, balises.join(" "))),
        }
    }

    /// La rangee dont une case dit cela, et rien d'autre : une seule.
    fn rangee_de_la_case(&self, case: &str) -> R<Passage> {
        let trouvees = self.rangees.keys().filter(|(d, f)| self.tel_qu_ecrit(*d, *f).split('|').any(|c| c.trim() == case)).copied().collect::<Vec<_>>();
        match trouvees[..] {
            [seule] => Ok(seule),
            _ => Err(refus!("{} rangées du texte ont la case « {} »", trouvees.len(), case)),
        }
    }

    fn son_introduction(&self, debut: usize) -> Option<Passage> {
        Some(debut).filter(|d| self.rangee(*d).is_none() && self.est_dans_une_liste(*d)).and_then(|d| self.introduction(d))
    }

    /// UN PASSAGE COUPE NE SE CITE PAS : il finit sur un mot qui en appelle un autre, un guillemet ou une parenthese ouverts, ou il
    /// commence au milieu d'une phrase.
    fn est_entiere(&self, (debut, fin): Passage) -> R<()> {
        if self.rangee(debut).is_some() {
            return Ok(());
        }
        let ecrite = self.tel_qu_ecrit(debut, fin);
        let element = self.est_dans_une_liste(debut);
        // « ; ou », une virgule : ce qui separe un element du suivant.
        let separe = [";", ","].iter().filter(|_| element || self.marque(fin).is_some()).find_map(|m| ecrite.trim_end_matches(" ou").trim_end_matches(" et").strip_suffix(m));
        let au_milieu = !element && self.mots[..debut].contains(char::is_alphanumeric) && commence_au_milieu(&ecrite);
        match (separe.is_none() && finit_au_milieu(&ecrite), au_milieu) {
            (true, _) => Err(mal_citee(format!("cette phrase est coupée à la fin : « {} »", ecrite))),
            (_, true) => Err(mal_citee(format!("cette phrase est coupée au début : « {} »", ecrite))),
            _ => Ok(()),
        }
    }

    /// LES PHRASES DESIGNEES, chacune a sa place. Celle que le texte ecrit a plusieurs endroits est entre ses voisines : la derniere avant
    /// la suivante, sinon la premiere apres la precedente.
    fn designees(&self, debuts: &[&str]) -> R<Vec<Passage>> {
        let endroits = debuts.iter().map(|d| self.phrases_qui_commencent_par(d)).collect::<R<Vec<_>>>()?;
        let mut choisies: Vec<Passage> = Vec::new();
        for (n, ici) in endroits.iter().enumerate() {
            let depuis = choisies.last().map(|(_, fin)| *fin);
            let suivante = endroits[n + 1..].iter().find_map(|e| if let [seule] = e[..] { Some(seule.0) } else { None });
            let apres = |p: &&Passage| depuis.is_none_or(|fin| fin <= p.0);
            let avant_la_suivante = ici.iter().rfind(|p| apres(p) && suivante.is_some_and(|s| p.0 < s));
            let introduites: BTreeSet<_> = ici.iter().map(|p| self.son_introduction(p.0).map(|(d, f)| &self.mots[d..f])).collect();
            let choisie = match &ici[..] {
                [seule] => Some(seule),
                _ => avant_la_suivante.or(depuis.and_then(|_| ici.iter().find(apres))).or(ici.first().filter(|_| introduites.len() == 1)),
            };
            choisies.push(*choisie.ok_or_else(|| mal_citee(format!("le texte écrit « {} » à {} endroits, chacun annoncé à sa façon : désigner d'abord ce qui l'annonce", debuts[n], ici.len())))?);
        }
        Ok(choisies)
    }

    /// La phrase, ou la rangee, qui commence par ces mots, partout ou le texte l'ecrit. « | 92.1CC | » designe la rangee par une de ses cases.
    fn phrases_qui_commencent_par(&self, debut: &str) -> R<Vec<Passage>> {
        if let Some(case) = debut.strip_prefix('|') {
            return self.rangee_de_la_case(case.trim_matches(['|', ' '])).map(|r| vec![r]);
        }
        let cherche = Texte::lu(&debut.replace('|', " "), None).mots;
        let cherche = cherche.trim();
        if cherche.is_empty() {
            return Err(refus!("aucun mot ne désigne la phrase"));
        }
        let mot = |i: usize, f: usize| !self.mots[f..].starts_with(char::is_alphanumeric) || !self.mots[i..f].ends_with(char::is_alphanumeric);
        let mut trouvees: Vec<Passage> = self.mots.match_indices(cherche).filter(|(i, m)| mot(*i, i + m.len())).filter_map(|(i, m)| self.unite(i).filter(|(_, fin)| i + m.len() <= *fin)).collect();
        // Une rangee repete ses mots d'une case a l'autre : c'est elle qu'on cite.
        let toutes = trouvees.clone();
        trouvees.retain(|p| !toutes.iter().any(|q| q != p && self.rangees.contains_key(q) && q.0 <= p.0 && p.1 <= q.1));
        let sans_marque = |p: &Passage| self.mots[p.0..p.1].trim_matches(|c: char| !c.is_alphanumeric()).to_string();
        let entiere = cherche.trim_matches(|c: char| !c.is_alphanumeric());
        if trouvees.iter().any(|p| sans_marque(p) == entiere) {
            trouvees.retain(|p| sans_marque(p) == entiere);
        }
        // Les cases vides d'une rangee la distinguent d'une autre.
        let cases = debut.split_whitespace().collect::<String>();
        let ecrite = |p: &Passage| self.tel_qu_ecrit(p.0, p.1).trim_matches(['|', ' ']).split_whitespace().collect::<String>();
        if cases.contains('|') {
            trouvees.retain(|p| ecrite(p).starts_with(&cases));
        }
        let dites: BTreeSet<String> = trouvees.iter().map(|p| if cases.contains('|') { ecrite(p) } else { sans_marque(p) }).collect();
        match dites.len() {
            1 => Ok(trouvees),
            0 => {
                let dans = self.mots.match_indices(cherche).filter_map(|(i, _)| Some((self.debut(i)?, self.fin(i + 1)?)));
                let dans: BTreeSet<String> = dans.map(|(d, f)| format!("« {} »", self.tel_qu_ecrit(d, f))).collect();
                Err(mal_citee(format!("aucune phrase du texte ne commence par « {} » ; ces mots sont dans {}", debut, dans.into_iter().collect::<Vec<_>>().join(" ou dans "))))
            }
            n => Err(mal_citee(format!("{} phrases du texte commencent par « {} »", n, debut))),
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
        self.rangees.keys().copied().filter(|(d, f)| *d <= i && i < *f).min_by_key(|(d, f)| f - d)
    }

    /// Une phrase finit-elle juste avant `i` ?
    fn finit(&self, i: usize) -> bool {
        let avant = self.mots[..i].trim_end();
        let apres = self.mots[i..].trim_start();
        let au_bord = apres.is_empty() || self.bords.range(i..=self.mots.len() - apres.len()).next().is_some();
        // Le guillemet qui ferme une phrase en est.
        if self.lettre(self.mots.len() - apres.len()).is_some_and(|c| ['»', '”'].contains(&c)) {
            return false;
        }
        let Some(derniere) = avant.trim_end_matches(['"', ')', ' ']).chars().next_back() else { return true };
        match derniere {
            '!' | '?' => true,
            ';' => au_bord || (i > avant.len() && !["et ", "ou ", "mais ", "que ", "qu'"].iter().any(|m| apres.starts_with(m))),
            ':' => au_bord || apres.starts_with(TIRETS),
            '.' => {
                let mot = avant.trim_end_matches(['"', ')', ' ', '.']).rsplit([' ', '\'', '(']).next();
                let majuscule = self.lettre(self.mots.len() - apres.len()).is_none_or(|c| !c.is_lowercase() && !c.is_ascii_digit());
                let numero = mot.is_some_and(|m| m == "1er" || !m.is_empty() && m.chars().all(|c| "ivx".contains(c) || c.is_ascii_digit())) && apres.starts_with(TIRETS);
                au_bord || (i > avant.len() && !numero && majuscule && mot.is_none_or(|m| !ABREGES.contains(&m) && (m.chars().count() > 1 || !m.chars().all(char::is_alphabetic))))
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

    fn finie_par(&self, fin: usize, signes: &[char]) -> bool {
        self.mots[..fin].trim_end().ends_with(signes)
    }

    fn de_la_meme_liste(&self, a: usize, b: usize) -> bool {
        self.marque(a).zip(self.marque(b)).is_some_and(|(a, b)| a.est_de_la_liste_de(b))
    }

    /// Une phrase qui annonce une liste ou l'on ouvre chaque element comme elle.
    fn annonce(&self, debut: usize) -> bool {
        self.fin(debut + 1).is_some_and(|fin| self.finie_par(fin, &[':']) && self.de_la_meme_liste(debut, fin))
    }

    /// Ou finit la liste qu'une phrase finie par « : » annonce ; `fin` : elle n'en annonce pas.
    fn fin_de_la_liste(&self, debut: usize, fin: usize) -> usize {
        if !self.finie_par(fin, &[':']) || self.rangee(debut).is_some() || self.rangee_suivante((debut, fin)).is_some() {
            return fin;
        }
        // Un element de la liste ou elle se trouve finit la sienne ; quand les siens s'ouvrent comme elle, c'est l'annonce suivante.
        let comme_elle = self.de_la_meme_liste(debut, fin);
        let suit_la_phrase = |ou: usize| self.de_la_meme_liste(debut, ou) && (!comme_elle || self.annonce(ou));
        if suit_la_phrase(fin) {
            return fin;
        }
        let premier = self.marque(fin);
        let mut dernier = premier;
        // Les listes que ses elements ouvrent a leur tour, chacune a son dernier numero.
        // « 5° a) » ouvre deux listes d'un coup.
        let seconde = |ou: usize| self.mots[ou..].split_whitespace().take(2).nth(1).filter(|_| self.marque(ou).is_some()).and_then(Marque::du_mot);
        let mut dedans: Vec<Marque> = seconde(fin).into_iter().collect();
        let mut ici = fin;
        while let Some(suite) = (ici + 1..=self.mots.len()).find(|k| self.mots.is_char_boundary(*k) && self.finit(*k) && !self.mots[ici..*k].trim().is_empty()) {
            ici = suite;
            // « I. - » finit la liste que « H. - » annonce.
            if self.ouvre_une_partie(debut) && !self.ouvre_une_partie(fin) && self.ouvre_une_partie(ici) {
                break;
            }
            let marque = self.marque(ici);
            // Un element peut avoir plusieurs phrases.
            let continue_l_element = !self.bords.contains(&ici) && !self.bords.contains(&(self.mots.len() - self.mots[ici..].trim_start().len()));
            if self.de_la_meme_liste(ici, fin) {
                dernier = marque;
                dedans.clear();
            } else if let Some(m) = marque.filter(|m| matches!(m, Marque::Chiffre(..) | Marque::Lettre(_))) {
                let ouvre = matches!(m, Marque::Chiffre(_, 1) | Marque::Lettre('a'));
                match dedans.iter().position(|d| m.suit(*d)) {
                    Some(rang) => dedans.truncate(rang),
                    None if ouvre => {}
                    None => break,
                }
                dedans.push(m);
            }
            dedans.extend(seconde(ici));
            if suit_la_phrase(ici) {
                break;
            }
            // Apres un point, un tiret ou une puce d'une autre sorte ouvre une autre liste.
            let une_autre = matches!(marque, Some(Marque::Tiret(_) | Marque::Puce)) && !self.de_la_meme_liste(ici, fin);
            if !self.finie_par(ici, &[';', ',', ':']) && !(premier.is_some() && marque.is_some() && !une_autre) && !continue_l_element {
                // Un element numerote peut avoir plusieurs alineas : la liste reprend a son numero suivant.
                let reprise = self.bords.range(ici + 1..).copied().find(|k| self.de_la_meme_liste(*k, fin) || self.ouvre_une_partie(*k));
                match reprise.filter(|k| self.marque(*k).zip(dernier).is_some_and(|(m, d)| m.suit(d))) {
                    Some(k) => ici = k,
                    None => break,
                }
            }
        }
        ici
    }

    /// La rangee qui suit, sans un mot entre les deux.
    fn rangee_suivante(&self, avant: Passage) -> Option<Passage> {
        let suivante = self.rangees.range(avant..).map(|(p, _)| *p).find(|p| *p != avant && p.0 >= avant.1)?;
        (!self.mots[avant.1..suivante.0].contains(char::is_alphanumeric)).then_some(suivante)
    }

    /// Le tableau qu'une phrase finie par « : » annonce, rangee par rangee.
    fn tableau_annonce(&self, (debut, fin): Passage) -> Vec<Passage> {
        if !self.finie_par(fin, &[':']) || self.rangee(debut).is_some() {
            return Vec::new();
        }
        std::iter::successors(self.rangee_suivante((debut, fin)), |p| self.rangee_suivante(*p)).collect()
    }

    /// « II. », « III. – », « H. - » : une autre partie du texte.
    fn ouvre_une_partie(&self, i: usize) -> bool {
        let mut mots = self.mots[i..].split_whitespace();
        let premier = mots.next().and_then(|m| m.split_once('.'));
        let lettre = |n: &str, suit: &str| suit.is_empty() && n.len() == 1 && n.starts_with(|c: char| c.is_ascii_lowercase());
        premier.is_some_and(|(n, suit)| !n.is_empty() && n.chars().all(|c| "ivx".contains(c)) || lettre(n, suit) && mots.next().is_some_and(|m| TIRETS.iter().any(|t| m.strip_prefix(*t) == Some(""))))
    }

    /// Ce passage ; une rangee, avec toutes ses cases.
    fn tel_qu_ecrit(&self, debut: usize, fin: usize) -> String {
        let rangee = self.rangees.get(&(debut, fin));
        let (de, a) = match rangee {
            Some(lettres) => *lettres,
            None => (self.rang(debut), self.rang(fin)),
        };
        let dites: String = self.lettres[de..a].iter().map(|(_, c)| *c).collect();
        if rangee.is_some() && dites.contains('|') {
            let cases = dites.split('|').map(|c| c.split_whitespace().collect::<Vec<_>>().join(" "));
            return cases.collect::<Vec<_>>().join(" | ").trim().to_string();
        }
        dites.split_whitespace().collect::<Vec<_>>().join(" ").trim_matches(['|', ' ']).to_string()
    }

    fn commence(&self, i: usize) -> bool {
        i == 0 || self.bords.contains(&i) || (self.mots[..i].ends_with(' ') && self.finit(i))
    }

    fn est_dans_une_liste(&self, debut: usize) -> bool {
        let avant = self.mots[..debut].trim_end_matches([' ', '-', '–', '—', '―', '"']);
        let suit = avant.ends_with([';', ':', ',']) || avant.ends_with("; ou") || avant.ends_with("; et");
        self.marque(debut).is_some() || suit && self.lettres[self.rang(debut)..].iter().find(|(_, c)| c.is_alphanumeric()).is_some_and(|(_, c)| c.is_lowercase())
    }

    /// La phrase qui introduit la liste ou se trouve cet element, et qui n'en est pas un autre element.
    fn introduction(&self, element: usize) -> Option<Passage> {
        // Un element de la meme liste ne l'introduit pas, sauf s'il en annonce une.
        let annonce = |debut: usize| !self.de_la_meme_liste(debut, element) || self.annonce(debut);
        let phrases = self.mots[..element].match_indices(':').map(|(k, _)| k + 1).rev().filter(|k| self.finit(*k));
        let annoncent = phrases.filter_map(|fin| Some((self.debut(fin - 1)?, fin))).filter(|(debut, _)| annonce(*debut));
        let (debut, fin) = annoncent.into_iter().find(|(debut, fin)| element < self.fin_de_la_liste(*debut, *fin))?;
        // « Ainsi : » continue la phrase d'avant.
        let seule = self.mots[debut..fin].split_whitespace().filter(|m| m.chars().any(char::is_alphanumeric)).count() > 1;
        match self.mots[..debut].trim_end().char_indices().next_back() {
            Some((derniere, _)) if !seule => Some((self.debut(derniere)?, fin)),
            _ => Some((debut, fin)),
        }
    }

    /// Ce qui ouvre cet element d'une liste.
    fn marque(&self, debut: usize) -> Option<Marque> {
        let ecrit = debut + self.mots[debut..].len() - self.mots[debut..].trim_start().len();
        let mot = self.mots[debut..].split_whitespace().next()?;
        Marque::du_mot(mot).or(self.puces.range(debut..=ecrit).next().map(|_| Marque::Puce))
    }
}
