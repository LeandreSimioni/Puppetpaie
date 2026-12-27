//! UNE REPONSE EN TEXTE (`moteur route --texte`) : la reponse meme que la page dessine, ecrite. Le moteur a tout decide ; ici,
//! une regle par sorte de piece, la meme quelle que soit la route (`atelier/AGENTS.md`, « La structure ») :
//!   - une CASE (`cle`, `libelle`, `forme`) : sa cle, son libelle, sa forme, ce qu'elle montre ;
//!   - une COCHE (`cle` quand elle en a une, `libelle`, `cochee`) : sa cle, son libelle, oui ou non ;
//!   - un CHOIX (`code`, `libelle`) : ce qui s'ecrit, et ses mots ;
//!   - un GESTE (`route`, `charge`) : son bouton et sa commande : la jouer, c'est cliquer ;
//!   - un TABLEAU (`rangees`) : une ligne par rangee ;
//!   - un PASSAGE d'un texte mis en forme : ses mots a la suite ;
//!   - UN REFUS, et CE QUI SE CONFIRME ;
//!   - toute autre chose : sa couleur, qui est son etat, puis ce qu'elle dit, et ce qu'elle porte dessous.
//! Une phrase se dit seule ; une valeur se dit sous sa cle. Vide et non ne s'ecrivent pas. Ne manque que la mise en page
//! (`MISE_EN_PAGE`).

use socle::ecriture::{json_en_ligne, Arbre};

/// Ou une piece se pose, et de quelle largeur : rien de cela ne se lit. Ce qui ne parle qu'a la page (la forme d'un bouton, ce
/// qu'elle bouge apres un clic) le dit dans son nom (`POUR_LA_PAGE`).
const MISE_EN_PAGE: [&str; 7] = ["a_droite", "alignement", "alignement_vertical", "colonne", "discrete", "largeur", "place"];

/// Le debut du nom d'une cle qui ne parle qu'a la page (`page_ensuite`, `page_fait`, `page_rang`).
const POUR_LA_PAGE: &str = "page_";

/// Ce qu'une rangee dit de son dessin (un titre, un total, une ligne), en plus.
const DESSIN_D_UNE_RANGEE: [&str; 4] = ["cellules", "cases", "legendes", "sorte"];

/// Un texte d'un seul tenant plus long que cela est un fichier (une image, un PDF en base 64) : sa taille se dit.
const UN_FICHIER: usize = 1000;

/// Le texte de `rendu`, l'ecran ou ce qu'un geste a fait.
pub(crate) fn de_l_ecran(rendu: &Arbre) -> String {
    let mut l = Lignes(Vec::new());
    l.chose(rendu, 0);
    if l.0.is_empty() { "Rien à montrer.\n".to_string() } else { l.en_texte() }
}

/// Le texte du refus `refus` : sa phrase, et ce qu'il porte a part.
pub(crate) fn du_refus(refus: &Arbre) -> String {
    let mut l = Lignes(Vec::new());
    if let Arbre::Table(t) = refus {
        l.refus(t, 0);
    }
    l.en_texte()
}

type Table = [(String, Arbre)];

fn la<'a>(t: &'a Table, cle: &str) -> Option<&'a Arbre> {
    t.iter().find(|(k, _)| k == cle).map(|(_, v)| v).filter(|v| !vide(v))
}

/// Vide, ou non.
fn vide(v: &Arbre) -> bool {
    match v {
        Arbre::Nul | Arbre::Booleen(false) => true,
        Arbre::Texte(t) => t.trim().is_empty(),
        Arbre::Liste(l) => l.iter().all(vide),
        Arbre::Table(t) => t.iter().all(|(_, v)| matches!(v, Arbre::Nul)),
        Arbre::Booleen(true) | Arbre::Nombre(_) => false,
    }
}

fn seule(v: &Arbre) -> bool {
    !matches!(v, Arbre::Liste(_) | Arbre::Table(_))
}

/// Une phrase, un nom se disent d'eux-memes : des lettres et un blanc, ou une majuscule suivie d'une minuscule. Un code, un
/// jour, un nombre, un montant (« 166,75 € ») a besoin de sa cle.
fn se_dit(t: &str) -> bool {
    let mut lettres = t.trim().chars();
    t.trim().contains(char::is_whitespace) && t.contains(char::is_alphabetic) || lettres.next().is_some_and(char::is_uppercase) && lettres.next().is_some_and(char::is_lowercase)
}

/// Une valeur seule, en mots.
fn mot(v: &Arbre) -> String {
    match v {
        Arbre::Booleen(b) => if *b { "oui" } else { "non" }.to_string(),
        Arbre::Texte(t) if t.len() > UN_FICHIER && !t.contains(char::is_whitespace) => format!("(un fichier, {} caractères)", t.len()),
        Arbre::Nombre(t) | Arbre::Texte(t) => t.trim().to_string(),
        Arbre::Nul | Arbre::Liste(_) | Arbre::Table(_) => json_en_ligne(v),
    }
}

/// La valeur `v` rangee sous `cle`, dite.
fn sous_sa_cle(cle: &str, v: &Arbre) -> String {
    match v {
        Arbre::Booleen(_) => cle.to_string(),
        Arbre::Texte(t) if se_dit(t) => mot(v),
        _ => format!("{} : {}", cle, mot(v)),
    }
}

/// CE QUI SE RENVOIE TEL QUEL (l'adresse d'une carte, une quantite) : des valeurs sous leurs cles, sans une phrase.
fn se_renvoie(v: &Arbre) -> bool {
    match v {
        Arbre::Table(t) => t.iter().all(|(k, v)| k != "ok" && k != "couleur" && se_renvoie(v)),
        Arbre::Texte(t) => !t.contains(char::is_whitespace) && !se_dit(t),
        Arbre::Liste(l) => l.iter().all(se_renvoie),
        Arbre::Nul | Arbre::Booleen(_) | Arbre::Nombre(_) => true,
    }
}

/// UN PASSAGE D'UN TEXTE MIS EN FORME (`droit::texte_de_convention`) : ses morceaux, chacun son texte et ses styles.
fn passage(v: &Arbre) -> Option<String> {
    let Arbre::Liste(l) = v else { return None };
    l.iter()
        .map(|m| match m {
            Arbre::Table(m) if m.iter().all(|(k, _)| k == "texte" || k == "styles") => match la(m, "texte") {
                Some(Arbre::Texte(t)) => Some(t.as_str()),
                _ => None,
            },
            _ => None,
        })
        .collect::<Option<Vec<_>>>()
        .map(|m| m.concat())
}

/// Tout ce que `v` dit, a la suite : la cellule d'un tableau.
fn a_la_suite(v: &Arbre) -> String {
    let mut l = Lignes(Vec::new());
    if vide(v) { String::new() } else if seule(v) { mot(v) } else {
        l.chose(v, 0);
        l.0.iter().map(|l| l.trim()).collect::<Vec<_>>().join(" ")
    }
}

/// L'ADRESSE D'UNE ROUTE (`/convention?idcc=3090&article=KALIARTI…`) EST UN GESTE : la route, et sa charge. Celle d'un fichier
/// n'en est pas un.
fn geste_de_l_adresse(adresse: &str) -> Option<String> {
    let (route, charge) = adresse.strip_prefix('/')?.split_once('?')?;
    let route = crate::catalogue::Route::lire(route)?;
    let charge = charge.split('&').filter_map(|c| c.split_once('=')).map(|(k, v)| (k.to_string(), Arbre::Texte(socle::html::sans_pourcent(v)))).collect();
    Some(format!("→ {} {}", route.nom(), json_en_ligne(&Arbre::Table(charge))))
}

/// UN GESTE : son bouton, sa route et sa charge.
fn geste(t: &Table) -> Option<String> {
    let (route, (_, charge)) = (la(t, "route")?, t.iter().find(|(k, _)| k == "charge")?);
    let bouton = la(t, "libelle").map(|l| format!("{} : ", mot(l))).into_iter().collect::<String>();
    let charge = if vide(charge) { String::new() } else { format!(" {}", json_en_ligne(charge)) };
    Some(format!("→ {}{}{}", bouton, mot(route), charge))
}

/// UN CHOIX : ce qui s'ecrit, et ses mots.
fn choix(t: &Table) -> Option<String> {
    let (code, libelle) = (mot(la(t, "code")?), mot(la(t, "libelle")?));
    Some(if code == libelle { code } else { format!("{} — {}", code, libelle) })
}

/// UNE CASE : sa cle, son libelle et sa forme, et ce qu'elle montre (la valeur, et le choix en mots) ; « non » est une reponse.
fn case(t: &Table) -> Option<String> {
    let (cle, libelle, forme) = (la(t, "cle")?, la(t, "libelle")?, la(t, "forme")?);
    let choisi = match la(t, "choix") {
        Some(Arbre::Table(c)) => match la(c, "choisi") {
            Some(Arbre::Table(c)) => la(c, "libelle"),
            _ => None,
        },
        _ => None,
    };
    let valeur = t.iter().find(|(k, v)| k == "valeur" && (matches!(v, Arbre::Booleen(_)) || !vide(v))).map(|(_, v)| v);
    let valeur = [valeur, choisi].into_iter().flatten().map(mot).collect::<Vec<_>>().join(" — ");
    Some(format!("{} ({}, {}) : {}", mot(cle), mot(libelle), mot(forme), if valeur.is_empty() { "vide" } else { &valeur }))
}

/// UNE COCHE : celle d'un bloc (`crate::ecran::CocheDUnBloc` : sa cle, son libelle), ou celle qui porte son changement
/// et n'a pas de cle (`crate::mois::CaseDeLaFacture`), et si elle est cochee ; « non » est une reponse.
fn coche(t: &Table) -> Option<String> {
    let (libelle, cochee) = (mot(la(t, "libelle")?), t.iter().find(|(k, _)| k == "cochee").map(|(_, v)| mot(v))?);
    Some(match la(t, "cle") {
        Some(cle) => format!("{} ({}) : {}", mot(cle), libelle, cochee),
        None => format!("{} : {}", libelle, cochee),
    })
}

struct Lignes(Vec<String>);

impl Lignes {
    fn en_texte(&self) -> String {
        format!("{}\n", self.0.join("\n"))
    }

    /// Un texte de plusieurs lignes garde les siennes, au meme retrait.
    fn dire(&mut self, retrait: usize, t: &str) {
        self.0.extend(t.lines().map(str::trim).filter(|l| !l.is_empty()).map(|l| format!("{}{}", "  ".repeat(retrait), l)));
    }

    fn chose(&mut self, v: &Arbre, retrait: usize) {
        match v {
            Arbre::Table(t) => self.table(t, retrait),
            Arbre::Liste(l) => match passage(v) {
                Some(p) => self.dire(retrait, &p),
                None => l.iter().filter(|x| !vide(x)).for_each(|x| self.chose(x, retrait)),
            },
            _ => self.dire(retrait, &mot(v)),
        }
    }

    fn table(&mut self, t: &Table, retrait: usize) {
        // Une reponse dans une reponse (une lecture que l'ecran porte) : ce qu'elle rend, ou son refus.
        if let Some((_, Arbre::Booleen(_))) = t.iter().find(|(k, _)| k == "ok") {
            return match (la(t, "resultat"), la(t, "refus")) {
                (Some(r), _) => self.chose(r, retrait),
                (None, Some(Arbre::Table(r))) => self.refus(r, retrait),
                _ => {}
            };
        }
        if let (Some(Arbre::Texte(_)), Some(Arbre::Texte(_))) = (la(t, "cle"), la(t, "oui")) {
            return self.a_confirmer(t, retrait);
        }
        // Ce que la piece dit d'elle-meme en tete, et les cles qui y sont dites.
        let (tete, dites): (Option<String>, &[&str]) = match (geste(t), case(t).or_else(|| coche(t)), choix(t)) {
            (Some(g), _, _) => (Some(g), &["route", "charge", "libelle"]),
            (None, Some(c), _) => (Some(c), &["cle", "libelle", "forme", "valeur", "choisi", "cochee"]),
            (None, None, Some(c)) => (Some(c), &["code", "libelle"]),
            (None, None, None) => (None, &[]),
        };
        // La liste d'une case, a cote d'elle : son choix y est deja dit.
        let liste = la(t, "choix").filter(|_| dites.contains(&"valeur")).and_then(|c| match c { Arbre::Table(c) => Some(c), _ => None });
        let portees = t.iter().filter(|(k, _)| k != "choix" || liste.is_none()).chain(liste.into_iter().flatten());
        let (mut dits, mut gestes, mut dessous): (Vec<String>, Vec<&Table>, Vec<(&str, &Arbre)>) = (tete.into_iter().collect(), Vec::new(), Vec::new());
        for (cle, v) in portees.filter(|(k, v)| !vide(v) && !dites.contains(&k.as_str()) && !MISE_EN_PAGE.contains(&k.as_str()) && !k.starts_with(POUR_LA_PAGE)) {
            let dit = match v {
                Arbre::Texte(c) if cle == "couleur" => {
                    dits.insert(0, c.clone());
                    continue;
                }
                Arbre::Texte(a) if cle == "adresse" => match geste_de_l_adresse(a) { Some(g) => g, None => sous_sa_cle(cle, v) },
                Arbre::Liste(l) if l.iter().all(seule) => match l.iter().all(|x| matches!(x, Arbre::Texte(x) if se_dit(x))) {
                    true => l.iter().map(mot).collect::<Vec<_>>().join(" — "),
                    false => format!("{} : {}", cle, l.iter().map(mot).collect::<Vec<_>>().join(", ")),
                },
                Arbre::Table(g) if geste(g).is_some() => {
                    gestes.push(g);
                    continue;
                }
                Arbre::Table(_) if se_renvoie(v) => format!("{} : {}", cle, json_en_ligne(v)),
                Arbre::Liste(_) | Arbre::Table(_) => {
                    dessous.push((cle, v));
                    continue;
                }
                _ => sous_sa_cle(cle, v),
            };
            if !dits.contains(&dit) {
                dits.push(dit);
            }
        }
        self.dire(retrait, &dits.join(" — "));
        let dedans = retrait + usize::from(!dits.is_empty());
        for (cle, v) in dessous {
            match (cle, v) {
                ("refus", Arbre::Table(r)) => self.refus(r, dedans),
                ("rangees", Arbre::Liste(l)) => self.rangees(l, dedans),
                ("entete", Arbre::Liste(l)) => self.rangees(l, dedans),
                // Une chose rangee sous un nom (un spectacle, un salarie), et non sous une cle.
                (nom, _) if se_dit(nom) => {
                    self.dire(dedans, nom);
                    self.chose(v, dedans + 1);
                }
                _ => self.chose(v, dedans),
            }
        }
        for g in gestes {
            self.table(g, dedans);
        }
    }

    /// LES RANGEES D'UN TABLEAU, une par ligne : ses cellules, chacune derriere sa legende quand elle en a une ; puis ce que la
    /// rangee porte d'autre.
    fn rangees(&mut self, rangees: &[Arbre], retrait: usize) {
        for r in rangees {
            let Arbre::Table(r) = r else { continue };
            let (cellules, legendes) = (la(r, "cellules").or_else(|| la(r, "cases")), la(r, "legendes"));
            if let Some(Arbre::Liste(cellules)) = cellules {
                let legende = |i: usize| match legendes {
                    Some(Arbre::Liste(l)) => l.get(i).filter(|l| !vide(l)).map(|l| format!("{} : ", mot(l))),
                    _ => None,
                };
                let ligne = cellules.iter().enumerate().map(|(i, c)| format!("{}{}", legende(i).into_iter().collect::<String>(), a_la_suite(c)));
                self.dire(retrait, &ligne.collect::<Vec<_>>().join(" | "));
            }
            let reste: Vec<(String, Arbre)> = r.iter().filter(|(k, _)| !DESSIN_D_UNE_RANGEE.contains(&k.as_str())).cloned().collect();
            self.table(&reste, retrait + 1);
        }
    }

    /// UN REFUS : sa phrase, et ce qu'il porte a part. Celui qui se confirme est une question : ses encarts la disent.
    fn refus(&mut self, r: &Table, retrait: usize) {
        if let Some(Arbre::Table(c)) = la(r, "a_part").and_then(|a| if let Arbre::Table(a) = a { la(a, "confirmer") } else { None }) {
            return self.a_confirmer(c, retrait);
        }
        self.dire(retrait, &format!("Refus : {}", la(r, "phrase").map(mot).into_iter().collect::<String>()));
        for v in ["selon", "a_part"].into_iter().filter_map(|k| la(r, k)) {
            self.chose(v, retrait + 1);
        }
    }

    /// CE QUI SE CONFIRME AVANT DE SE FAIRE (`crate::ecran::ConfirmerLeGeste`) : rien n'est ecrit ; ce que cela entraine, et la
    /// cle que la meme demande porte pour le faire.
    fn a_confirmer(&mut self, a: &Table, retrait: usize) {
        self.dire(retrait, "Rien n'est écrit : à confirmer.");
        let reste: Vec<(String, Arbre)> = a.iter().filter(|(k, _)| !["cle", "oui", "valeur"].contains(&k.as_str())).cloned().collect();
        self.table(&reste, retrait);
        if let (Some(cle), Some(oui)) = (la(a, "cle"), la(a, "oui")) {
            let valeur = match la(a, "valeur") {
                Some(v) => json_en_ligne(v),
                None => "true".to_string(),
            };
            self.dire(retrait + 1, &format!("→ {} : la même demande, avec \"{}\":{}", mot(oui), mot(cle), valeur));
        }
    }
}
