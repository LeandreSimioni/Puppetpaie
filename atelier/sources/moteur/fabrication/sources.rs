//! LA FABRICATION REFUSE UNE VALEUR SANS SON TEXTE (Léandre, 27/12/2026 : « Ça doit être formel. Sans ça, ça n'existe pas ») :
//! le programme ne se construit que si chaque `source` d'une donnee livree nomme un texte depose, si sa citation s'y lit a
//! l'identique (a la casse, aux blancs, aux apostrophes et aux guillemets pres ; « […] » separe des fragments), si les
//! regles de la loi se lisent (`droit::regles` : chaque valeur dans sa citation), si chaque lien vers un article de loi est celui du texte depose, et si chaque
//! taux du bareme porte son texte.

use droit::dila::Legiarti;
use droit::fiche::Idcc;
use droit::source::{Emetteur, Fondement, Source, TexteCite, DECISIONS};
use droit::texte_de_convention::TexteDeLaConvention;
use serde_json::Value;
use socle::date::Jour;
use socle::valeur_de_texte::{PriseDEffet, ValeurDeTexte as _};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};

/// La racine du depot.
fn depot() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

/// Les donnees que le logiciel recoit.
fn donnees() -> PathBuf {
    depot().join("logiciel/donnees")
}

/// Le fichier `chemin`, que la fabrication relit quand il change.
fn suivi(chemin: PathBuf) -> PathBuf {
    println!("cargo:rerun-if-changed={}", chemin.display());
    chemin
}

fn lu(nom: &str) -> Value {
    let chemin = suivi(donnees().join(nom));
    serde_json::from_str(&std::fs::read_to_string(&chemin).unwrap()).unwrap()
}

/// TOUT CE QUI MANQUE A LEURS TEXTES dans les donnees livrees ; rien : le programme se fabrique.
pub fn fautes() -> Vec<String> {
    let mut fautes = Vec::new();
    if let Err(e) = droit::missions::lieux() {
        fautes.push(format!("missions/ : {}", e.en_lignes()));
    }
    fautes.extend(le_bareme_a_chacun_de_ses_jours());
    let mut tous = Vec::new();
    // Chaque fichier livre, sans liste : un fichier neuf y entre de lui-meme.
    let mut noms: Vec<String> = std::fs::read_dir(suivi(donnees())).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).filter(|n| n.ends_with(".json")).collect();
    noms.sort();
    for nom in &noms {
        fautes.extend(ce_que_sa_lecture_refuse(nom));
    }
    for nom in les_json_livres(&donnees()) {
        fondements(&lu(&nom), &nom, &mut tous);
    }
    // Les explications de puppetpaie.fr.
    let du_site = std::fs::read_to_string(suivi(depot().join("atelier/site/textes.json"))).unwrap();
    fondements(&serde_json::from_str(&du_site).unwrap(), "atelier/site/textes.json", &mut tous);
    fautes.extend(verifier(&tous));
    fautes.extend(taux_du_bareme(&lu("bareme.json")));
    fautes
}

/// Chaque JSON livre, dans son dossier ou un de ses sous-dossiers (`missions/villes.json`), nomme depuis `donnees`.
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

/// CE QUE LE LOGICIEL REFUSERAIT DU FICHIER LIVRE `nom`, lu ici comme il le lira : une phrase qui dit un nombre sans son
/// texte, une valeur hors de sa citation, une cle inconnue. Un fichier que rien ne lit est une faute.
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
        "vocabulaire.json" => droit::mots::mots().map(rien),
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
        // Le bareme se lit a chacun de ses jours (`le_bareme_a_chacun_de_ses_jours`) ; la liste des textes suivis, par la veille.
        "bareme.json" | "sources.json" => Ok(()),
        "urssaf-dpae-base.json" => droit::urssaf::base().map(rien),
        // Des tables relevees d'un texte depose par `moteur-atelier extraire`, que le texte refait a l'octet
        // (`atelier/tests/atelier/referentiels.rs`) : personne n'y ecrit a la main.
        "formats-dsn-base.json" | "formats-dsn-p27v01-base.json" | "usages-dsn-base.json" | "usages-dsn-p27v01-base.json" => Ok(()),
        // Les mots que l'import cherche sur une piece : aucune regle, et aucun nombre que le mot ne dise pas.
        "bulletins-lecture-base.json" | "contrats-lecture-base.json" => return nombre_hors_de_son_mot(&lu(nom), nom),
        _ => return Some(format!("{} : rien ne le lit dans la fabrication (`ce_que_sa_lecture_refuse`)", nom)),
    };
    lu.err().map(|e| format!("{} : {}", nom, e.en_lignes()))
}

/// UN NOMBRE D'UNE TABLE DE LECTURE QUE LE MOT QUI LE PORTE NE DIT PAS (« Service de répétition 4 heures » : 4).
fn nombre_hors_de_son_mot(v: &Value, mot: &str) -> Option<String> {
    let dit = |n: &serde_json::Number| mot.split(|c: char| !c.is_ascii_digit()).any(|m| m == n.to_string());
    match v {
        Value::Number(n) if !dit(n) => Some(format!("{} : ce mot ne dit pas {}", mot, n)),
        Value::Array(l) => l.iter().find_map(|x| nombre_hors_de_son_mot(x, mot)),
        Value::Object(o) => o.iter().find_map(|(cle, x)| nombre_hors_de_son_mot(x, if x.is_object() { cle } else { mot })),
        _ => None,
    }
}

/// CE QUI NE SE LIT PAS DU BAREME LIVRE, lu a chacun des jours ou il change (`droit::forme_bareme::jours_du_bareme`) depuis
/// son debut : une valeur qui ne se lirait qu'a son jour se refuse des aujourd'hui.
fn le_bareme_a_chacun_de_ses_jours() -> Vec<String> {
    let debut = match serde_json::from_value::<Jour>(lu("bareme.json")["debut"].clone()) {
        Ok(jour) => jour,
        Err(e) => return vec![format!("bareme.json/debut : {}", e)],
    };
    let mut fautes = Vec::new();
    let mut a_lire = BTreeSet::from([debut]);
    let mut lus = BTreeSet::new();
    while let Some(jour) = a_lire.pop_first() {
        lus.insert(jour);
        match droit::forme_bareme::jours_du_bareme(&jour) {
            Ok(Ok(jours)) => a_lire.extend(jours.into_iter().filter(|j| !lus.contains(j))),
            Ok(Err(sans)) => fautes.push(format!("bareme.json au {} : {}", jour.iso(), socle::echec::Echec::from(sans).en_lignes())),
            Err(e) => fautes.push(format!("bareme.json au {} : {}", jour.iso(), e.en_lignes())),
        }
    }
    fautes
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
        // Un exposant continue son mot (`1<sup>er</sup>`), une autre balise separe.
        s = s.replace("<sup>", "").replace("</sup>", "");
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

/// LES LETTRES D'UN TEXTE DEPOSE : de l'UTF-8, sinon la page ISO 8859-1 ou un emetteur l'a ecrit (la table des parametres du
/// BOSS), un octet par lettre.
fn lettres(octets: Vec<u8>) -> String {
    match String::from_utf8(octets) {
        Ok(t) => t,
        Err(e) => e.into_bytes().into_iter().map(char::from).collect(),
    }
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
/// versions deposees. Une ligne s'ecrit cle en tete et les lignes se rangent par cle (`textes/src/releve/entrepot_dila.rs`) :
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

/// Les fondements d'une valeur JSON, avec leur chemin : tout objet qui cite, sous quelque nom qu'il soit range (`source`, le
/// `fondement` d'une rubrique, la `fiction` d'une grille) ; le reperer a son nom laisserait passer celui qu'on oublie.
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

/// LE TEXTE D'UN ARTICLE DE CONVENTION TEL QUE LA PAGE LE MONTRE : le titre du texte qui le porte (« Accord du 2 mai 2024 relatif
/// aux salaires pour l'année 2024 »), son en-tete (`TexteDeLaConvention::en_tete`), ses lignes, ses rangees et sa note joints d'un blanc (`droit::texte_de_convention::a_plat`), dans le texte que le logiciel envoie (`droit::texte_de_convention::servi_sous`) ; aucun si la convention n'est pas servie ou ne porte pas l'article.
fn article_de_convention(lus: &mut HashMap<Idcc, Option<TexteDeLaConvention>>, idcc: &Idcc, article: &droit::dila::Kaliarti) -> Option<String> {
    let texte = lus.entry(idcc.clone()).or_insert_with(|| {
        let chemin = suivi(depot().join(droit::texte_de_convention::DOSSIER_DU_DEPOT).join(droit::texte_de_convention::servi_sous(idcc)));
        std::fs::read_to_string(&chemin).ok().map(|t| socle::forme::lire_texte(&t, "un texte de convention").unwrap_or_else(|e| panic!("{} : {}", chemin.display(), e.en_lignes())))
    });
    let texte = texte.as_ref()?;
    let a = texte.article(article)?;
    Some(format!("{} {} {} {}", texte.texte_qui_porte(article)?.titre, texte.en_tete(article)?, droit::texte_de_convention::a_plat(&a.blocs), droit::texte_de_convention::a_plat(&a.nota)))
}

/// CE TEXTE DEPOSE PORTE-T-IL CETTE CITATION DANS L'ARTICLE `id` ? Un releve de plusieurs articles se lit du titre qui le nomme
/// au titre du suivant ; un texte d'un seul article, en entier.
fn l_article_dit(texte: &str, id: &Legiarti, citation: &str) -> bool {
    let titres: Vec<usize> = texte.match_indices("\n#").map(|(i, _)| i).filter(|i| texte[i + 1..].lines().next().is_some_and(|l| l.contains("LEGIARTI"))).collect();
    let Some(ici) = titres.iter().position(|i| texte[i + 1..].lines().next().is_some_and(|l| l.contains(id.texte()))) else {
        return titres.is_empty() && texte.contains(id.texte());
    };
    let article = match titres.get(ici + 1) {
        Some(suivant) => &texte[titres[ici]..*suivant],
        None => &texte[titres[ici]..],
    };
    let article = normaliser(article, false);
    fragments(citation).iter().all(|f| article.contains(f))
}

/// LE TEMPS OU VAUT LA VALEUR DU BAREME LIVRE que `ou` situe (`bareme.json/<case>/<rang>/…`) : son `depuis` (aucun, sur la
/// premiere : le debut du bareme), et celui de la valeur suivante de la case (aucune : elle vaut encore). Aucun : `ou` n'est pas
/// une valeur datee du bareme livre.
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
    let mut fautes = points_que_rien_ne_lit(&std::fs::read_to_string(suivi(depot().join(DECISIONS.to_string()))).unwrap(), sources.iter().map(|(_, s)| *s));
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
                        let brut = lettres(std::fs::read(&chemin).unwrap());
                        match (nom.ends_with(".html"), nom.ends_with(".xml")) {
                            (true, _) => normaliser(&brut, true),
                            (_, true) => format!("{}\u{0}{}", normaliser(&brut, false), normaliser(&brut, true)),
                            _ => normaliser(&brut, false),
                        }
                    })
                    .clone()
            }
        };
        // UNE VERSION DATEE D'UN ARTICLE (`<code>/xml-versions/`, `textes releve-codes`) que cite une valeur du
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
        // UN LIEN VERS UN ARTICLE DE LOI OUVRE CELUI DU TEXTE DEPOSE : le texte porte l'identifiant du lien, dans l'article que
        // la source nomme si elle le dit (a son titre, ou dans ses balises, un XML).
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

/// Ce que dit la derniere case d'un point que personne n'a encore decide.
const EN_ATTENTE: &str = "en attente";

/// Le titre de la partie ou ils sont.
const PARTIE_EN_ATTENTE: &str = "## En attente de validation";

/// LES POINTS EN ATTENTE QU'AUCUNE REGLE NE CITE : le calcul les ferait sans les lire. Ce sont tous ceux de leur partie de la page.
fn points_que_rien_ne_lit<'a>(page: &str, sources: impl Iterator<Item = &'a Source>) -> Vec<String> {
    let cites: HashSet<String> = sources.filter(|s| s.emetteur == Emetteur::EnAttente).filter_map(|s| s.texte.article().map(|a| a.to_string())).collect();
    let Some((_, partie)) = page.split_once(PARTIE_EN_ATTENTE) else { return vec![format!("la page des décisions n'a plus sa partie « {} »", PARTIE_EN_ATTENTE)] };
    let numeros = partie.lines().take_while(|l| !l.starts_with("## ")).filter(|l| l.starts_with("| D")).filter_map(|l| l.trim_matches('|').split('|').next()).map(|n| n.trim().to_string());
    numeros.filter(|n| !cites.contains(n)).map(|n| format!("la page des décisions : aucune règle ne cite le point {}, en attente", n)).collect()
}

/// CE QU'UNE DECISION DE L'EDITEUR A DE FAUX : elle se cite de sa page, sur la ligne de son numero ; la ligne porte la phrase
/// citee (« On fait »), les mots de Léandre et leur date, et le jour ou il a confirme la phrase. Sans eux, ce n'est pas sa
/// decision. Un point en attente porte la phrase citee, d'ou elle vient, et dit qu'il attend : il ne se cite jamais comme decide.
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
    let dit = fragments(&s.citation).iter().all(|f| normaliser(on_fait, false).contains(f));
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

/// UN TAUX DE LA TABLE QUE RIEN NE NOMME (`droit::forme_bareme::TauxNommes`) : un taux mort, qui ne se paie nulle part. Et
/// un facteur du taux AT/MP sans son texte.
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
