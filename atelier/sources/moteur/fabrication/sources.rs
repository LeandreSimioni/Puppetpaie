use droit::dila::Legiarti;
use droit::source::{Emetteur, Fondement, Source, TexteCite, DECISIONS};
use officiel::depot::{Depot, Donnee};
use officiel::phrase::Texte;
use serde_json::Value;
use socle::valeur_de_texte::{PriseDEffet, ValeurDeTexte as _};
use std::collections::{HashMap, HashSet};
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
    for (nom, texte) in droit::donnees_livrees() {
        fondements(&serde_json::from_str(texte).unwrap(), nom, &mut tous);
    }
    let nom = "atelier/site/textes.json".to_string();
    let texte = std::fs::read_to_string(suivi(depot().join(&nom))).unwrap();
    let lire = |chemin: &str| std::fs::read(suivi(depot().join(chemin))).map_err(|e| socle::refus!("{} : {}", chemin, e));
    match Depot::nouveau(&lire).citees(&[Donnee { nom, texte }]) {
        Ok(du_site) => du_site.iter().for_each(|d| fondements(&serde_json::from_str(&d.texte).unwrap(), &d.nom, &mut tous)),
        Err(f) => fautes.extend(f),
    }
    fautes.extend(verifier(&tous));
    fautes.extend(taux_du_bareme(&lu("bareme.json")));
    fautes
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

fn l_article_dit(texte: &str, id: &Legiarti, citation: &str) -> bool {
    let titres: Vec<usize> = texte.match_indices("\n#").map(|(i, _)| i).filter(|i| texte[i + 1..].lines().next().is_some_and(|l| l.contains("LEGIARTI"))).collect();
    let Some(ici) = titres.iter().position(|i| texte[i + 1..].lines().next().is_some_and(|l| l.contains(id.texte()))) else {
        return titres.is_empty() && texte.contains(id.texte());
    };
    let article = match titres.get(ici + 1) {
        Some(suivant) => &texte[titres[ici]..*suivant],
        None => &texte[titres[ici]..],
    };
    Texte::ecrit(article).dit(citation)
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

/// Chaque lien ouvre l'article que son texte porte, dans la version en vigueur ; chaque decision est confirmee.
fn verifier(tous: &[(String, Fondement)]) -> Vec<String> {
    let livre = lu("bareme.json");
    let la_source = |ou: &str, i: usize, n: usize| if n > 1 { format!("{}/sources/{}", ou, i) } else { ou.to_string() };
    let sources: Vec<(String, &Source)> = tous.iter().flat_map(|(ou, f)| { let n = f.sources().len(); f.sources().into_iter().enumerate().map(move |(i, s)| (la_source(ou, i, n), s)) }).collect();
    let mut textes: HashMap<PathBuf, Rc<String>> = HashMap::new();
    let mut fautes = points_que_rien_ne_lit(&std::fs::read_to_string(suivi(depot().join(DECISIONS.to_string()))).unwrap(), sources.iter().map(|(_, s)| *s));
    for (ou, s) in &sources {
        let TexteCite::Depose { fichier, .. } = &s.texte else { continue };
        let id = Legiarti::de_l_adresse(s.page());
        if id.is_none() && s.page().texte().contains("/article_lc/") {
            fautes.push(format!("{} : son lien n'ouvre aucun article, {}", ou, s.page().texte()));
        }
        if fichier.code().is_some() {
            continue;
        }
        let chemin = suivi(depot().join(fichier.fichier()));
        let texte = textes.entry(chemin).or_insert_with_key(|c| Rc::new(socle::texte::lettres(&std::fs::read(c).unwrap()))).clone();
        if fichier.fichier().contains("/xml-versions/") {
            if let Some((depuis, jusqu_a)) = periode_de_la_valeur(&livre, ou) {
                let balise = |b: &str| texte.split_once(&format!("<{}>", b)).and_then(|(_, r)| r.split_once('<')).map(|(d, _)| d.to_string());
                let (debut, fin) = (balise("DATE_DEBUT"), balise("DATE_FIN"));
                let commence = debut.as_deref().is_some_and(|d| jusqu_a.as_deref().is_none_or(|j| d < j));
                if !commence || fin.as_deref().is_none_or(|f| f <= depuis.as_str()) {
                    fautes.push(format!("{} : {} n'est pas la version en vigueur du {} au {:?} (du {:?} au {:?})", ou, fichier.fichier(), depuis, jusqu_a, debut, fin));
                }
            }
        }
        if let Some(id) = id.as_ref().filter(|id| !l_article_dit(&texte, id, &s.citation)) {
            fautes.push(format!("{} : {} ne porte pas l'article que son lien ouvre, {}", ou, fichier.fichier(), id.texte()));
        }
        if let (Some(l), Some(id)) = (&s.legifrance, &id) {
            let article = l.article.texte();
            let titre = format!("{} (`{}`", article, id.texte());
            let balises = [format!("<ID>{}</ID>", id.texte()), format!("<NUM>{}</NUM>", article)];
            if !texte.contains(&titre) && !balises.iter().all(|b| texte.contains(b)) {
                fautes.push(format!("{} : {} ne porte pas l'article {} sous l'identifiant {}", ou, fichier.fichier(), article, id.texte()));
            }
            if !fichier.fichier().starts_with(&format!("atelier/reference/sources/{}/", l.code.dossier())) {
                fautes.push(format!("{} : l'article {} du {} se lit dans son dossier, {}", ou, article, l.code.nom(), l.code.dossier()));
            }
        }
        if s.emetteur.est_l_editeur() || fichier.fichier() == DECISIONS.to_string() {
            fautes.extend(decision_a_redire(&texte, s).map(|f| format!("{} : {}", ou, f)));
        }
    }
    fautes
}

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
    let dit = Texte::ecrit(on_fait).dit(&s.citation);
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
