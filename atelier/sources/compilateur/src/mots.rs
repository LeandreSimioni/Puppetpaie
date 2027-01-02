//! LES MOTS D'UNE PHRASE : le decoupage, et l'accord d'un mot avec celui du vocabulaire.

/// Une duree en heures, en jours ou en mois : une semaine en a sept, une annee douze. Un mois ne se compte pas en jours : c'est un texte qui le dit.
pub fn duree(mot: &str) -> Option<(&'static str, u8)> {
    match mot {
        "minute" => Some(("minute", 1)),
        "heure" => Some(("minute", 60)),
        "jour" => Some(("jour", 1)),
        "semaine" => Some(("jour", 7)),
        "mois" => Some(("mois", 1)),
        "trimestre" => Some(("mois", 3)),
        "semestre" => Some(("mois", 6)),
        "an" | "année" => Some(("mois", 12)),
        _ => None,
    }
}

/// Le rang d'un article insere : « 239 quater D », « 182 A bis ».
const RANGS: [&str; 20] = [
    "bis", "ter", "quater", "quinquies", "sexies", "septies", "octies", "nonies", "decies", "undecies", "duodecies", "terdecies", "quaterdecies", "quindecies", "sexdecies", "septdecies", "octodecies", "novodecies", "vicies", "unvicies",
];

/// Combien de signes fait le rang qui suit un numero : « quater », « quater D », « A bis ».
fn rang(suite: &str) -> usize {
    let mut longueur = 0;
    let mut un_rang = false;
    for m in suite.split_inclusive([' ', '\u{a0}']).skip(1).take(3) {
        let mot = m.trim_end().trim_end_matches([',', '.', ';', ')']);
        let lettre = mot.len() == 1 && mot.chars().all(|c| c.is_ascii_uppercase());
        if !lettre && !RANGS.contains(&mot) || un_rang && !lettre {
            break;
        }
        un_rang |= !lettre;
        longueur += 1 + mot.chars().count();
        if mot.len() < m.trim_end().len() {
            break;
        }
    }
    if un_rang { longueur } else { 0 }
}

/// Un mot qui dit l'annee : « une année », « son montant annuel ».
pub(crate) fn annee(mot: &str) -> bool {
    ["année", "annuel", "annuellement"].contains(&mot)
}

/// Un morceau de la phrase, et sa place dans elle (en octets).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Morceau {
    pub mot: String,
    pub debut: usize,
    pub fin: usize,
}

/// Les contractions et les elisions : un morceau ecrit, les mots qu'il dit.
const CONTRACTIONS: [(&str, &[&str]); 25] = [
    ("du", &["de", "le"]), ("des", &["de", "le"]), ("au", &["à", "le"]), ("aux", &["à", "le"]),
    ("l'", &["le"]), ("la", &["le"]), ("les", &["le"]), ("d'", &["de"]), ("n'", &["ne"]), ("s'", &["se"]),
    ("qu'", &["que"]), ("c'", &["ce"]), ("puisqu'", &["puisque"]), ("desdits", &["de", "ledit"]), ("lorsqu'", &["lorsque"]), ("une", &["un"]), ("euros", &["€"]),
    ("auquel", &["à", "lequel"]), ("auxquels", &["à", "lequel"]), ("auxquelles", &["à", "lequel"]), ("duquel", &["de", "lequel"]),
    ("desquels", &["de", "lequel"]), ("desquelles", &["de", "lequel"]), ("dudit", &["de", "ledit"]), ("desdites", &["de", "ledit"]),
];

/// CE QUI S'ECRIT EN ABREGE, et les mots entiers : le point qui abrege ne finit pas la phrase.
const ABREGES: [(&str, &[&str]); 16] = [
    ("c. trav.", &["code", "de", "le", "travail"]), ("c. séc. soc.", &["code", "de", "le", "sécurité", "sociale"]), ("c. com.", &["code", "de", "commerce"]),
    ("art.", &["le", "article"]), ("§§", &["le", "paragraphe"]), ("§", &["le", "paragraphe"]), ("al.", &["le", "alinéa"]), ("ann.", &["le", "annexe"]),
    ("chap.", &["le", "chapitre"]), ("sect.", &["le", "section"]), ("cf.", &["voir"]), ("cf", &["voir"]), ("et suiv.", &["et", "suivant"]), ("et s.", &["et", "suivant"]),
    ("réf.", &["référence"]), ("p. ex.", &["par", "exemple"]),
];

/// L'abrege ecrit ici, et sa longueur en signes.
fn abrege(t: &[(usize, char)], i: usize) -> Option<(&'static [&'static str], usize)> {
    let avant = i.checked_sub(1).and_then(|k| t.get(k)).is_none_or(|(_, c)| !c.is_alphanumeric());
    let lit = |x: &str| x.chars().enumerate().all(|(k, c)| t.get(i + k).is_some_and(|(_, d)| if c == ' ' { d.is_whitespace() } else { d.to_lowercase().eq([c]) }));
    let fini = |x: &str| !x.ends_with(char::is_alphabetic) || t.get(i + x.chars().count()).is_none_or(|(_, c)| !c.is_alphanumeric());
    ABREGES.iter().find(|(x, _)| avant && lit(x) && fini(x)).map(|(x, mots)| (*mots, x.chars().count()))
}

/// « II-B-3 », « BOI-TPS-TS-20-30 » : le numero d'une partie d'un texte, ou d'un texte.
pub(crate) fn est_un_repere(mot: &str) -> bool {
    let mut parts = mot.split('-');
    let tete = parts.next().unwrap_or_default();
    let romain = !tete.is_empty() && tete.chars().all(|c| "ivx".contains(c));
    let suite: Vec<&str> = parts.collect();
    let court = |p: &&str| !p.is_empty() && (p.chars().all(|c| c.is_ascii_digit()) || p.len() == 1);
    !suite.is_empty() && (tete == "boi" || romain && suite.iter().all(|p| court(&p)))
}

fn chiffre_ou_blanc(t: &[(usize, char)], i: usize) -> bool {
    // Un blanc entre deux groupes de chiffres est dans le nombre : « 17 275 ».
    let trois = (1..=3).all(|k| t.get(i + k).is_some_and(|(_, c)| c.is_ascii_digit()));
    let quatrieme = t.get(i + 4).is_some_and(|(_, c)| c.is_ascii_digit());
    trois && !quatrieme
}

pub fn decoupe(phrase: &str) -> Vec<Morceau> {
    let t: Vec<(usize, char)> = phrase.char_indices().collect();
    let place = |i: usize| match t.get(i) {
        Some((o, _)) => *o,
        None => phrase.len(),
    };
    let mut dits = Vec::new();
    let mut i = 0;
    while let Some((_, c)) = t.get(i).copied() {
        let depart = i;
        i += 1;
        if c.is_whitespace() || "«»\"“”".contains(c) {
            continue;
        }
        if let Some((mots, n)) = abrege(&t, depart) {
            i = depart + n;
            // « du § 1er », « a l'art. 5 » : l'article est deja dit.
            let deja = dits.last().is_some_and(|m: &Morceau| m.mot == "le");
            dits.extend(mots.iter().skip(usize::from(deja && mots[0] == "le")).map(|m| Morceau { mot: (*m).to_string(), debut: place(depart), fin: place(i) }));
            continue;
        }
        // Un numero d'article : « L. 241-3 ».
        if matches!(c, 'L' | 'R' | 'D') {
            let suite: String = t[i..].iter().map(|(_, d)| *d).collect();
            let apres = suite.trim_start_matches(['.', ' ', '\u{a0}']);
            let chiffres = apres.chars().take_while(|d| d.is_ascii_digit() || *d == '-').count();
            if apres.len() < suite.len() && apres.starts_with(|d: char| d.is_ascii_digit()) {
                i += suite.chars().count() - apres.chars().count() + chiffres;
                let numero: String = apres.chars().take(chiffres).collect();
                let n = rang(&t[i..].iter().map(|(_, d)| *d).collect::<String>());
                let rang: String = t[i..i + n].iter().map(|(_, d)| *d).filter(|d| !d.is_whitespace()).collect();
                i += n;
                dits.push(Morceau { mot: format!("{}.{}{}", c, numero.trim_end_matches('-'), rang), debut: place(depart), fin: place(i) });
                continue;
            }
        }
        if c.is_ascii_digit() {
            while let Some((_, d)) = t.get(i).copied() {
                let suit = t.get(i + 1).is_some_and(|(_, n)| n.is_ascii_digit());
                match d {
                    _ if d.is_ascii_digit() => i += 1,
                    ',' | '.' if suit => i += 1,
                    // « 6241-1-1 », un numero d'article sans sa lettre.
                    '-' if suit => i += 1,
                    _ if d.is_whitespace() && chiffre_ou_blanc(&t, i) => i += 1,
                    _ => break,
                }
            }
            i += rang(&t[i..].iter().map(|(_, d)| *d).collect::<String>());
        } else if c.is_alphabetic() {
            while t.get(i).is_some_and(|(_, d)| d.is_alphanumeric() || *d == '-') {
                i += 1;
            }
            if t.get(i).is_some_and(|(_, d)| matches!(d, '\'' | '’')) {
                i += 1;
            }
        }
        let (debut, fin) = (place(depart), place(i));
        // « En vigueur · depuis le 1er mai » : le point mediant separe comme un point.
        let ecrit: String = t[depart..i].iter().filter(|(_, d)| !d.is_whitespace()).flat_map(|(_, d)| d.to_lowercase()).collect::<String>().replace('’', "'").replace('·', ".");
        // « A compter du » : la capitale a perdu son accent.
        let au_debut = phrase[..debut].trim_end().chars().last().is_none_or(|c| ".:;°".contains(c));
        let ecrit = if au_debut && &phrase[debut..fin] == "A" { "à".to_string() } else { ecrit };
        // « s'il a travaille » : si il a travaille.
        if ["il", "ils"].contains(&ecrit.as_str()) {
            if let Some(si) = dits.last_mut().filter(|m| m.mot == "se" && phrase[m.debut..m.fin].ends_with(['\'', '’'])) {
                si.mot = "si".to_string();
            }
        }
        // « livre Ier » : le numero, puis ce qui en fait un rang.
        if let Some(chiffre) = ecrit.strip_suffix("er").filter(|c| !c.is_empty() && c.chars().all(|c| "ivx".contains(c)) && phrase[debut..fin].starts_with(|c: char| c.is_uppercase())) {
            dits.extend([chiffre, "er"].map(|m| Morceau { mot: m.to_string(), debut, fin }));
            continue;
        }
        match CONTRACTIONS.iter().find(|(e, _)| *e == ecrit) {
            Some((_, mots)) => dits.extend(mots.iter().map(|m| Morceau { mot: (*m).to_string(), debut, fin })),
            None => dits.push(Morceau { mot: ecrit, debut, fin }),
        }
    }
    dits
}

/// Une forme d'adjectif ou de participe : au feminin, quand elle l'est ; rien, quand la forme ne le dit pas.
pub fn au_feminin(mot: &str, ecrit: &str) -> Option<bool> {
    let seul = match ecrit.strip_suffix('s') {
        Some(s) if !mot.ends_with('s') => s,
        _ => ecrit,
    };
    if mot.ends_with('e') || !s_accorde(mot, ecrit) {
        return None;
    }
    Some(seul != mot && !ecrit.ends_with("aux"))
}

/// Un mot du vocabulaire, tel que la phrase l'ecrit : un verbe se conjugue, un nom prend le pluriel, le reste s'accorde.
pub fn s_ecrit(nature: &str, mot: &str, ecrit: &str) -> bool {
    match nature {
        "verbe" => mot == ecrit || se_conjugue(mot, ecrit),
        "participe-présent" => mot == ecrit,
        // « date » n'est pas « dat » au feminin, « debute » n'est pas un « debut ».
        "nom" => s_accorde(mot, ecrit) && !["e", "es"].iter().any(|f| !mot.ends_with(['é', 'i']) && !mot.ends_with("ant") && ecrit == format!("{}{}", mot, f)),
        _ => s_accorde(mot, ecrit),
    }
}

/// « effectue » est « effectuer » conjugue a la troisieme personne : le premier groupe. Les autres verbes disent leurs formes.
fn se_conjugue(infinitif: &str, ecrit: &str) -> bool {
    let Some(radical) = infinitif.strip_suffix("er") else { return false };
    // « exerce » et « exerçait », « engage » et « engageait », « paie » et « payer », « cede » et « ceder ».
    let muet = |r: &str| {
        let mut lettres: Vec<char> = r.chars().collect();
        if let Some(l) = lettres.len().checked_sub(2).and_then(|i| lettres.get_mut(i)).filter(|l| matches!(l, 'e' | 'é')) {
            *l = 'è';
        }
        match r.strip_suffix('y') {
            Some(debut) => format!("{}i", debut),
            None => lettres.into_iter().collect(),
        }
    };
    let doux = match radical.strip_suffix('c') {
        Some(debut) => format!("{}ç", debut),
        None if radical.ends_with('g') => format!("{}e", radical),
        None => radical.to_string(),
    };
    let double = radical.chars().last().filter(|l| matches!(l, 'l' | 't')).map(|l| format!("{}{}", radical, l));
    let finit = |r: &str, fins: &[&str]| ecrit.strip_prefix(r).is_some_and(|f| fins.contains(&f));
    let muettes = ["e", "ent", "era", "eront", "erait", "eraient"];
    [Some(radical.to_string()), Some(muet(radical)), double].iter().flatten().any(|r| finit(r, &muettes)) || finit(&doux, &["a", "ait", "aient"]) || finit(radical, &["ez"])
}

/// « ouvrés » est « ouvré » accorde : le feminin et le pluriel reguliers.
pub fn s_accorde(mot: &str, ecrit: &str) -> bool {
    if mot == ecrit {
        return true;
    }
    // « de » n'est pas « d » au feminin : une lettre ne s'accorde pas.
    if mot.chars().nth(1).is_none() {
        return false;
    }
    let sur = |fin: &str, autres: &[&str]| mot.strip_suffix(fin).is_some_and(|r| autres.iter().any(|a| ecrit.strip_prefix(r) == Some(a)));
    ecrit.strip_prefix(mot).is_some_and(|r| ["s", "e", "es", "x"].contains(&r))
        || sur("al", &["aux"])
        || sur("el", &["elle", "elles"])
        || sur("eur", &["rice", "rices", "euse", "euses"])
        || sur("teur", &["trice", "trices"])
        || sur("if", &["ive", "ives"])
        || sur("ier", &["ière", "ières"])
        || sur("eux", &["euse", "euses"])
        || sur("ien", &["ienne", "iennes"])
        || sur("e", &["es"])
}
