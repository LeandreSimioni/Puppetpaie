//! UNE REPONSE EN TEXTE (`moteur route --texte`) : ce que l'ecran montre, une chose par ligne, avec ses noms, ses valeurs et
//! ses montants ; ce qui va ensemble tient sur la ligne, ce qui en depend se lit dessous, en retrait.
//!
//! Un geste s'ecrit avec sa commande, sa route et sa charge : la jouer, c'est cliquer ; le meme ne s'ecrit qu'une fois. Une
//! case s'ecrit avec sa cle, celle que ses changements renvoient.
//!
//! Aucune route n'a de texte a elle : les pieces de l'ecran ont chacune leur forme (une case, un geste, un rang, un
//! tableau, `crate::ecran`), et chacune s'ecrit ici d'une seule facon. Toute phrase d'une reponse se dit ; seul se tait ce
//! que `TUS` nomme : l'aide, ce qui sert au dessin, et ce que la reponse repete ailleurs.

use socle::ecriture::{json_en_ligne, Arbre};

/// Ce qui ne s'ecrit pas : l'aide et le survol, ce qui sert au dessin, et ce que la reponse dit ailleurs.
const TUS: [&str; 35] = [
    "adresse", "aide", "aides", "ajouter", "avance_dit", "brouillon", "categories", "categories_au_choix", "cles_sans_rubrique", "coche", "coches", "colonnes_de_ligne", "contrat_survol",
    "court", "fermer", "gestes_des_lignes", "i", "lacher", "lignes_neuves", "mots_communs", "non", "par_jour", "plusieurs_mois", "porte", "propose", "quoi", "reste", "routes_des_cartes", "salarie", "servi",
    "survol", "survol_dit", "telecharger", "vide_dit", "voir_plus",
];

/// Ce qui se lit meme d'un seul mot : un nom, un titre, un chemin.
const DITS: [&str; 10] = ["chemin", "dit", "mots", "nom", "note", "phrase", "pour_quoi", "sous_titre", "texte", "titre"];

/// Les valeurs d'un seul mot qui ne servent qu'au dessin ou a la page : une couleur, une largeur, un code que la ligne dit
/// deja en clair. Toute autre se dit sous sa cle.
const MUETS: [&str; 61] = [
    "a_remplir", "admis", "alignement", "ancre", "annee", "apres", "aujourdhui", "capturer", "chercher", "choisir", "cle", "colonne", "colonnes", "compte", "compte_texte", "conditions", "confirmer",
    "couleur", "depot", "en_capture", "en_case", "enregistrer", "est", "etape", "etat", "exemple", "fait", "famille", "forme", "format", "icone", "image", "jours", "largeur", "liste", "media",
    "nature", "ouvert", "partie", "pdf", "permissions", "piece", "place", "puis", "qui", "rang", "reduire", "reinitialiser", "retirer", "route", "rubrique", "se_vise", "sections", "service",
    "sorte", "taille", "total_cout", "total_net", "types", "vers", "bouton",
];

/// Le texte de `rendu`, l'ecran ou ce qu'un geste a fait.
pub(crate) fn de_l_ecran(rendu: &Arbre) -> String {
    ou_rien(|l| l.chose(rendu, 0))
}

/// Le texte du refus `refus` : sa phrase, et ce qu'il porte a part.
pub(crate) fn du_refus(refus: &Arbre) -> String {
    ou_rien(|l| if let Arbre::Table(t) = refus { l.refus(t, 0) })
}

fn ou_rien(ecrire: impl FnOnce(&mut Lignes)) -> String {
    let mut lignes = Lignes(Vec::new());
    ecrire(&mut lignes);
    if lignes.0.is_empty() { "Rien à lire ici ; sans --texte, la réponse entière.\n".to_string() } else { format!("{}\n", lignes.0.join("\n")) }
}

struct Lignes(Vec<String>);

type Table = [(String, Arbre)];

fn la<'a>(t: &'a Table, cle: &str) -> Option<&'a Arbre> {
    t.iter().find(|(k, _)| k == cle).map(|(_, v)| v).filter(|v| !vide(v))
}

fn vide(v: &Arbre) -> bool {
    match v {
        Arbre::Nul => true,
        Arbre::Texte(t) => t.trim().is_empty(),
        Arbre::Liste(l) => l.is_empty(),
        Arbre::Table(t) => t.is_empty(),
        Arbre::Booleen(_) | Arbre::Nombre(_) => false,
    }
}

/// Une phrase a des blancs, un montant aussi (« 166,75 € », son blanc est insecable) ; un code, un jour, une cle n'en ont
/// pas.
fn phrase(t: &str) -> bool {
    t.trim().contains(char::is_whitespace)
}

/// L'ARTICLE D'UNE CONVENTION OU MENE `v` : son KALIARTI, lu dans l'adresse de la page qui le montre (`/convention`,
/// `convention::adresse_de_l_article`).
fn article_cite(v: &Arbre) -> Option<&str> {
    let Arbre::Table(t) = v else { return None };
    let Some(Arbre::Texte(adresse)) = la(t, "adresse") else { return None };
    adresse.strip_prefix("/convention?")?.split('&').find_map(|c| c.strip_prefix("article="))
}

/// UN PASSAGE DU TEXTE D'UNE CONVENTION, a plat : ses morceaux bout a bout (`droit::texte_de_convention::MorceauDeConvention`).
fn a_plat(v: &Arbre) -> String {
    match v {
        Arbre::Liste(l) => bout_a_bout(l.iter().map(a_plat), " "),
        Arbre::Table(t) => match la(t, "texte") {
            Some(Arbre::Texte(m)) => m.trim().to_string(),
            _ => bout_a_bout(t.iter().map(|(_, v)| a_plat(v)), " "),
        },
        Arbre::Nul | Arbre::Booleen(_) | Arbre::Nombre(_) | Arbre::Texte(_) => String::new(),
    }
}

/// Une valeur seule, en mots : « oui », « 150 », les parties d'une case bout a bout.
fn mot(v: &Arbre) -> String {
    match v {
        Arbre::Nul => String::new(),
        Arbre::Booleen(b) => if *b { "oui" } else { "non" }.to_string(),
        Arbre::Nombre(t) | Arbre::Texte(t) => t.trim().to_string(),
        Arbre::Liste(l) => bout_a_bout(l.iter().map(mot), ", "),
        Arbre::Table(t) => bout_a_bout(t.iter().filter(|(k, _)| !TUS.contains(&k.as_str())).map(|(_, v)| mot(v)), " "),
    }
}

fn bout_a_bout(mots: impl Iterator<Item = String>, entre: &str) -> String {
    mots.filter(|m| !m.is_empty()).collect::<Vec<_>>().join(entre)
}

/// Une quantite, son nombre puis son unite : « 2 cachets ».
fn quantite(v: &Arbre) -> String {
    match v {
        Arbre::Table(t) => bout_a_bout(t.iter().map(|(unite, n)| match mot(n).as_str() {
            "1" => format!("1 {}", unite.trim_end_matches('s')),
            n => format!("{} {}", n, unite),
        }), ", "),
        autre => mot(autre),
    }
}

/// UNE CASE (`cle`, `libelle`, `forme`) : sa cle et son libelle, et ce qu'elle montre (le choix en mots, la valeur proposee si elle est
/// vide) ; `None` : elle est vide.
fn case(t: &Table) -> Option<(String, Option<String>)> {
    let (Some(cle), Some(libelle), Some(_)) = (la(t, "cle"), la(t, "libelle"), la(t, "forme")) else { return None };
    let nom = format!("{} ({})", mot(cle), mot(libelle));
    let Some(valeur) = la(t, "valeur").or_else(|| la(t, "prerempli")) else { return Some((nom, None)) };
    let choisi = match la(t, "choix") {
        Some(Arbre::Table(c)) => match la(c, "choisi") {
            Some(Arbre::Table(c)) => la(c, "libelle"),
            _ => None,
        },
        Some(Arbre::Liste(l)) => l.iter().find_map(|c| match c {
            Arbre::Table(c) if la(c, "code") == Some(valeur) => la(c, "libelle"),
            _ => None,
        }),
        _ => None,
    };
    let dit = la(t, "dit").map(|d| format!("({})", mot(d)));
    let montre = [Some(match choisi { Some(c) => mot(c), None => mot(valeur) }), dit];
    Some((nom, Some(bout_a_bout(montre.into_iter().flatten(), " "))))
}

/// UN GESTE (`route`, `charge`) : son bouton et sa commande, puis ce qu'il y faut ajouter : les cases a remplir, le champ ou
/// vont celles de l'ecran (`dans`), le mot de passe du logiciel ; et ce qui se dit sous lui.
fn geste(v: &Arbre) -> Option<String> {
    let Arbre::Table(t) = v else { return None };
    let (Some(route), Some((_, charge))) = (la(t, "route"), t.iter().find(|(k, _)| k == "charge")) else { return None };
    let bouton = la(t, "libelle").map(|l| format!("{} :", mot(l)));
    let charge = Some(charge).filter(|c| !vide(c)).map(json_en_ligne);
    let commande = bout_a_bout([bouton, Some(mot(route)), charge].into_iter().flatten(), " ");
    let cases = match la(t, "cases") {
        Some(Arbre::Liste(l)) => bout_a_bout(
            l.iter().filter_map(|c| match c {
                Arbre::Table(c) => Some(format!("{} ({})", mot(la(c, "cle")?), mot(la(c, "libelle")?))),
                _ => None,
            }),
            ", ",
        ),
        _ => String::new(),
    };
    let ajouts = [
        Some(cases).filter(|c| !c.is_empty()).map(|c| format!("à ajouter : {}", c)),
        la(t, "dans").map(|d| format!("les cases vont dans {}", mot(d))),
        la(t, "demande").map(|_| "le mot de passe du logiciel sera demandé".to_string()),
        la(t, "phrases").map(mot),
    ];
    let ajouts = bout_a_bout(ajouts.into_iter().flatten(), " ; ");
    Some(if ajouts.is_empty() { format!("→ {}", commande) } else { format!("→ {} [{}]", commande, ajouts) })
}

/// LE GESTE `g` DE LA LIGNE D'UN ENGAGEMENT (`etapes::DesFermees`) : sa charge, et l'`engagement` de la ligne.
fn geste_de_la_ligne(g: &Arbre, engagement: &Arbre) -> Arbre {
    let Arbre::Table(t) = g else { return g.clone() };
    let champ = |(cle, v): &(String, Arbre)| match (cle.as_str(), v) {
        ("charge", Arbre::Table(c)) => (cle.clone(), Arbre::Table(c.iter().cloned().chain([("engagement".to_string(), engagement.clone())]).collect())),
        _ => (cle.clone(), v.clone()),
    };
    Arbre::Table(t.iter().map(champ).collect())
}

/// La paie de l'engagement `sien`, parmi celles d'un mois (`paies`).
fn sa_paie<'a>(paies: &'a Arbre, sien: &Arbre) -> Option<&'a Arbre> {
    let Arbre::Liste(l) = paies else { return None };
    l.iter().find(|p| matches!(p, Arbre::Table(p) if la(p, "engagement") == Some(sien)))
}

/// UN MONTANT (`libelle`, `montant`) : « Net 232.30 € ».
fn montant(v: &Arbre) -> Option<String> {
    let Arbre::Table(t) = v else { return None };
    Some(format!("{} {} €", mot(la(t, "libelle")?), mot(la(t, "montant")?)))
}

/// CE QUI VA PAR DEUX : un choix d'une liste (« MUS010 : Musicien »), une valeur et son nom (« Heures : 312 »).
fn paire(t: &Table) -> Option<String> {
    let (nom, valeur) = match (la(t, "libelle"), la(t, "quoi")) {
        (Some(l), _) if t.iter().any(|(k, _)| k == "code") => (la(t, "code"), Some(l)),
        (Some(nom), _) | (None, Some(nom)) => (Some(nom), Some(la(t, "valeur")?)),
        (None, None) => return None,
    };
    Some(bout_a_bout([nom, valeur].into_iter().flatten().map(mot), " : "))
}

impl Lignes {
    fn dire(&mut self, retrait: usize, t: &str) {
        // Un texte de plusieurs lignes garde les siennes, au meme retrait.
        self.0.extend(t.lines().map(str::trim).filter(|l| !l.is_empty()).map(|l| format!("{}{}", "  ".repeat(retrait), l)));
    }

    fn chose(&mut self, v: &Arbre, retrait: usize) {
        match v {
            Arbre::Liste(l) => self.liste(l, retrait),
            Arbre::Table(t) => self.table(t, retrait),
            Arbre::Nul | Arbre::Booleen(_) | Arbre::Nombre(_) | Arbre::Texte(_) => {}
        }
    }

    /// Une liste : ses choses l'une sous l'autre, le nom d'un bloc dit une fois ; ses cases vides et ses montants chacun sur
    /// une ligne, puis ses gestes.
    fn liste(&mut self, l: &[Arbre], retrait: usize) {
        let (mut vides, mut montants, mut gestes, mut bloc) = (Vec::new(), Vec::new(), Vec::new(), None);
        for v in l {
            let t = match v {
                Arbre::Table(t) => t,
                Arbre::Texte(p) if phrase(p) => {
                    self.dire(retrait, p);
                    continue;
                }
                _ => continue,
            };
            if let Some((libelle, valeur)) = case(t) {
                match valeur {
                    Some(m) => self.dire(retrait, &format!("{} : {}", libelle, m)),
                    // Les lignes d'une carte se lisent dessous, chacune la sienne.
                    None if la(t, "forme") == Some(&Arbre::Texte("lignes".into())) => {}
                    None => vides.push(libelle),
                }
                if let Some(a) = la(t, "anomalie") {
                    self.dire(retrait + 1, &mot(a));
                }
            } else if let Some(g) = geste(v) {
                gestes.push(g);
            } else if let Some(m) = montant(v) {
                montants.push(m);
            } else if let Some(p) = paire(t) {
                self.dire(retrait, &p);
            } else {
                let sien = la(t, "bloc").map(mot);
                if let Some(b) = sien.as_ref().filter(|_| sien != bloc) {
                    self.dire(retrait, b);
                }
                self.table(t, retrait + usize::from(sien.is_some()));
                bloc = sien;
            }
        }
        if !vides.is_empty() {
            self.dire(retrait, &format!("Vides : {}", vides.join(", ")));
        }
        self.dire(retrait, &montants.join(" · "));
        for g in gestes {
            self.geste(retrait, &g);
        }
    }

    /// Un geste, dit une fois : le mois rend la meme carte par plusieurs de ses lectures.
    fn geste(&mut self, retrait: usize, g: &str) {
        if !self.0.iter().any(|l| l.trim_start() == g) {
            self.dire(retrait, g);
        }
    }

    /// Une chose : ce qu'elle dit, et son geste quand elle n'en a qu'un, sur sa ligne ; ce qu'elle porte dessous.
    fn table(&mut self, t: &Table, retrait: usize) {
        if let (Some(Arbre::Liste(colonnes)), Some(Arbre::Liste(rangees))) = (la(t, "colonnes"), la(t, "rangees")) {
            return self.tableau(t, colonnes, rangees, retrait);
        }
        if let (Some(Arbre::Table(des)), Some(Arbre::Liste(lignes))) = (la(t, "des_fermees"), la(t, "engagements")) {
            return self.engagements(des, lignes, retrait);
        }
        // Un tableau d'une convention, une rangee par ligne.
        if let Some(Arbre::Liste(rangees)) = la(t, "rangees") {
            let entete = match la(t, "entete") { Some(Arbre::Liste(l)) => l.as_slice(), _ => &[] };
            for r in entete.iter().chain(rangees) {
                let Arbre::Table(r) = r else { continue };
                if let Some(Arbre::Liste(cases)) = la(r, "cases") {
                    self.dire(retrait, &cases.iter().map(a_plat).collect::<Vec<_>>().join(" | "));
                }
            }
            return;
        }
        let (mut dits, mut gestes, mut dessous): (Vec<String>, Vec<String>, Vec<(&str, &Arbre)>) = (Vec::new(), Vec::new(), Vec::new());
        for (cle, v) in t.iter().filter(|(k, v)| !TUS.contains(&k.as_str()) && !vide(v)) {
            let neufs: Vec<String> = match (cle.as_str(), v) {
                ("bloc", _) => Vec::new(),
                // Le nom d'une etape : chacun de ses groupes le dit.
                ("nom", _) if la(t, "groupes").is_some() => Vec::new(),
                // Le mois qu'on a demande : il ne se dit que s'il est la reponse (`mois-a-ouvrir`).
                ("mois", Arbre::Texte(_)) => Vec::new(),
                // L'adresse d'une carte : ses gestes la portent.
                ("engagement", Arbre::Table(_)) => Vec::new(),
                // L'histoire des cases, sous une fiche : elle se lit par la route `historique`. Et les lectures d'un mois,
                // chacune dessous.
                ("historique", _) if la(t, "cases").is_some() => Vec::new(),
                ("pieces", _) if la(t, "lectures").is_some() => Vec::new(),
                // Une carte se met a jour sans son mois : le geste qui la change dit la carte et sa paie ; le mois se lit par
                // la route `mois`.
                ("etat_du_mois", _) if la(t, "carte").is_some() => Vec::new(),
                ("apercu", Arbre::Table(a)) if la(t, "carte").is_some() => {
                    match la(a, "resultat") {
                        Some(Arbre::Table(mois)) => dessous.extend(la(mois, "paies").and_then(|p| sa_paie(p, la(t, "engagement")?)).map(|p| ("paies", p))),
                        // Un mois qui se refuse dit pourquoi.
                        _ => dessous.push((cle, v)),
                    }
                    Vec::new()
                }
                // Une convention s'ouvre a l'article demande, et une recherche rend ce qu'elle trouve : son plan ne se lit que
                // de son debut.
                ("plan" | "article" | "source", _) if matches!(la(t, "recherche"), Some(Arbre::Table(r)) if la(r, "trouves").is_some()) => Vec::new(),
                ("plan" | "source", _) if matches!(la(t, "article"), Some(Arbre::Table(a)) if la(a, "precedent").is_some()) => Vec::new(),
                ("recherche", Arbre::Table(r)) => {
                    dessous.extend(la(r, "trouves").map(|x| ("trouves", x)));
                    Vec::new()
                }
                // Le texte d'un article, ligne a ligne.
                ("lignes", Arbre::Liste(l)) if l.iter().all(|x| matches!(x, Arbre::Liste(_))) => {
                    for ligne in l {
                        self.dire(retrait, &a_plat(ligne));
                    }
                    Vec::new()
                }
                // Le minimum d'une convention, et le SMIC qui passe par-dessus.
                ("minimum", Arbre::Table(m)) => vec![match la(m, "smic") {
                    Some(s) => bout_a_bout([Some(s), la(m, "apres"), la(m, "convention")].into_iter().flatten().map(mot), " "),
                    None => mot(v),
                }],
                // Les passages qu'une regle cite : leurs articles, chacun une fois.
                (_, Arbre::Liste(l)) if l.iter().all(|x| article_cite(x).is_some() && !matches!(x, Arbre::Table(x) if la(x, "charge").is_some())) => {
                    let mut cites: Vec<&str> = Vec::new();
                    for a in l.iter().filter_map(article_cite) {
                        if !cites.contains(&a) {
                            cites.push(a);
                        }
                    }
                    vec![cites.join(", ")]
                }
                // La boite du mot de passe : le geste qui la demande le dit.
                ("demande", Arbre::Table(_)) => Vec::new(),
                // Le mot du bouton qui ouvre un dossier de l'ordinateur : son chemin est dit.
                ("ouvrir", Arbre::Texte(_)) => Vec::new(),
                ("net_paye", _) => vec![format!("net {} €", mot(v))],
                ("montant", _) => vec![format!("{} €", mot(v))],
                ("quantite", _) => vec![quantite(v)],
                // Le rang d'une ligne de paie, que ses gestes renvoient.
                ("ligne", Arbre::Nombre(n)) if la(t, "quantite").is_some() => vec![format!("ligne {}", n)],
                ("taux", Arbre::Nombre(_) | Arbre::Texte(_)) if la(t, "quantite").is_some() => vec![format!("à {} €", mot(v))],
                ("pastille", Arbre::Table(p)) => la(p, "mots").map(mot).into_iter().collect(),
                ("quand", Arbre::Table(q)) => la(q, "titre").map(mot).into_iter().collect(),
                ("fait", Arbre::Table(f)) => vec![bout_a_bout(["jour", "heure", "qui"].into_iter().filter_map(|k| la(f, k).map(mot)), " ")],
                ("carres", Arbre::Liste(l)) => {
                    let carres = l.iter().filter_map(|c| match c { Arbre::Table(c) => Some(c), _ => None });
                    gestes.extend(carres.clone().flat_map(|c| c.iter().filter_map(|(_, v)| geste(v))));
                    carres.filter_map(|c| la(c, "phrase").map(mot)).collect()
                }
                (_, Arbre::Table(_)) => {
                    match geste(v) {
                        Some(g) => gestes.push(g),
                        None => dessous.push((cle, v)),
                    }
                    Vec::new()
                }
                (k, Arbre::Liste(l)) => {
                    if l.iter().all(|x| matches!(x, Arbre::Texte(_))) {
                        match l.iter().all(|x| phrase(&mot(x))) || DITS.contains(&k) {
                            true => l.iter().map(mot).collect(),
                            false if MUETS.contains(&k) => Vec::new(),
                            false => vec![format!("{} : {}", k, mot(v))],
                        }
                    } else {
                        dessous.push((cle, v));
                        Vec::new()
                    }
                }
                // « total_net_dit » nomme « total_net », un montant ; seul, il se lit tel quel.
                (k, Arbre::Texte(dit)) if k.ends_with("_dit") => {
                    let somme = k.strip_suffix("_dit").filter(|n| n.starts_with("total_")).and_then(|n| la(t, n));
                    vec![match somme {
                        Some(s) => format!("{} : {} €", dit, mot(s)),
                        None => dit.clone(),
                    }]
                }
                (k, Arbre::Texte(p)) if phrase(p) || DITS.contains(&k) || k == "libelle" => vec![mot(v)],
                // Une valeur d'un seul mot (un jour, un nombre, un numero) se dit sous sa cle, si la ligne ne l'a pas deja.
                (k, Arbre::Texte(_) | Arbre::Nombre(_)) => match MUETS.contains(&k) || dits.iter().any(|d| d.contains(&mot(v))) {
                    true => Vec::new(),
                    false => vec![format!("{} : {}", k, mot(v))],
                },
                _ => Vec::new(),
            };
            for n in neufs {
                // Le nom d'un fichier est deja dans son chemin.
                if !n.is_empty() && !dits.iter().any(|d| d.contains(&n)) {
                    dits.push(n);
                }
            }
        }
        if let Some(m) = la(t, "mois").filter(|_| retrait == 0 && dits.is_empty() && gestes.is_empty() && dessous.is_empty()) {
            dits.push(format!("mois : {}", mot(m)));
        }
        let vers = Arbre::Table(t.to_vec());
        dits.extend(article_cite(&vers).map(str::to_string));
        // Une ligne qui annonce son montant (« cas général : ») le dit a sa suite.
        let mut ici = bout_a_bout(dits.into_iter(), " — ").replace(" : — ", " : ");
        if gestes.len() == 1 && !ici.is_empty() {
            ici = bout_a_bout([ici, gestes.remove(0)].into_iter(), " ");
        }
        self.dire(retrait, &ici);
        let dedans = retrait + usize::from(!ici.is_empty());
        for (cle, v) in dessous {
            match (cle, v) {
                ("refus", Arbre::Table(r)) => self.refus(r, dedans),
                ("avertissement" | "confirmer", Arbre::Table(a)) => self.a_confirmer(a, dedans),
                // Une chose rangee sous son nom (un spectacle, un salarie), et non sous une cle.
                (nom, _) if nom.contains(|c: char| c.is_whitespace() || c.is_uppercase()) => {
                    self.dire(dedans, nom);
                    self.chose(v, dedans + 1);
                }
                _ => self.chose(v, dedans),
            }
        }
        for g in gestes {
            self.geste(dedans, &g);
        }
    }

    /// LES ENGAGEMENTS D'UN MOIS (`etapes::EtatParEngagement`), chaque ligne avec le geste qui ouvre sa carte.
    fn engagements(&mut self, des: &Table, lignes: &[Arbre], retrait: usize) {
        for l in lignes {
            let Arbre::Table(l) = l else { continue };
            let voir = la(des, "voir").zip(la(l, "engagement")).map(|(g, e)| ("voir".to_string(), geste_de_la_ligne(g, e)));
            self.table(&l.iter().cloned().chain(voir).collect::<Vec<_>>(), retrait);
        }
    }

    /// UN REFUS : sa phrase, et ce qu'il porte a part (`enveloppe::APart`) : un fichier, une cle, sous leur nom ; le reste, comme
    /// l'ecran.
    fn refus(&mut self, r: &Table, retrait: usize) {
        let dite: String = la(r, "phrase").map(mot).into_iter().collect();
        self.dire(retrait, &format!("Refus : {}", dite));
        let Some(Arbre::Table(a_part)) = la(r, "a_part") else { return };
        for (cle, v) in a_part.iter().filter(|(k, v)| k != "fermer" && !vide(v)) {
            match (cle.as_str(), v) {
                ("confirmer", Arbre::Table(a)) => self.a_confirmer(a, retrait + 1),
                (_, Arbre::Texte(_) | Arbre::Nombre(_) | Arbre::Booleen(_)) => {
                    if !dite.contains(&mot(v)) {
                        self.dire(retrait + 1, &format!("{} : {}", cle, mot(v)));
                    }
                }
                _ => match geste(v) {
                    Some(g) => self.dire(retrait + 1, &g),
                    None => self.chose(v, retrait + 1),
                },
            }
        }
    }

    /// CE QUI SE CONFIRME AVANT DE SE FAIRE (`crate::ecran::ConfirmerLeGeste`) : rien n'est ecrit ; ce que cela entraine, et la
    /// cle que la meme demande porte pour le faire. Un avertissement sans cle (celui d'une fiche) se lit comme l'ecran.
    fn a_confirmer(&mut self, a: &Table, retrait: usize) {
        self.dire(retrait, "Rien n'est écrit : à confirmer.");
        let (Some(cle), Some(oui)) = (la(a, "cle"), la(a, "oui")) else { return self.table(a, retrait) };
        let boite: Vec<(String, Arbre)> = a.iter().filter(|(k, _)| !["cle", "oui", "jour", "mot_de_passe"].contains(&k.as_str())).cloned().collect();
        self.table(&boite, retrait);
        if let Some(Arbre::Table(j)) = la(a, "jour") {
            let dit = bout_a_bout([la(j, "dit"), la(j, "libelle")].into_iter().flatten().map(mot), " — ");
            if let (Some(c), Some(p)) = (la(j, "cle"), la(j, "propose")) {
                self.dire(retrait + 1, &format!("{} : la même demande, avec \"{}\":\"{}\"", dit, mot(c), mot(p)));
            }
        }
        self.dire(retrait + 1, &format!("→ {} : la même demande, avec \"{}\":true", mot(oui), mot(cle)));
        self.dire(retrait + 1, &la(a, "mot_de_passe").map(mot).into_iter().collect::<String>());
    }

    /// Un tableau : son titre, ses colonnes, puis une ligne par rangee, chaque cellule derriere sa legende quand elle en a une.
    fn tableau(&mut self, t: &Table, colonnes: &[Arbre], rangees: &[Arbre], retrait: usize) {
        self.dire(retrait, &la(t, "titre").map(mot).into_iter().collect::<String>());
        let libelles = colonnes.iter().map(|c| match c {
            Arbre::Table(c) => la(c, "libelle").map(mot).into_iter().collect::<String>(),
            autre => mot(autre),
        });
        self.dire(retrait, &libelles.collect::<Vec<_>>().join(" | "));
        for r in rangees {
            let Arbre::Table(r) = r else { continue };
            let Some(Arbre::Liste(cellules)) = la(r, "cellules") else { continue };
            let legende = |i: usize| match la(r, "legendes") {
                Some(Arbre::Liste(l)) => l.get(i).map(mot),
                _ => None,
            };
            let ligne = cellules.iter().enumerate().map(|(i, c)| match legende(i).filter(|l| !l.is_empty()) {
                Some(l) => format!("{} : {}", l, mot(c)),
                None => mot(c),
            });
            self.dire(retrait, &ligne.collect::<Vec<_>>().join(" | "));
        }
    }
}
