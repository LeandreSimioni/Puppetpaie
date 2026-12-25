//! UNE REPONSE EN TEXTE (`moteur route --texte`) : ce que l'ecran montre, une chose par ligne, avec ses noms, ses valeurs et
//! ses montants ; ce qui va ensemble tient sur la ligne, ce qui en depend se lit dessous, en retrait.
//!
//! Aucune route n'a de texte a elle : les pieces de l'ecran ont chacune leur forme (une case, un geste, un rang, un
//! tableau, `crate::ecran`), et chacune s'ecrit ici d'une seule facon. Ce qui ne se voit pas a l'ecran (une charge, les
//! choix d'une liste, l'aide d'une case) ne s'ecrit pas : la reponse en JSON le porte.

use socle::ecriture::Arbre;

/// Ce qui ne s'ecrit pas : ce qu'un geste renvoie, ce qui s'ouvre ou se choisit, ce qui sert au dessin, et ce que la reponse
/// repete ailleurs.
const TUS: [&str; 34] = [
    "aide", "aides", "avance_dit", "brouillon", "carte_neuve", "categories", "categories_au_choix", "changement", "charge", "choix", "cles_sans_rubrique", "coche", "coches", "colonnes",
    "colonnes_de_ligne", "contrat", "demande", "deplie", "des_fermees", "etat", "fermer", "gestes_des_lignes", "historique", "i", "lignes_neuves", "mots_communs", "ouvertes", "ouvre", "par_jour", "propose",
    "routes_des_cartes", "salarie", "survol_dit", "vide_dit",
];

/// Ce qui se lit sur la ligne d'une chose, dans l'ordre ou elle le dit.
const DITS: [&str; 13] = ["titre", "sous_titre", "nom", "pour_quoi", "dit", "texte", "mots", "question", "note", "phrase", "resume", "detail", "prochaine"];

/// Le texte de `rendu`, l'ecran ou ce qu'un geste a fait.
pub(crate) fn de_l_ecran(rendu: &Arbre) -> String {
    let mut lignes = Lignes(Vec::new());
    lignes.chose(rendu, 0);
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

/// Une valeur seule, en mots : « oui », « 150 », « 2 cachets », les parties d'une case bout a bout.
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
        Arbre::Table(t) => bout_a_bout(t.iter().map(|(unite, n)| format!("{} {}", mot(n), unite)), ", "),
        autre => mot(autre),
    }
}

/// UNE CASE (`cle`, `libelle`, `forme`) : son libelle, et ce qu'elle montre (le choix en mots, la valeur proposee si elle est
/// vide) ; `None` : elle est vide.
fn case(t: &Table) -> Option<(String, Option<String>)> {
    let (Some(_), Some(libelle), Some(_)) = (la(t, "cle"), la(t, "libelle"), la(t, "forme")) else { return None };
    let Some(valeur) = la(t, "valeur").or_else(|| la(t, "prerempli")) else { return Some((mot(libelle), None)) };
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
    Some((mot(libelle), Some(bout_a_bout(montre.into_iter().flatten(), " "))))
}

/// UN GESTE (`libelle`, `route`) : son bouton, les cases qu'il fait remplir, et ce qui se dit sous lui.
fn geste(v: &Arbre) -> Option<String> {
    let Arbre::Table(t) = v else { return None };
    let (Some(libelle), Some(_)) = (la(t, "libelle"), la(t, "route")) else { return None };
    let cases = match la(t, "cases") {
        Some(Arbre::Liste(l)) => bout_a_bout(l.iter().filter_map(|c| match c { Arbre::Table(c) => la(c, "libelle").map(mot), _ => None }), ", "),
        _ => String::new(),
    };
    let phrases = la(t, "phrases").map(mot);
    let dessous = [Some(cases).filter(|c| !c.is_empty()).map(|c| format!("à remplir : {}", c)), phrases];
    let dessous = bout_a_bout(dessous.into_iter().flatten(), " ; ");
    Some(if dessous.is_empty() { format!("→ {}", mot(libelle)) } else { format!("→ {} ({})", mot(libelle), dessous) })
}

/// UN MONTANT (`libelle`, `montant`) : « Net 232.30 € ».
fn montant(v: &Arbre) -> Option<String> {
    let Arbre::Table(t) = v else { return None };
    Some(format!("{} {} €", mot(la(t, "libelle")?), mot(la(t, "montant")?)))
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

    /// Une liste : ses choses l'une sous l'autre, le nom d'un bloc dit une fois ; ses cases vides, ses montants et ses gestes
    /// chacun sur une ligne.
    fn liste(&mut self, l: &[Arbre], retrait: usize) {
        let (mut vides, mut montants, mut gestes, mut bloc) = (Vec::new(), Vec::new(), Vec::new(), None);
        for v in l {
            let t = match v {
                Arbre::Table(t) => t,
                // Une phrase a des blancs ; un code, un jour n'en ont pas et ne se lisent pas seuls.
                Arbre::Texte(p) if p.contains(' ') => {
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
        self.dire(retrait, &gestes.join(" "));
    }

    /// Une chose : ce qu'elle dit et ses gestes sur sa ligne, ce qu'elle porte dessous.
    fn table(&mut self, t: &Table, retrait: usize) {
        if let (Some(Arbre::Liste(colonnes)), Some(Arbre::Liste(rangees))) = (la(t, "colonnes"), la(t, "rangees")) {
            return self.tableau(colonnes, rangees, retrait);
        }
        let (mut dits, mut gestes, mut dessous) = (Vec::new(), Vec::new(), Vec::new());
        for (cle, v) in t.iter().filter(|(k, v)| !TUS.contains(&k.as_str()) && !vide(v)) {
            match (cle.as_str(), v) {
                ("bloc", _) => {}
                // Le nom d'une etape : chacun de ses groupes le dit.
                ("nom", _) if la(t, "groupes").is_some() => {}
                ("libelle", _) if la(t, "route").is_none() => dits.push(mot(v)),
                ("net_paye", _) => dits.push(format!("net {} €", mot(v))),
                ("montant", _) => dits.push(format!("{} €", mot(v))),
                ("quantite", _) => dits.push(quantite(v)),
                ("phrases", _) => dits.push(mot(v)),
                ("pastille", Arbre::Table(p)) => dits.extend(la(p, "mots").map(mot)),
                ("quand", Arbre::Table(q)) => dits.extend(la(q, "titre").map(mot)),
                ("fait", Arbre::Table(f)) => dits.push(bout_a_bout(["jour", "heure", "qui"].into_iter().filter_map(|k| la(f, k).map(mot)), " ")),
                ("carres", Arbre::Liste(l)) => dits.extend(l.iter().filter_map(|c| match c { Arbre::Table(c) => la(c, "phrase").map(mot), _ => None })),
                (k, _) if DITS.contains(&k) => dits.push(mot(v)),
                (k, Arbre::Texte(dit)) => {
                    // « total_net_dit » nomme « total_net » ; seul, il se lit tel quel.
                    if let Some(nomme) = k.strip_suffix("_dit") {
                        dits.push(match la(t, nomme) {
                            Some(v @ (Arbre::Texte(_) | Arbre::Nombre(_))) => format!("{} : {}", dit, mot(v)),
                            _ => dit.clone(),
                        });
                    }
                }
                _ => match geste(v) {
                    Some(g) => gestes.push(g),
                    None => match v {
                        Arbre::Liste(l) if l.iter().all(|x| geste(x).is_some()) => gestes.extend(l.iter().filter_map(geste)),
                        _ => dessous.push(v),
                    },
                },
            }
        }
        let ici = bout_a_bout([bout_a_bout(dits.into_iter(), " — "), gestes.join(" ")].into_iter(), " ");
        let retrait_dessous = retrait + usize::from(!ici.is_empty());
        self.dire(retrait, &ici);
        for v in dessous {
            self.chose(v, retrait_dessous);
        }
    }

    fn tableau(&mut self, colonnes: &[Arbre], rangees: &[Arbre], retrait: usize) {
        let libelles = colonnes.iter().map(|c| match c {
            Arbre::Table(c) => la(c, "libelle").map(mot).into_iter().collect::<String>(),
            autre => mot(autre),
        });
        self.dire(retrait, &libelles.collect::<Vec<_>>().join(" | "));
        for r in rangees {
            if let Arbre::Table(r) = r {
                if let Some(Arbre::Liste(cellules)) = la(r, "cellules") {
                    self.dire(retrait, &cellules.iter().map(mot).collect::<Vec<_>>().join(" | "));
                }
            }
        }
    }
}
