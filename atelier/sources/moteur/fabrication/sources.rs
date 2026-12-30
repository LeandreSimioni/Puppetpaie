use droit::dila::Legiarti;
use droit::fiche::Idcc;
use droit::source::{Emetteur, Fondement, Source, TexteCite, DECISIONS};
use droit::texte_de_convention::TexteDeLaConvention;
use serde_json::Value;
use socle::valeur_de_texte::{PriseDEffet, ValeurDeTexte as _};
use std::cmp::Reverse;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::rc::Rc;

fn depot() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

fn donnees() -> PathBuf {
    depot().join("logiciel/donnees")
}

fn suivi(chemin: PathBuf) -> PathBuf {
    println!("cargo:rerun-if-changed={}", chemin.display());
    chemin
}

fn lu(nom: &str) -> Value {
    let chemin = suivi(donnees().join(nom));
    serde_json::from_str(&std::fs::read_to_string(&chemin).unwrap()).unwrap()
}

pub fn fautes() -> Vec<String> {
    let mut fautes = Vec::new();
    if let Err(e) = droit::missions::lieux() {
        fautes.push(format!("missions/ : {}", e.en_lignes()));
    }
    fautes.extend(droit::forme_bareme::ce_que_refuse_le_bareme());
    let mut tous = Vec::new();
    let mut noms: Vec<String> = std::fs::read_dir(suivi(donnees())).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).filter(|n| n.ends_with(".json")).collect();
    noms.sort();
    for nom in &noms {
        fautes.extend(ce_que_sa_lecture_refuse(nom));
    }
    for nom in les_json_livres(&donnees()) {
        fondements(&lu(&nom), &nom, &mut tous);
    }
    let du_site = std::fs::read_to_string(suivi(depot().join("atelier/site/textes.json"))).unwrap();
    fondements(&serde_json::from_str(&du_site).unwrap(), "atelier/site/textes.json", &mut tous);
    fautes.extend(verifier(&tous));
    fautes.extend(taux_du_bareme(&lu("bareme.json")));
    fautes
}

fn les_json_livres(dossier: &Path) -> Vec<String> {
    let mut noms = Vec::new();
    for e in std::fs::read_dir(suivi(dossier.to_path_buf())).unwrap() {
        let chemin = e.unwrap().path();
        if chemin.is_dir() {
            noms.extend(les_json_livres(&chemin));
        } else if chemin.extension().is_some_and(|x| x == "json") {
            noms.push(chemin.strip_prefix(donnees()).unwrap().to_str().unwrap().replace('\\', "/"));
        }
    }
    noms.sort();
    noms
}

fn ce_que_sa_lecture_refuse(nom: &str) -> Option<String> {
    fn rien<T>(_: T) {}
    let lu = match nom {
        "allocation-intermittents.json" => droit::allocation::allocation().map(rien),
        "arrets-base.json" => droit::arrets::bloc_60().map(rien),
        "avis-base.json" => droit::avis::textes().map(rien),
        "casc-svp-base.json" => droit::adhesions::casc_svp_base().map(rien),
        "champs-base.json" => droit::cases_des_fiches::table().map(rien),
        "clauses-conventionnelles-base.json" => droit::clauses::table().map(rien),
        "contrat-d-apprentissage-base.json" => droit::contrat_d_apprentissage::regles().map(rien),
        "contrat-de-professionnalisation-base.json" => droit::alternance::regles().map(rien),
        "contrats-base.json" => droit::natures::natures().map(rien),
        "conventions-visees.json" => droit::conventions_visees::visees().map(rien),
        "emplois-base.json" => droit::emplois::base().map(rien),
        "fctu-base.json" => droit::preavis::base().map(rien),
        "feries-base.json" => droit::feries::feries(socle::annee!("2026")).map(rien),
        "maladie-intermittents.json" => droit::maladie::maladie().map(rien),
        "maternite-intermittents.json" => droit::maternite::maternite().map(rien),
        "minima-conventionnels.json" => droit::minima::table().map(rien),
        "mnata-base.json" => droit::apprentissage::motifs_mnata().map(rien),
        "nomenclature-emplois-ft.json" => droit::emplois::nomenclature().map(rien),
        "organismes-base.json" => droit::organismes::base().map(rien),
        "pays-base.json" => socle::pays::liste().map(rien),
        "pays-dsn-base.json" => socle::pays::table_dsn().map(rien),
        "ecarts-connus-base.json" => droit::ecarts_connus::ecarts_connus().map(rien),
        "echeancier-base.json" => droit::echeancier::echeancier().map(rien),
        "messageries-base.json" => droit::messageries::messageries().map(rien),
        "plan-comptable-base.json" => droit::plan_comptable::plan_livre().map(rien),
        "vocabulaire.json" => droit::grammaire::calculs().map(rien),
        "naf-base.json" => droit::naf::base().map(rien),
        "norme-dsn-base.json" => droit::norme_dsn::normes().map(rien),
        "obligations-base.json" => droit::obligations::base().map(rien),
        "permanents-base.json" => droit::permanents::regles().map(rien),
        "prevoyance-conventionnelle-base.json" => droit::bareme::prevoyance::catalogue().map(rien),
        "regles-base.json" => droit::regles::regles().map(rien),
        "rubriques-base.json" => droit::catalogue::livrees().map(rien),
        "service-civique-base.json" => droit::service_civique::regles().map(rien),
        "spst-base.json" => droit::spst::base().map(rien),
        "stage-base.json" => droit::stage::regles().map(rien),
        "trop-percu-base.json" => droit::trop_percu::limites().map(rien),
        "bareme.json" | "sources.json" => Ok(()),
        "urssaf-dpae-base.json" => droit::urssaf::base().map(rien),
        "formats-dsn-base.json" | "formats-dsn-p27v01-base.json" | "usages-dsn-base.json" | "usages-dsn-p27v01-base.json" => Ok(()),
        "bulletins-lecture-base.json" | "contrats-lecture-base.json" => return nombre_hors_de_son_mot(&lu(nom), nom),
        _ => return Some(format!("{} : rien ne le lit dans la fabrication (`ce_que_sa_lecture_refuse`)", nom)),
    };
    lu.err().map(|e| format!("{} : {}", nom, e.en_lignes()))
}

fn nombre_hors_de_son_mot(v: &Value, mot: &str) -> Option<String> {
    let dit = |n: &serde_json::Number| mot.split(|c: char| !c.is_ascii_digit()).any(|m| m == n.to_string());
    match v {
        Value::Number(n) if !dit(n) => Some(format!("{} : ce mot ne dit pas {}", mot, n)),
        Value::Array(l) => l.iter().find_map(|x| nombre_hors_de_son_mot(x, mot)),
        Value::Object(o) => o.iter().find_map(|(cle, x)| nombre_hors_de_son_mot(x, if x.is_object() { cle } else { mot })),
        _ => None,
    }
}

/// UN TEXTE LU : ses mots, sans casse ni mise en page, et la ou chacune de ses phrases commence.
struct Lu {
    mots: String,
    /// Chaque lettre telle que le texte l'ecrit, et sa place dans `mots`.
    lettres: Vec<(usize, char)>,
    /// La place ou commence un paragraphe, une ligne de liste, une case.
    bords: BTreeSet<usize>,
    /// Ceux qu'une puce ouvre.
    puces: BTreeSet<usize>,
    /// Un fichier de donnees, ses balises comprises : il n'a pas de phrase.
    balises: String,
}

/// Le debut d'un paragraphe, dans un texte qu'on lit.
const BORD: char = '\u{2}';

/// Les mots apres lesquels une phrase ne s'arrete pas.
const LIANTS: [&str; 48] = [
    "le", "la", "les", "l'", "de", "du", "des", "d'", "à", "au", "aux", "en", "et", "ou", "par", "pour", "sur", "dans", "article", "articles", "art.", "que", "qui", "un", "une", "son",
    "sa", "ses", "ce", "cet", "cette", "ces", "est", "sont", "avec", "sans", "sous", "n°", "entre", "selon", "dont", "ne", "leur", "leurs",
    "pas", "l.", "r.", "d.",
];

fn appelle_une_suite(ligne: &str) -> bool {
    let ligne = ligne.trim_end();
    let elidee = ligne.strip_suffix(['’', '\'']).is_some_and(|avant| avant.ends_with(char::is_alphabetic));
    ligne.ends_with(',') || elidee || ligne.rsplit([' ', '’', '\'']).next().is_some_and(|m| LIANTS.contains(&m.to_lowercase().as_str()))
}

fn commence_une_ligne(l: &str) -> bool {
    let l = l.trim_start();
    l.starts_with(|c: char| c.is_uppercase() || c.is_ascii_digit() || matches!(c, '-' | '–' | '—' | '―' | '•' | '#' | '|' | '«' | '"' | '*' | '(')) || l.split_whitespace().next().is_some_and(|m| m.ends_with(')'))
}

/// LES LIGNES D'UN TABLEAU DE DONNEES : chacune est une phrase, meme quand une de ses cases a plusieurs lignes.
fn lignes_du_tableau(brut: &str) -> String {
    let mut dans_une_case = false;
    let mut t = String::with_capacity(brut.len());
    for c in brut.chars() {
        dans_une_case ^= c == '"';
        match c {
            '\n' if dans_une_case => t.push(' '),
            '\n' => t.push_str("\n\n"),
            autre => t.push(autre),
        }
    }
    t
}

/// UNE PAGE, SANS SES PROGRAMMES.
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

fn normaliser(t: &str, xml: bool) -> Lu {
    let mut s = String::with_capacity(t.len());
    let mut lignes = t.lines().map(|l| if xml { l } else { l.trim_start().trim_start_matches('>') }).peekable();
    let mut colle = false;
    let mut avant = "";
    // Entre deux guillemets, une ligne neuve continue la phrase.
    let mut entre_guillemets = false;
    while let Some(l) = lignes.next() {
        let l = if colle { l.trim_start() } else { l };
        if !xml && !colle && (l.trim().is_empty() || (!entre_guillemets && commence_une_ligne(l) && (avant.is_empty() || !appelle_une_suite(avant)))) {
            s.push(BORD);
            entre_guillemets = false;
        }
        entre_guillemets = l.match_indices('"').fold(entre_guillemets, |_, (i, _)| l[i + 1..].starts_with(char::is_alphanumeric) && !l[..i].ends_with(char::is_alphanumeric));
        // Un mot a trait d'union coupe en fin de ligne se recolle.
        colle = l.trim_end().strip_suffix('-').is_some_and(|avant| avant.ends_with(char::is_alphabetic)) && lignes.peek().is_some_and(|l| l.trim_start().starts_with(char::is_alphabetic));
        let l = if colle { l.trim_end() } else { l };
        s.push_str(if xml { "" } else { &l[..l.len() - l.trim_start().len()] });
        let mut cases = if xml { vec![l] } else { l.trim_start().split("   ").filter(|c| !c.trim().is_empty()).collect::<Vec<_>>() }.into_iter().peekable();
        while let Some(case) = cases.next() {
            s.push_str(case);
            // Une case d'un tableau est un paragraphe ; une phrase que sa colonne coupe n'y finit pas.
            if cases.peek().is_some() {
                s.push(if appelle_une_suite(case) { ' ' } else { BORD });
            }
        }
        avant = l.trim();
        if !colle {
            s.push(' ');
        }
    }
    if xml {
        s = s.replace("<sup>", "").replace("</sup>", "");
        let mut sans = String::with_capacity(s.len());
        for (i, morceau) in s.split('<').enumerate() {
            let Some((balise, texte)) = morceau.split_once('>').filter(|_| i > 0) else {
                sans.push_str(if i == 0 { morceau } else { "" });
                continue;
            };
            let nom = balise.trim_start_matches('/').split([' ', '/']).next().map(str::to_lowercase);
            let sans_bord = nom.is_some_and(|n| matches!(n.as_str(), "a" | "b" | "i" | "u" | "em" | "strong" | "span" | "font" | "sub" | "lien_art" | "abbr"));
            sans.push(if sans_bord { ' ' } else { BORD });
            sans.push_str(texte);
        }
        s = sans;
    }
    let s = s.replace("&amp;", "&").replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&#39;", "'");
    let mut lu = Lu { mots: String::with_capacity(s.len()), lettres: Vec::with_capacity(s.len()), bords: BTreeSet::new(), puces: BTreeSet::new(), balises: String::new() };
    let mut blanc = false;
    let mut suivantes = s.chars().peekable();
    let mut precedente = ' ';
    while let Some(ecrite) = suivantes.next() {
        // L'etoile d'une multiplication ou d'un numero est un signe ; les autres sont de la mise en page.
        let d_un_calcul = ecrite == '*' && (precedente.is_alphanumeric() || matches!(precedente, '€' | '%')) && suivantes.peek().is_some_and(|c| c.is_alphanumeric());
        precedente = ecrite;
        if matches!(ecrite, BORD | '|' | '•' | '\u{e000}'..='\u{f8ff}') {
            if ecrite == '|' {
                lu.lettres.extend([(lu.mots.len(), ' '), (lu.mots.len(), '|')]);
            }
            if !blanc {
                lu.lettres.push((lu.mots.len(), ' '));
                lu.mots.push(' ');
            }
            blanc = true;
            lu.bords.insert(lu.mots.len());
            if !matches!(ecrite, BORD | '|') {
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

const ABREGES: [&str; 14] = ["art", "al", "cf", "ex", "p", "mme", "mm", "etc", "env", "réf", "tél", "max", "min", "n"];

impl Lu {
    fn avec_ses_balises(mut self, brut: &str) -> Lu {
        self.balises = normaliser(brut, false).mots;
        self
    }

    fn dit(&self, mots: &str) -> bool {
        self.mots.contains(mots) || self.balises.contains(mots)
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

    /// LA PHRASE ENTIERE QUI PORTE CES MOTS ; `None` : ils en sont une, ou plusieurs. L'element d'une liste a la sienne avec
    /// celle qui l'introduit, que la citation dit aussi (`dites`).
    fn phrase_entiere(&self, citation: &str, dites: &[String]) -> Option<String> {
        let mut entiere: Option<((Reverse<usize>, usize), String)> = None;
        for (i, _) in self.mots.match_indices(citation) {
            let debut = self.debut(i)?;
            let fin = self.fin(i + citation.len())?;
            let a_la_fin = self.mots[i + citation.len()..fin].chars().all(|c| !c.is_alphanumeric() && !matches!(c, '%' | '€'));
            let entier = self.que_des_marques(debut, i) && a_la_fin;
            let introduction = Some(debut).filter(|d| self.est_dans_une_liste(*d)).and_then(|d| self.introduction(d));
            let introduite = introduction.as_ref().is_none_or(|(d, f)| dites.iter().any(|x| self.mots[*d..*f].trim().ends_with(x.as_str()) && self.que_des_marques(*d, *f - x.len().min(f - d))));
            let liste = self.fin_de_la_liste(debut, fin);
            let annonce_sans_dire = liste > fin && !dites.iter().any(|x| self.mots[fin..liste].contains(x.as_str()));
            if entier && introduite && !annonce_sans_dire {
                return None;
            }
            let fin = if annonce_sans_dire { liste } else { fin };
            // Celle qui porte aussi le reste de la citation, puis la plus courte.
            let rang = (Reverse(dites.iter().filter(|x| self.mots[debut..fin].contains(x.as_str())).count()), fin - debut);
            if entiere.as_ref().is_none_or(|(r, _)| rang < *r) {
                let dite = introduction.filter(|_| !introduite).into_iter().chain([(debut, fin)]).map(|(d, f)| self.tel_qu_ecrit(d, f)).collect::<Vec<_>>().join(" […] ");
                entiere = Some((rang, dite));
            }
        }
        entiere.map(|(_, dite)| dite)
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
        if !finie_par(fin, &[':']) {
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
        let dites = dites.trim();
        match dites.split_once(' ').filter(|(n, s)| n.chars().all(|c| c.is_ascii_digit()) && s.starts_with(char::is_uppercase)) {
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
    fn introduction(&self, element: usize) -> Option<(usize, usize)> {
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

fn fragments(citation: &str) -> Vec<String> {
    citation
        .replace("[…]", "\u{1}")
        .replace("[...]", "\u{1}")
        .split('\u{1}')
        .map(|f| normaliser(f, false).mots.trim().to_string())
        .filter(|f| f.chars().any(char::is_alphanumeric))
        .collect()
}

type Cle = (String, String);

fn articles(chemin: &Path, voulus: &HashSet<Cle>) -> HashMap<Cle, (String, bool)> {
    let mut lus: HashMap<Cle, (String, bool)> = HashMap::new();
    let Some(derniere) = voulus.iter().max() else { return lus };
    let f = std::fs::File::open(chemin).unwrap();
    let mut lecteur = BufReader::with_capacity(1 << 16, flate2::read::MultiGzDecoder::new(f));
    let mut ligne = String::new();
    while lecteur.read_line(&mut ligne).unwrap() > 0 {
        let reste = ligne.strip_prefix("{\"cle\": ").unwrap_or_else(|| panic!("{} : une ligne qui ne s'ecrit pas cle en tete", chemin.display()));
        let parts: Vec<String> = serde_json::Deserializer::from_str(reste).into_iter().next().unwrap().unwrap();
        let cle: Cle = (parts.first().cloned().unwrap_or_default(), parts.get(1).cloned().unwrap_or_default());
        if &cle > derniere {
            break;
        }
        if voulus.contains(&cle) {
            let v: Value = serde_json::from_str(&ligne).unwrap();
            let (texte, xml) = match v["xml"].as_str() {
                Some(x) => (x, true),
                None => ("", false),
            };
            let lu = lus.entry(cle).or_insert_with(|| (String::new(), xml));
            lu.0.push_str(texte);
        }
        ligne.clear();
    }
    lus
}

fn fondements(v: &Value, chemin: &str, out: &mut Vec<(String, Fondement)>) {
    match v {
        Value::Object(o) => {
            for (k, x) in o {
                let ici = format!("{}/{}", chemin, k);
                if x.get("citation").is_some() || x.get("sources").is_some_and(Value::is_array) {
                    out.push((ici, socle::forme::lire(x, "source illisible").unwrap_or_else(|e| panic!("{} : {}", chemin, e.en_lignes()))));
                } else {
                    fondements(x, &ici, out);
                }
            }
        }
        Value::Array(a) => a.iter().enumerate().for_each(|(i, x)| fondements(x, &format!("{}/{}", chemin, i), out)),
        _ => {}
    }
}

fn article_de_convention(lus: &mut HashMap<Idcc, Option<TexteDeLaConvention>>, idcc: &Idcc, article: &droit::dila::Kaliarti) -> Option<String> {
    let texte = lus.entry(idcc.clone()).or_insert_with(|| {
        let chemin = suivi(depot().join(droit::texte_de_convention::DOSSIER_DU_DEPOT).join(droit::texte_de_convention::servi_sous(idcc)));
        std::fs::read_to_string(&chemin).ok().map(|t| socle::forme::lire_texte(&t, "un texte de convention").unwrap_or_else(|e| panic!("{} : {}", chemin.display(), e.en_lignes())))
    });
    let texte = texte.as_ref()?;
    let a = texte.article(article)?;
    let mut lignes = vec![texte.texte_qui_porte(article)?.titre.to_string(), texte.en_tete(article)?.to_string()];
    lignes.extend(droit::texte_de_convention::ligne_a_ligne(&a.blocs));
    lignes.extend(droit::texte_de_convention::ligne_a_ligne(&a.nota));
    Some(lignes.join(&format!("\n{}", BORD)))
}

fn l_article_dit(texte: &str, id: &Legiarti, citation: &str) -> bool {
    let titres: Vec<usize> = texte.match_indices("\n#").map(|(i, _)| i).filter(|i| texte[i + 1..].lines().next().is_some_and(|l| l.contains("LEGIARTI"))).collect();
    let Some(ici) = titres.iter().position(|i| texte[i + 1..].lines().next().is_some_and(|l| l.contains(id.texte()))) else {
        return titres.is_empty() && texte.contains(id.texte());
    };
    let article = match titres.get(ici + 1) {
        Some(suivant) => &texte[titres[ici]..*suivant],
        None => &texte[titres[ici]..],
    };
    let article = normaliser(article, false).mots;
    fragments(citation).iter().all(|f| article.contains(f))
}

fn periode_de_la_valeur(livre: &Value, ou: &str) -> Option<(String, Option<String>)> {
    let mut parties = ou.strip_prefix("bareme.json/")?.split('/');
    let (case, rang) = (parties.next()?, parties.next()?.parse::<usize>().ok()?);
    let suite = livre[case].as_array().filter(|l| l.iter().all(|v| v.get("valeur").is_some()))?;
    let jour = |i: usize| {
        let depuis = suite.get(i).map(|v| match v.get("depuis") {
            Some(d) => d,
            None => &livre["debut"],
        })?;
        PriseDEffet::lue(depuis).ok().map(|p| p.jour().iso().to_string())
    };
    Some((jour(rang)?, jour(rang + 1)))
}

fn verifier(tous: &[(String, Fondement)]) -> Vec<String> {
    let livre = lu("bareme.json");
    let mut voulus: HashMap<PathBuf, HashSet<Cle>> = HashMap::new();
    let la_source = |ou: &str, i: usize, n: usize| if n > 1 { format!("{}/sources/{}", ou, i) } else { ou.to_string() };
    let sources: Vec<(String, &Source)> = tous.iter().flat_map(|(ou, f)| { let n = f.sources().len(); f.sources().into_iter().enumerate().map(move |(i, s)| (la_source(ou, i, n), s)) }).collect();
    for (_, s) in &sources {
        if let TexteCite::Depose { fichier, article: Some(article), .. } = &s.texte {
            if let Some(code) = fichier.code() {
                voulus.entry(depot().join(fichier.fichier())).or_default().insert((code.to_string(), article.to_string()));
            }
        }
    }
    let mut conventions: HashMap<Idcc, Option<TexteDeLaConvention>> = HashMap::new();
    let mut entrepots: HashMap<PathBuf, HashMap<Cle, (String, bool)>> = HashMap::new();
    let mut textes: HashMap<PathBuf, Rc<Lu>> = HashMap::new();
    let mut coupees = Vec::new();
    let mut fautes = points_que_rien_ne_lit(&std::fs::read_to_string(suivi(depot().join(DECISIONS.to_string()))).unwrap(), sources.iter().map(|(_, s)| *s));
    for (ou, s) in &sources {
        let fichier = match &s.texte {
            TexteCite::Depose { fichier, .. } => fichier,
            TexteCite::Convention { idcc, article } => {
                let Some(texte) = article_de_convention(&mut conventions, idcc, article) else {
                    fautes.push(format!("{} : l'article {} n'est pas dans le texte de la convention {} (conventions/)", ou, article, idcc));
                    continue;
                };
                let texte = normaliser(&texte, false);
                let fr = fragments(&s.citation);
                if !fr.iter().any(|f| f.chars().count() >= 8) {
                    fautes.push(format!("{} : une citation trop courte ne prouve rien : {}", ou, s.citation));
                }
                let dites = fr.clone();
                for f in fr {
                    if !texte.dit(&f) {
                        fautes.push(format!("{} (convention {}, {}) : « {} »", ou, idcc, article, f));
                    } else if let Some(entiere) = texte.phrase_entiere(&f, &dites) {
                        coupees.push(format!("{} : « {} » coupe sa phrase : « {} »", ou, f, entiere));
                    }
                }
                continue;
            }
        };
        let chemin = suivi(depot().join(fichier.fichier()));
        if !chemin.is_file() {
            fautes.push(format!("{} : le fichier cite n'est pas depose : {}", ou, fichier.fichier()));
            continue;
        }
        let texte = match fichier.code() {
            Some(code) => {
                let Some(article) = s.texte.article().map(str::to_string) else {
                    fautes.push(format!("{} : un passage de l'entrepot {} se nomme par la cle de son article", ou, code));
                    continue;
                };
                let lus = entrepots.entry(chemin.clone()).or_insert_with(|| articles(&chemin, &voulus[&chemin]));
                match lus.get(&(code.to_string(), article.clone())) {
                    Some((texte, xml)) if !texte.is_empty() => Rc::new(normaliser(texte, *xml)),
                    _ => {
                        fautes.push(format!("{} : l'article {} {} n'est pas dans l'entrepot depose", ou, code, article));
                        continue;
                    }
                }
            }
            None => {
                let nom = fichier.fichier();
                textes
                    .entry(chemin.clone())
                    .or_insert_with(|| {
                        let brut = socle::texte::lettres(&std::fs::read(&chemin).unwrap());
                        Rc::new(match (nom.ends_with(".html"), nom.ends_with(".xml")) {
                            (true, _) => normaliser(&page_ecrite(&brut), true),
                            (_, true) => normaliser(&brut, true).avec_ses_balises(&brut),
                            _ if nom.ends_with(".csv") => normaliser(&lignes_du_tableau(&brut), false),
                            _ => normaliser(&brut, false),
                        })
                    })
                    .clone()
            }
        };
        if fichier.fichier().contains("/xml-versions/") {
            if let Some((depuis, jusqu_a)) = periode_de_la_valeur(&livre, ou) {
                let xml = std::fs::read_to_string(&chemin).unwrap();
                let balise = |b: &str| xml.split_once(&format!("<{}>", b)).and_then(|(_, r)| r.split_once('<')).map(|(d, _)| d.to_string());
                let (debut, fin) = (balise("DATE_DEBUT"), balise("DATE_FIN"));
                let commence = debut.as_deref().is_some_and(|d| jusqu_a.as_deref().is_none_or(|j| d < j));
                let en_vigueur = commence && fin.as_deref().is_some_and(|f| f > depuis.as_str());
                if !en_vigueur {
                    fautes.push(format!("{} : {} n'est pas la version en vigueur du {} au {:?} (du {:?} au {:?})", ou, fichier.fichier(), depuis, jusqu_a, debut, fin));
                }
            }
        }
        let id = Legiarti::de_l_adresse(s.page());
        if id.is_none() && s.page().texte().contains("/article_lc/") {
            fautes.push(format!("{} : son lien n'ouvre aucun article, {}", ou, s.page().texte()));
        }
        if let Some(id) = &id {
            let porte = match (fichier.code(), s.texte.article()) {
                (Some(code), Some(article)) => entrepots[&chemin].get(&(code.to_string(), article.to_string())).is_some_and(|(t, _)| t.contains(id.texte())),
                _ => std::fs::read_to_string(&chemin).is_ok_and(|t| l_article_dit(&t, id, &s.citation)),
            };
            if !porte {
                fautes.push(format!("{} : {} ne porte pas l'article que son lien ouvre, {}", ou, fichier.fichier(), id.texte()));
            }
        }
        if let (Some(l), Some(id)) = (&s.legifrance, &id) {
            let article = l.article.texte();
            let titre = format!("{} (`{}`", article, id.texte());
            let balises = [format!("<ID>{}</ID>", id.texte()), format!("<NUM>{}</NUM>", article)];
            if !std::fs::read_to_string(&chemin).is_ok_and(|t| t.contains(&titre) || balises.iter().all(|b| t.contains(b))) {
                fautes.push(format!("{} : {} ne porte pas l'article {} sous l'identifiant {}", ou, fichier.fichier(), article, id.texte()));
            }
            if !fichier.fichier().starts_with(&format!("atelier/reference/sources/{}/", l.code.dossier())) {
                fautes.push(format!("{} : l'article {} du {} se lit dans son dossier, {}", ou, article, l.code.nom(), l.code.dossier()));
            }
        }
        if s.emetteur.est_l_editeur() || fichier.fichier() == DECISIONS.to_string() {
            fautes.extend(decision_a_redire(&std::fs::read_to_string(&chemin).unwrap(), s).map(|f| format!("{} : {}", ou, f)));
        }
        let fr = fragments(&s.citation);
        if !fr.iter().any(|f| f.chars().count() >= 8) {
            fautes.push(format!("{} : une citation trop courte ne prouve rien : {}", ou, s.citation));
        }
        let dites = fr.clone();
        for f in fr {
            if !texte.dit(&f) {
                fautes.push(format!("{} ({}) : « {} »", ou, fichier.texte(), f));
            } else if let Some(entiere) = texte.phrase_entiere(&f, &dites) {
                coupees.push(format!("{} : « {} » coupe sa phrase : « {} »", ou, f, entiere));
            }
        }
    }
    let (a_lire_entieres, coupees): (Vec<String>, Vec<String>) = coupees.into_iter().partition(|c| LUES_COUPEES.iter().any(|l| c.starts_with(l)));
    println!("cargo:warning=la grammaire lit encore {} phrases coupées", a_lire_entieres.len());
    fautes.extend(coupees);
    fautes
}

/// Les mots dont la grammaire ne lit pas encore les phrases entieres ; la liste se vide mot a mot.
const LUES_COUPEES: [&str; 7] = [
    "vocabulaire.json/cotisations/",
    "vocabulaire.json/abattement_de_la_csg/",
    "vocabulaire.json/limites_des_frais",
    "vocabulaire.json/tranche_1/",
    "vocabulaire.json/tranche_2/",
    "vocabulaire.json/tranches_1_et_2/",
    "vocabulaire.json/tarif_des_artistes",
];

const EN_ATTENTE: &str = "en attente";

const PARTIE_EN_ATTENTE: &str = "## En attente de validation";

fn points_que_rien_ne_lit<'a>(page: &str, sources: impl Iterator<Item = &'a Source>) -> Vec<String> {
    let cites: HashSet<String> = sources.filter(|s| s.emetteur == Emetteur::EnAttente).filter_map(|s| s.texte.article().map(|a| a.to_string())).collect();
    let Some((_, partie)) = page.split_once(PARTIE_EN_ATTENTE) else { return vec![format!("la page des décisions n'a plus sa partie « {} »", PARTIE_EN_ATTENTE)] };
    let numeros = partie.lines().take_while(|l| !l.starts_with("## ")).filter(|l| l.starts_with("| D")).filter_map(|l| l.trim_matches('|').split('|').next()).map(|n| n.trim().to_string());
    numeros.filter(|n| !cites.contains(n)).map(|n| format!("la page des décisions : aucune règle ne cite le point {}, en attente", n)).collect()
}

fn decision_a_redire(page: &str, s: &Source) -> Option<String> {
    let Some(numero) = s.texte.article() else {
        return Some("une décision se cite par le numéro de son point".to_string());
    };
    let Some(ligne) = page.lines().find(|l| l.starts_with(&format!("| {} |", numero))) else {
        return Some(format!("la page des décisions n'a pas de point {}", numero));
    };
    let une_date = |t: &str| t.len() == 10 && t.split('/').map(str::len).eq([2, 2, 4]) && t.bytes().all(|b| b == b'/' || b.is_ascii_digit());
    let cases: Vec<&str> = ligne.trim_matches('|').split('|').map(str::trim).collect();
    let [_, _, on_fait, mots, confirmee] = cases[..] else {
        return Some(format!("le point {} n'est pas une décision confirmée de Léandre", numero));
    };
    let datee = mots.strip_prefix("Léandre, ").and_then(|r| r.split_once(" : « ")).is_some_and(|(jour, dits)| une_date(jour) && dits.contains('»'));
    let dit = fragments(&s.citation).iter().all(|f| normaliser(on_fait, false).mots.contains(f));
    let redire = match () {
        _ if s.emetteur == Emetteur::EnAttente && confirmee != EN_ATTENTE => "n'est pas en attente",
        _ if s.emetteur == Emetteur::EnAttente && !dit => "ne dit pas cette phrase dans « Ce que le logiciel fait aujourd'hui »",
        _ if s.emetteur == Emetteur::EnAttente => return None,
        _ if s.emetteur != Emetteur::Decision => "ne se cite que comme une décision",
        _ if !dit => "ne dit pas cette phrase dans « On fait »",
        _ if !datee => "ne porte pas les mots de Léandre avec leur date",
        _ if !une_date(confirmee) => "attend la confirmation de Léandre",
        _ => return None,
    };
    Some(format!("le point {} de la page des décisions {}", numero, redire))
}

fn taux_du_bareme(bareme: &Value) -> Vec<String> {
    let mut nommes = HashSet::new();
    let mut fautes = Vec::new();
    for (cle, v) in bareme.as_object().into_iter().flatten().filter(|(cle, _)| *cle != "taux") {
        nommes_dans(v, cle, &mut nommes, &mut fautes);
    }
    let table = bareme["taux"].as_object().into_iter().flatten().map(|(nom, _)| nom.as_str());
    fautes.extend(table.filter(|nom| !nommes.contains(nom)).map(|nom| format!("bareme.json/taux/{} : aucune ligne ne nomme ce taux", nom)));
    fautes
}

fn nommes_dans<'v>(v: &'v Value, ou: &str, nommes: &mut HashSet<&'v str>, fautes: &mut Vec<String>) {
    match v {
        Value::String(s) => {
            nommes.insert(s);
        }
        Value::Array(l) => l.iter().enumerate().for_each(|(i, x)| nommes_dans(x, &format!("{}/{}", ou, i), nommes, fautes)),
        Value::Object(o) => {
            o.iter().for_each(|(k, x)| nommes_dans(x, &format!("{}/{}", ou, k), nommes, fautes));
        }
        _ => {}
    }
}
