//! LE VERIFICATEUR DES SOURCES : toute valeur qu'un fichier livre fonde sur un texte le cite (`droit::source`), et la citation
//! s'y lit (atelier/AGENTS.md, « Les sources »). Pour chaque `source` du bareme livre (`logiciel/donnees/bareme.json`), des
//! regles des permanents (`permanents-base.json`), des natures de contrat (`contrats-base.json`), de la prevoyance de branche (`prevoyance-conventionnelle-base.json`), des organismes (`organismes-base.json`), de la CASC-SVP (`casc-svp-base.json`), des clauses conventionnelles (`clauses-conventionnelles-base.json`), de la table MNATA (`mnata-base.json`), des minima conventionnels (`minima-conventionnels.json`), de l'allocation des intermittents (`allocation-intermittents.json`), des indemnites journalieres d'un intermittent (`maternite-intermittents.json`, `maladie-intermittents.json`), de la PCS-ESE d'un niveau dit (`emplois-base.json`), des rubriques livrees (`rubriques-base.json` : le `fondement` d'une rubrique, et les sections `hors_du_contrat`, `heures_deja_comptees`, `repetitions`, `representations`) et de la banque des conseils (`conseils.json`) : le fichier est depose dans le depot, la citation s'y lit a l'identique (a la
//! casse, aux blancs, aux apostrophes et aux guillemets pres ; « […] » separe des fragments ; l'article d'un entrepot de la
//! DILA, toutes ses versions deposees ; une version datee d'un article de code, `xml-versions/`, en vigueur l'annee du
//! bareme qui la cite) ; les textes d'un fondement `Texte` ont un seul emetteur, une convergence en a au
//! moins deux. Un conseil nomme le titre lisible de chacun de ses documents.

use crate::outils::code_livre;

use droit::fiche::Idcc;
use droit::source::{Fondement, Source, TexteCite};
use droit::texte_de_convention::TexteDeLaConvention;
use serde_json::Value;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};

fn depot() -> PathBuf {
    code_livre().join("../..")
}

fn lu(nom: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(code_livre().join(nom)).unwrap()).unwrap()
}

/// Le texte comparé : sans balises (seulement pour l'XML de LEGI), sans les marques de citation markdown en tête de
/// ligne, minuscules, apostrophes et guillemets d'une seule sorte, blancs réduits.
fn normaliser(t: &str, xml: bool) -> String {
    let mut s = String::with_capacity(t.len());
    for ligne in t.lines() {
        let l = if xml { ligne } else { ligne.trim_start().trim_start_matches('>') };
        s.push_str(l);
        s.push(' ');
    }
    if xml {
        let mut sans = String::with_capacity(s.len());
        let mut dedans = false;
        for c in s.chars() {
            match c {
                '<' => dedans = true,
                '>' if dedans => {
                    dedans = false;
                    sans.push(' ');
                }
                _ if !dedans => sans.push(c),
                _ => {}
            }
        }
        s = sans;
    }
    let s = s.replace("&amp;", "&").replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&#39;", "'");
    let mut out = String::with_capacity(s.len());
    let mut blanc = false;
    for c in s.chars().flat_map(char::to_lowercase) {
        let c = match c {
            '\u{2019}' => '\'',
            '«' | '»' | '“' | '”' => '"',
            '\u{a0}' | '\u{202f}' | '\u{2000}'..='\u{200a}' | '|' | '•' | '\t' | '\r' | '\n' => ' ',
            '\u{ad}' | '\u{200b}' | '*' | '\\' => continue,
            autre => autre,
        };
        if c == ' ' {
            if !blanc {
                out.push(' ');
            }
            blanc = true;
        } else {
            out.push(c);
            blanc = false;
        }
    }
    out
}

/// Les fragments d'une citation : « […] », « ... » et « … » les séparent ; les très courts ne prouvent rien et se taisent.
fn fragments(citation: &str) -> Vec<String> {
    citation
        .replace("[…]", "\u{1}")
        .replace("[...]", "\u{1}")
        .replace("...", "\u{1}")
        .replace('…', "\u{1}")
        .split('\u{1}')
        .map(|f| normaliser(f, false).trim().to_string())
        .filter(|f| f.chars().count() >= 8)
        .collect()
}

type Cle = (String, String);

/// Le texte des articles `voulus` de l'entrepot des codes de la DILA (`legi-entrepot/articles.jsonl.gz`), toutes leurs
/// versions deposees. Une ligne s'ecrit cle en tete et les lignes se rangent par cle (`atelier/src/releve/entrepot_dila.rs`) :
/// seule sa cle se lit, et la lecture s'arrete passe la plus grande voulue. Avec le texte, s'il est du XML : l'entrepot
/// garde le XML de l'article (`xml`).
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

/// Les fondements d'une valeur JSON : chaque `source` qui s'y trouve, et le `fondement` d'une rubrique livree (dont la
/// `source` est son texte d'explication, `droit::catalogue::Rubrique::fondement`), avec son chemin.
fn fondements(v: &Value, chemin: &str, out: &mut Vec<(String, Fondement)>) {
    match v {
        Value::Object(o) => {
            for (k, x) in o {
                let ici = format!("{}/{}", chemin, k);
                if (k == "source" || k == "fondement") && x.is_object() {
                    out.push((ici, socle::forme::lire(x, "source illisible").unwrap_or_else(|e| panic!("{} : {}", chemin, e.phrase))));
                } else {
                    fondements(x, &ici, out);
                }
            }
        }
        Value::Array(a) => a.iter().enumerate().for_each(|(i, x)| fondements(x, &format!("{}/{}", chemin, i), out)),
        _ => {}
    }
}

/// LE TEXTE D'UN ARTICLE DE CONVENTION TEL QUE LA PAGE LE MONTRE, ses lignes, ses rangees et sa note jointes d'un blanc
/// (`droit::texte_de_convention::a_plat`), dans le texte que le logiciel envoie (`mur::texte_servi`, sous
/// `conventions/` du depot) ; aucun si la convention n'est pas servie ou ne porte pas l'article.
fn article_de_convention(lus: &mut HashMap<Idcc, Option<TexteDeLaConvention>>, idcc: &Idcc, article: &droit::dila::Kaliarti) -> Option<String> {
    let texte = lus.entry(idcc.clone()).or_insert_with(|| mur::texte_servi(&depot().join(droit::texte_de_convention::DOSSIER_DU_DEPOT), idcc).unwrap());
    let a = texte.as_ref()?.article(article)?;
    Some(format!("{} {}", droit::texte_de_convention::a_plat(&a.blocs), droit::texte_de_convention::a_plat(&a.nota)))
}

/// LE TEMPS OU VAUT LA VALEUR DU BAREME LIVRE que `ou` situe (`bareme.json/<case>/<rang>/…`) : son `depuis`, et celui de
/// la valeur suivante de la case (aucun : elle vaut encore). Aucun : `ou` n'est pas une valeur du bareme livre.
fn periode_de_la_valeur(livre: &Value, ou: &str) -> Option<(String, Option<String>)> {
    let mut parties = ou.strip_prefix("bareme.json/")?.split('/');
    let (case, rang) = (parties.next()?, parties.next()?.parse::<usize>().ok()?);
    let suite = livre[case].as_array()?;
    let jour = |i: usize| suite.get(i).and_then(|v| v["depuis"].as_str()).map(str::to_string);
    Some((jour(rang)?, jour(rang + 1)))
}

/// Ce qui est faux de ces fondements : un fichier absent, une citation introuvable, un emetteur de trop ou de moins.
fn verifier(tous: &[(String, Fondement)]) -> Vec<String> {
    let livre = lu("bareme.json");
    let mut voulus: HashMap<PathBuf, HashSet<Cle>> = HashMap::new();
    let sources: Vec<(&String, &Source)> = tous.iter().flat_map(|(ou, f)| f.sources().into_iter().map(move |s| (ou, s))).collect();
    for (_, s) in &sources {
        if let TexteCite::Depose { fichier, article: Some(article), .. } = &s.texte {
            if let Some(code) = fichier.code() {
                voulus.entry(depot().join(fichier.fichier())).or_default().insert((code.to_string(), article.to_string()));
            }
        }
    }
    let mut conventions: HashMap<Idcc, Option<TexteDeLaConvention>> = HashMap::new();
    let mut entrepots: HashMap<PathBuf, HashMap<Cle, (String, bool)>> = HashMap::new();
    let mut textes: HashMap<PathBuf, String> = HashMap::new();
    let mut fautes = Vec::new();
    for (ou, f) in tous {
        let emetteurs: BTreeSet<_> = f.sources().iter().map(|s| s.emetteur).collect();
        match f {
            Fondement::Texte(_) if emetteurs.len() != 1 => fautes.push(format!("{} : des textes d'emetteurs distincts font une convergence, avec son raisonnement", ou)),
            Fondement::Convergence { .. } if emetteurs.len() < 2 => fautes.push(format!("{} : une convergence a au moins deux emetteurs distincts", ou)),
            _ => {}
        }
    }
    for (ou, s) in sources {
        let fichier = match &s.texte {
            TexteCite::Depose { fichier, .. } => fichier,
            // UN ARTICLE DU TEXTE D'UNE CONVENTION : sa citation se lit dans le texte que le logiciel envoie.
            TexteCite::Convention { idcc, article } => {
                let Some(texte) = article_de_convention(&mut conventions, idcc, article) else {
                    fautes.push(format!("{} : l'article {} n'est pas dans le texte de la convention {} (conventions/)", ou, article, idcc));
                    continue;
                };
                let texte = normaliser(&texte, false);
                let fr = fragments(&s.citation);
                if fr.is_empty() {
                    fautes.push(format!("{} : une citation trop courte ne prouve rien : {}", ou, s.citation));
                }
                for f in fr {
                    if !texte.contains(&f) {
                        fautes.push(format!("{} (convention {}, {}) : « {} »", ou, idcc, article, f));
                    }
                }
                continue;
            }
        };
        let chemin = depot().join(fichier.fichier());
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
                    Some((texte, xml)) if !texte.is_empty() => normaliser(texte, *xml),
                    _ => {
                        fautes.push(format!("{} : l'article {} {} n'est pas dans l'entrepot depose", ou, code, article));
                        continue;
                    }
                }
            }
            // Une page HTML se lit sans ses balises (`1<sup>er</sup>`) ; un XML, avec (une fiche de parametrage cite ses
            // `<taux>`) ou sans (un article LEGI cite ses alineas d'un `<p>` a l'autre).
            None => {
                let nom = fichier.fichier();
                textes
                    .entry(chemin.clone())
                    .or_insert_with(|| {
                        let brut = String::from_utf8_lossy(&std::fs::read(&chemin).unwrap()).into_owned();
                        match (nom.ends_with(".html"), nom.ends_with(".xml")) {
                            (true, _) => normaliser(&brut, true),
                            (_, true) => format!("{}\u{0}{}", normaliser(&brut, false), normaliser(&brut, true)),
                            _ => normaliser(&brut, false),
                        }
                    })
                    .clone()
            }
        };
        // UNE VERSION DATEE D'UN ARTICLE (`<code>/xml-versions/`, `moteur-atelier releve-codes`) que cite une valeur du
        // bareme livre est en vigueur pendant que la valeur vaut : elle commence avant la valeur suivante de la case, et
        // cesse apres le `depuis` de la valeur.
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
        // L'article de Legifrance que la source situe est celui que le texte depose nomme a son titre (ou dans ses balises, un XML), dans le dossier ou
        // le releve de son code se depose.
        if let Some(l) = &s.legifrance {
            let article = l.article.texte();
            let titre = format!("{} (`{}`", article, l.id.texte());
            let balises = [format!("<ID>{}</ID>", l.id.texte()), format!("<NUM>{}</NUM>", article)];
            if !std::fs::read_to_string(&chemin).is_ok_and(|t| t.contains(&titre) || balises.iter().all(|b| t.contains(b))) {
                fautes.push(format!("{} : {} ne porte pas l'article {} sous l'identifiant {}", ou, fichier.fichier(), article, l.id.texte()));
            }
            if !fichier.fichier().starts_with(&format!("atelier/reference/sources/{}/", l.code.dossier())) {
                fautes.push(format!("{} : l'article {} du {} se lit dans son dossier, {}", ou, article, l.code.nom(), l.code.dossier()));
            }
        }
        let fr = fragments(&s.citation);
        if fr.is_empty() {
            fautes.push(format!("{} : une citation trop courte ne prouve rien : {}", ou, s.citation));
        }
        for f in fr {
            if !texte.contains(&f) {
                fautes.push(format!("{} ({}) : « {} »", ou, fichier.texte(), f));
            }
        }
    }
    fautes
}

#[test]
fn chaque_source_est_un_texte_depose_et_sa_citation_s_y_lit() {
    let mut tous = Vec::new();
    for nom in ["avis-base.json", "champs-base.json", "echeancier-base.json", "obligations-base.json", "bareme.json", "permanents-base.json", "contrats-base.json", "prevoyance-conventionnelle-base.json", "organismes-base.json", "casc-svp-base.json", "clauses-conventionnelles-base.json", "mnata-base.json", "minima-conventionnels.json", "ecarts-connus-base.json", "allocation-intermittents.json", "maternite-intermittents.json", "maladie-intermittents.json", "emplois-base.json", "rubriques-base.json", "feries-base.json", "messageries-base.json", "trop-percu-base.json", "contrat-d-apprentissage-base.json", "contrat-de-professionnalisation-base.json", "stage-base.json", "service-civique-base.json"] {
        fondements(&lu(nom), nom, &mut tous);
    }
    let banque = lu("conseils.json");
    for c in banque["conseils"].as_array().unwrap() {
        let id = c["id"].as_str().unwrap();
        let sources: Vec<Source> = socle::forme::lire(&c["source"], "").unwrap_or_else(|e| panic!("{} : {}", id, e.phrase));
        for s in &sources {
            if let TexteCite::Depose { fichier, .. } = &s.texte {
                assert!(banque["documents"].get(fichier.texte()).is_some(), "{} : le document {} n'a pas de titre lisible", id, fichier.texte());
            }
        }
        tous.extend(sources.into_iter().map(|s| (format!("conseils.json/{}", id), Fondement::Texte(std::sync::Arc::from([s])))));
    }
    assert!(tous.len() > 300, "{}", tous.len());
    let fautes = verifier(&tous);
    assert!(fautes.is_empty(), "{} source(s) fausse(s) :\n{}", fautes.len(), fautes.join("\n"));
}

/// UN TAUX VIENT AVEC SON TEXTE : chaque rubrique du bareme livre qui pose un taux, dans le socle ou dans une couche (un
/// statut, une categorie, une nature, une convention), porte sa `source`. La couche qui change un taux sans texte laisse le
/// « i » du bulletin vide (`droit::bareme::modifier`) : celui du taux d'avant ne le fonde pas. Une somme de
/// `composants_encaisses` le dit pour chacun.
#[test]
fn chaque_taux_du_bareme_porte_son_texte() {
    fn regarder(v: &Value, ou: &str, rubrique: bool, fautes: &mut Vec<String>) {
        match v {
            Value::Array(l) => l.iter().enumerate().for_each(|(i, x)| regarder(x, &format!("{}/{}", ou, i), rubrique, fautes)),
            Value::Object(o) => {
                let pose = |cles: &[&str]| cles.iter().any(|c| o.get(*c).is_some_and(|x| !x.is_null()));
                if rubrique && pose(&["taux_pat", "taux_sal", "facteur_atmp"]) && !pose(&["source", "composants_encaisses"]) {
                    fautes.push(ou.to_string());
                }
                for c in o.get("composants_encaisses").and_then(Value::as_array).into_iter().flatten().filter(|c| c.get("source").is_none_or(Value::is_null)) {
                    fautes.push(format!("{}/composants_encaisses/{}", ou, c["libelle"]));
                }
                for (k, x) in o {
                    // Une valeur datee (`{depuis, valeur}`) garde ce qu'elle est.
                    let dedans = matches!(k.as_str(), "rubriques" | "rubriques_ajoutees" | "rubriques_bulletin") || (rubrique && k != "complement" && !pose(&["taux_pat", "taux_sal"]));
                    regarder(x, &format!("{}/{}", ou, k), dedans, fautes);
                }
            }
            _ => {}
        }
    }
    let mut fautes = Vec::new();
    regarder(&lu("bareme.json"), "", false, &mut fautes);
    assert!(fautes.is_empty(), "sans texte :\n{}", fautes.join("\n"));
}

/// CE QUE LA CONVENTION RELEVE POUR UN METIER SE LIT DANS SON TEXTE : chaque minimum que l'aide d'une ligne de paie peut
/// rendre (`metiers` d'une convention, `droit::minima::MetierDansLaConvention`, et chaque grille par classement d'une
/// partie, `droit::minima::Annexe::par_classement`) est dans le passage qu'elle surligne, avec
/// son article (`Fondement::passages_du_montant` ; le passage lui-meme se retrouve dans son article :
/// `chaque_source_est_un_texte_depose_et_sa_citation_s_y_lit`), le montant qu'il reprend de la repetition d'une annexe
/// comme celui qu'il ecrit (`droit::minima::Convention::montant_du`), chaque valeur du tarif du bareme qu'il reprend
/// (`droit::minima::TarifRepris`), et l'abattement ou la part qu'il applique a une reprise. Le tarif d'une rubrique sans minimums (le repas, la
/// nuitee, une prime d'un montant fixe) vit au bareme (`tarifs_conventionnels` de la couche de la convention) : chaque
/// tarif, dans chaque bareme livre et a chacune de ses dates, est dans un passage de la source des tarifs, la ou l'aide
/// le cite (`engagement::tarif_et_passages`) ; une rubrique relevee sans minimums qui a un tarif l'a dans un bareme, une
/// autre (`engagement::a_un_tarif_conventionnel`) porte la regle qui dit comment la convention la paie. Chaque rubrique est une rubrique
/// livree, chaque metier un metier du catalogue. Un avenant qui change un montant sans son passage ne passe pas.
#[test]
fn chaque_minimum_releve_pour_un_metier_est_dans_son_passage() {
    let (minima, emplois, rubriques) = (lu("minima-conventionnels.json"), lu("emplois-base.json"), lu("rubriques-base.json"));
    // Chaque valeur datee des conventions du bareme livre, du plus ancien au plus recent, sous le jour ou elle commence.
    let livre = lu("bareme.json");
    let baremes: Vec<(String, Value)> = livre["par_convention"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| (d["depuis"].as_str().unwrap().to_string(), serde_json::json!({ "par_convention": d["valeur"] })))
        .collect();
    let mut fautes = Vec::new();
    let mut vus = 0;
    for (idcc, c) in minima["conventions"].as_object().unwrap() {
        // Les rubriques que releve chaque metier, et chaque grille par classement d'une partie
        // (`droit::minima::Annexe::par_classement`), dont le releve d'un metier de ce classement est fait.
        let mut relevees: Vec<(String, &Value)> = Vec::new();
        for m in c["metiers"].as_array().into_iter().flatten() {
            for code in m["metiers"].as_array().unwrap() {
                if !emplois["emplois"][code.as_str().unwrap()].is_object() {
                    fautes.push(format!("conventions.{}.metiers : {} n'est pas un metier du catalogue", idcc, code));
                }
            }
            for a in m["annexes"].as_array().unwrap() {
                relevees.extend(a["rubriques"].as_array().unwrap().iter().map(|r| (format!("conventions.{}.metiers {:?}, annexe {}", idcc, m["metiers"], a["annexe"]), r)));
            }
        }
        let mut classements: Vec<&String> = Vec::new();
        for (partie, a) in c["annexes"].as_object().into_iter().flatten() {
            for (classement, g) in a["par_classement"].as_object().into_iter().flatten() {
                classements.push(classement);
                relevees.extend(g["rubriques"].as_array().unwrap().iter().map(|r| (format!("conventions.{}.annexes.{}.par_classement.{}", idcc, partie, classement), r)));
            }
        }
        // Chaque grille par niveau (`techniciens` des clauses communes ou d'une annexe), dont le releve d'un technicien
        // de ce niveau est fait.
        let par_niveau = std::iter::once(("clauses_communes".to_string(), &c["clauses_communes"])).chain(c["annexes"].as_object().into_iter().flatten().map(|(p, a)| (format!("annexes.{}", p), a)));
        for (partie, a) in par_niveau {
            for (niveau, g) in a["techniciens"].as_object().into_iter().flatten().filter(|(_, g)| g["rubriques"].is_array()) {
                relevees.extend(g["rubriques"].as_array().unwrap().iter().map(|r| (format!("conventions.{}.{}.techniciens.{}", idcc, partie, niveau), r)));
            }
        }
        // Le classement d'un metier au catalogue dans une convention dont une partie a une grille par classement
        // (`droit::emplois::Metier::cle_par_classement`) est une cle de cette grille : une faute de frappe lui
        // enleverait sa comparaison sans un mot.
        if !classements.is_empty() {
            for (code, e) in emplois["emplois"].as_object().unwrap() {
                if let Some(classement) = e["classement"][idcc.as_str()].as_str() {
                    if !classements.iter().any(|k| k.as_str() == classement) {
                        fautes.push(format!("emplois-base.json, {} : le classement {} n'est la cle d'aucune grille par classement de la {}", code, classement, idcc));
                    }
                }
            }
        }
        for (lieu, r) in relevees {
            let rubrique = r["rubrique"].as_str().unwrap();
            let ou = format!("{}, {}", lieu, rubrique);
            if !rubriques["rubriques"][rubrique].is_object() {
                fautes.push(format!("{} : pas une rubrique livree", ou));
            }
            let minima_releves = r["minima"].as_array().unwrap();
            for x in minima_releves {
                vus += 1;
                // Un minimum que le texte nomme sans montant qui se lise : son passage, avec son article, le
                // montre (`droit::minima::MinimumDeLAnnexe::montant`), et sa note dit pourquoi le texte ne le
                // chiffre pas (une case vide, un nombre abime ; `MinimumDeLAnnexe::note`).
                if x["montant"].is_null() {
                    if !socle::forme::lire::<Fondement>(&x["source"], "une source").is_ok_and(|f| f.sources().into_iter().any(|s| s.article_dit().is_some())) {
                        fautes.push(format!("{} : un minimum sans montant n'a pas de passage avec son article", ou));
                    }
                    if !x["note"].as_str().is_some_and(|n| !n.trim().is_empty()) {
                        fautes.push(format!("{} : le minimum sans montant {:?} n'a pas de note qui dise pourquoi le texte ne le chiffre pas", ou, x["quoi"]));
                    }
                    continue;
                }
                // Le montant ecrit, celui de la repetition de l'annexe qu'il reprend, le palier de la grille de
                // cachets qu'il reprend, qui finit ou il finit, ou le montant de l'annexe qu'il reprend : dans la
                // convention et dans chacun de ses accords de salaires, ou un montant repris se date
                // (`droit::minima::grille_au`).
                let Ok(fondement) = socle::forme::lire::<Fondement>(&x["source"], "une source") else {
                    fautes.push(format!("{} : le minimum {:?} n'a pas de source", ou, x["quoi"]));
                    continue;
                };
                // Le tarif du bareme qu'il reprend (`droit::minima::TarifRepris`) : chacune de ses valeurs, dans
                // chaque bareme livre et a chacune de ses dates, est dans un de ses passages, avec son article.
                if let Some(tarif) = x["montant"].get("tarif").and_then(Value::as_str) {
                    let mut valeurs = 0;
                    for (an, b) in &baremes {
                        let datees = &b["par_convention"][idcc]["bareme"]["tarifs_conventionnels"][tarif];
                        let lues: Vec<&Value> = match datees {
                            Value::Array(d) => d.iter().map(|d| &d["valeur"]).filter(|v| !v.is_null()).collect(),
                            Value::Null => Vec::new(),
                            seule => vec![seule],
                        };
                        for v in lues {
                            valeurs += 1;
                            let Ok(montant) = socle::forme::lire::<socle::grandeurs::MontantUnitaire>(v, "un montant") else {
                                fautes.push(format!("{} : le tarif {} du barème {} n'est pas un montant ({})", ou, tarif, an, v));
                                continue;
                            };
                            if fondement.passages_du_montant(montant).is_empty() {
                                fautes.push(format!("{} : aucun passage, avec son article, ne porte {} (tarif {}, barème {})", ou, socle::texte::chiffres_en_euros(montant), tarif, an));
                            }
                        }
                    }
                    if valeurs == 0 {
                        fautes.push(format!("{} : le tarif {} qu'il reprend n'est dans aucun barème livré", ou, tarif));
                    }
                    continue;
                }
                let grilles: Vec<&Value> = std::iter::once(c).chain(c["accords"].as_array().into_iter().flatten()).collect();
                let repris = x["montant"].is_object();
                // Une ligne de grille reprise n'est que dans les grilles qui la portent (`droit::minima::MinimumDeLAnnexe::peut_valoir`) :
                // au moins une.
                let d_une_ligne = x["montant"].get("ligne").is_some();
                let mut portee = false;
                for g in grilles.iter().take(if repris { grilles.len() } else { 1 }) {
                    let valeur = match &x["montant"] {
                        Value::Object(o) if o.contains_key("cachets") => {
                            let paliers = &g["annexes"][o["annexe"].as_str().unwrap_or("")]["cachets"][o["cachets"].as_str().unwrap_or("")]["paliers"];
                            paliers.as_array().into_iter().flatten().find(|p| p["jusqu_a"] == x["jusqu_a"]).map(|p| &p["montant"]).unwrap_or(&Value::Null)
                        }
                        // Le mensuel repris, celui que le passage porte, meme quand le minimum le ramene a l'heure
                        // (`a_l_heure`).
                        // La ligne de la grille reprise (`droit::minima::LigneReprise`), mensuelle meme ramenee a l'heure.
                        Value::Object(o) if o.contains_key("ligne") => {
                            let grille = g["grilles"].as_array().into_iter().flatten().find(|x| x["nom"] == o["grille"]);
                            grille.map(|x| &x["valeurs"][o["ligne"].as_str().unwrap_or("")]).unwrap_or(&Value::Null)
                        }
                        Value::Object(o) if o.contains_key("montants") => {
                            let partie = o["annexe"].as_str().unwrap_or("");
                            let montants = if partie == "clauses_communes" { &g[partie]["montants"] } else { &g["annexes"][partie]["montants"] };
                            let nomme = &montants[o["montants"].as_str().unwrap_or("")];
                            // Un nombre abime dans le texte de cette grille : sa note le dit (`droit::minima::MontantDeLAnnexe`).
                            if nomme["montant"].is_null() && nomme["note"].as_str().is_some_and(|n| !n.trim().is_empty()) {
                                continue;
                            }
                            &nomme["montant"]
                        }
                        Value::Object(o) => &g["annexes"][o["annexe"].as_str().unwrap_or("")]["repetition"][o["repetition"].as_str().unwrap_or("")],
                        ecrit => ecrit,
                    };
                    if d_une_ligne && valeur.is_null() {
                        continue;
                    }
                    portee = true;
                    let Ok(montant) = socle::forme::lire::<socle::grandeurs::MontantUnitaire>(valeur, "un montant") else {
                        fautes.push(format!("{} : le montant manque ({})", ou, x["montant"]));
                        continue;
                    };
                    let ecrit = socle::texte::chiffres_en_euros(montant);
                    if fondement.passages_du_montant(montant).is_empty() {
                        fautes.push(format!("{} : aucun passage, avec son article, ne porte {} ({:?})", ou, ecrit, g["texte"]));
                    }
                }
                if d_une_ligne && !portee {
                    fautes.push(format!("{} : la ligne qu'il reprend n'est dans aucune grille ({})", ou, x["montant"]));
                }
                // L'abattement qu'il applique au montant repris : dans un passage, avec son article.
                if let Some(a) = x["montant"].get("abattement") {
                    let dit = format!("abattement de {} %", a);
                    if !fondement.sources().into_iter().any(|s| s.article_dit().is_some() && s.citation.replace(['\u{a0}', '\u{202f}'], " ").contains(&dit)) {
                        fautes.push(format!("{} : aucun passage, avec son article, ne porte « {} »", ou, dit));
                    }
                }
                // La part du cachet repris qu'il dit (« 75 % du cachet de base ») : dans un passage, avec son
                // article.
                if let Some(p) = x["montant"].get("part") {
                    let dit = format!("{} % du", p);
                    if !fondement.sources().into_iter().any(|s| s.article_dit().is_some() && s.citation.replace(['\u{a0}', '\u{202f}'], " ").contains(&dit)) {
                        fautes.push(format!("{} : aucun passage, avec son article, ne porte « {} »", ou, dit));
                    }
                }
            }
            if !minima_releves.is_empty() {
                continue;
            }
            // Une rubrique sans minimums : le tarif de la convention, au bareme (ses passages, plus bas).
            let tarifs_vus = baremes.iter().filter(|(_, b)| !b["par_convention"][idcc]["bareme"]["tarifs_conventionnels"][rubrique].is_null()).count();
            // Le tarif d'une rubrique qui en a un est au bareme. Une autre n'a pas de minimum de la convention
            // (l'aide le dit ; son travail se compare a un plancher, `Rubrique::declaree_en`) : une
            // regle porte le passage qui dit comment la convention la paie.
            // La rubrique que le releve cite est une regle, lue comme la convention la lit.
            let code: droit::catalogue::RegleDeRubrique = serde_json::from_value(serde_json::Value::String(rubrique.to_string())).unwrap();
            if engagement::a_un_tarif_conventionnel(&code) && tarifs_vus == 0 {
                fautes.push(format!("{} : son tarif de la convention n'est dans aucun barème livré", ou));
            }
            if !engagement::a_un_tarif_conventionnel(&code) && r["regles"].as_array().is_none_or(|g| g.is_empty()) {
                fautes.push(format!("{} : ni minimum, ni tarif, ni règle dont le passage dise comment la convention la paie", ou));
            }
        }
        // L'abattement qu'une partie fixe a une categorie de salaries (`droit::minima::AbattementDUneCategorie`), dans la
        // convention et dans chacun de ses accords : son passage, avec son article, le porte tel que le texte l'ecrit
        // (« – 30 % »).
        for g in std::iter::once(c).chain(c["accords"].as_array().into_iter().flatten()) {
            for (partie, a) in g["annexes"].as_object().into_iter().flatten() {
                for x in a["abattements"].as_array().into_iter().flatten() {
                    vus += 1;
                    let dit = format!("– {} %", x["taux"]);
                    let porte = socle::forme::lire::<Fondement>(&x["source"], "une source").is_ok_and(|f| f.sources().into_iter().any(|s| s.article_dit().is_some() && s.citation.replace(['\u{a0}', '\u{202f}'], " ").contains(&dit)));
                    if !porte {
                        fautes.push(format!("conventions.{}, partie {}, abattement {:?} : aucun passage, avec son article, ne porte « {} »", idcc, partie, x["quoi"], dit));
                    }
                }
            }
        }
    }
    // Chaque tarif de chaque convention, dans chaque bareme livre et a chacune de ses dates (celui d'une rubrique relevee
    // pour un metier comme celui d'une prime que les clauses generales reglent) : un passage de la source des tarifs, avec
    // son article, le porte, celui que l'aide cite (`Fondement::passages_du_montant`).
    let mut tarifs_vus = 0;
    for (an, b) in &baremes {
        for (idcc, c) in b["par_convention"].as_object().into_iter().flatten() {
            let tarifs = &c["bareme"]["tarifs_conventionnels"];
            let fondement = socle::forme::lire::<Fondement>(&tarifs["source"], "une source");
            for (rubrique, v) in tarifs.as_object().into_iter().flatten().filter(|(k, _)| !["source", "note", "quoi"].contains(&k.as_str())) {
                let ou = format!("barème {}, convention {}, tarif {}", an, idcc, rubrique);
                let valeurs: Vec<&Value> = match v {
                    Value::Array(datees) => datees.iter().map(|d| &d["valeur"]).filter(|v| !v.is_null()).collect(),
                    Value::Null => Vec::new(),
                    seule => vec![seule],
                };
                for v in valeurs {
                    tarifs_vus += 1;
                    let Ok(montant) = socle::forme::lire::<socle::grandeurs::MontantUnitaire>(v, "un montant") else {
                        fautes.push(format!("{} : le tarif n'est pas un montant ({})", ou, v));
                        continue;
                    };
                    match &fondement {
                        Ok(f) if !f.passages_du_montant(montant).is_empty() => {}
                        Ok(_) => fautes.push(format!("{} : aucune citation de la source du tarif, avec son article, ne porte {}", ou, socle::texte::chiffres_en_euros(montant))),
                        Err(e) => fautes.push(format!("{} : la source du tarif ne se lit pas ({:?})", ou, e)),
                    }
                }
            }
        }
    }
    // Ce que le test parcourt n'est jamais vide : une cle renommee le ferait reussir sans rien verifier.
    assert!(vus > 0 && tarifs_vus > 0);
    assert!(fautes.is_empty(), "{} faute(s) :\n{}", fautes.len(), fautes.join("\n"));
}

/// CHAQUE MONTANT QUE DIT UNE REGLE D'UNE CONVENTION EST DANS SON TEXTE, dans chaque grille : celui de la convention et de
/// chacun de ses accords de salaires (`droit::minima::PhraseDeRegle`), dans l'un des articles que la regle cite.
#[test]
fn chaque_montant_d_une_regle_est_dans_un_article_qu_elle_cite() {
    /// Chaque regle que `v` ecrit, ou qu'elle soit : ce qu'elle dit (`dit`), et sa source.
    fn regles(v: &Value, out: &mut Vec<(droit::minima::PhraseDeRegle, Fondement)>) {
        if v["dit"].is_string() && v["source"].is_object() {
            let lue = |cle: &str| format!("{} : {} illisible", v["dit"], cle);
            out.push((socle::forme::lire(&v["dit"], &lue("dit")).unwrap(), socle::forme::lire(&v["source"], &lue("source")).unwrap()));
        }
        match v {
            Value::Object(o) => o.values().for_each(|x| regles(x, out)),
            Value::Array(a) => a.iter().for_each(|x| regles(x, out)),
            Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
        }
    }
    let table = droit::minima::table().unwrap();
    let ecrits: Value = serde_json::from_str(&std::fs::read_to_string(code_livre().join("minima-conventionnels.json")).unwrap()).unwrap();
    let (mut lus, mut vus, mut fautes) = (HashMap::new(), 0, Vec::new());
    for (idcc, c) in &table.conventions {
        let mut siennes = Vec::new();
        regles(&ecrits["conventions"][idcc.to_string()], &mut siennes);
        for (dit, source) in &siennes {
            for grille in std::iter::once(c).chain(c.accords.iter().flatten()) {
                for montant in dit.montants(grille).unwrap() {
                    vus += 1;
                    let ecrit = socle::texte::chiffres_en_euros(montant).replace(['\u{a0}', '\u{202f}'], " ");
                    let porte = source.sources().into_iter().filter_map(|s| s.article_de_convention()).any(|(i, a)| article_de_convention(&mut lus, i, a).is_some_and(|t| t.replace(['\u{a0}', '\u{202f}'], " ").contains(&ecrit)));
                    if !porte {
                        fautes.push(format!("{}, « {} » ({:?}) : aucun article cité ne porte {}", idcc, dit.dite(grille).unwrap(), grille.texte, ecrit));
                    }
                }
            }
        }
    }
    assert!(vus > 100, "{} montants", vus);
    assert!(fautes.is_empty(), "{}", fautes.join("\n"));
}
