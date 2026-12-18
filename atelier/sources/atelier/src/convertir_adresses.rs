//! LES SCENARIOS PASSENT A L'ADRESSE DE LA CARTE (`moteur-atelier convertir-adresses SCENARIO INSTALLATION`) : un
//! scenario ecrit avant l'adresse designait chaque carte par `{"salarie":…,"debut":…,"rang":…}` (son salarie, le premier
//! jour de son contrat, et son rang parmi les cartes de l'ecran du mois qui ont les memes) ; il la designe desormais
//! par son adresse (`engagement::stock::AdresseDeLaCarte` : le numero de son engagement, le mois de l'ecran, sa sorte).
//!
//! La designation d'avant ne se lit qu'au moment du geste, sur la compagnie telle qu'elle est juste avant lui : le
//! scenario se rejoue (`routes::scenario::rejouer_en_traduisant`, lectures comprises), et chaque charge qui en porte une
//! la recoit traduite avant que la route ne la joue. Le calcul d'avant (l'ordre de l'ecran : les engagements du mois,
//! puis les versements de rappels des contrats finis ; le rang parmi les memes salarie et debut) ne vit qu'ici. Chaque
//! designation se remplace dans sa ligne de `gestes.jsonl`, a sa place, le reste de la ligne tel qu'il etait ; une
//! designation qu'aucun geste n'a traduite (une compagnie que le scenario n'ajoute pas) arrete tout, et rien n'est ecrit.

use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

use engagement::stock::{AdresseDeLaCarte, Stock};
use routes::scenario::{Geste, OptionsRejeu};
use serde::Deserialize;
use socle::echec::R;
use socle::mois::Mois;

const USAGE: &str = "usage : moteur-atelier convertir-adresses SCENARIO INSTALLATION   (le dossier du scenario ; une installation neuve, ou il se rejoue)";

/// Le debut d'une designation d'avant, tel que serde l'ecrivait (une forme serree, ses cles dans cet ordre).
const OUVRE: &str = "{\"salarie\":";

/// UNE DESIGNATION D'AVANT, lue en sa forme (`engagement::stock::Identite`, telle qu'elle s'ecrivait).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DAvant {
    salarie: Option<String>,
    debut: Option<String>,
    rang: usize,
}

/// Chaque designation d'avant du texte JSON `t`, dans son ordre : sa place (debut, fin) et sa lecture.
fn designations(t: &str) -> Vec<(usize, usize, DAvant)> {
    let mut v = Vec::new();
    let mut depuis = 0;
    while let Some(k) = t[depuis..].find(OUVRE) {
        let debut = depuis + k;
        let Some(f) = t[debut..].find('}') else { break };
        let fin = debut + f + 1;
        let texte = &t[debut..fin];
        if texte.contains("\"debut\":") && texte.contains("\"rang\":") {
            if let Ok(d) = socle::forme::lire_texte::<DAvant>(texte, "une designation d'avant") {
                v.push((debut, fin, d));
            }
        }
        depuis = fin;
    }
    v
}

/// L'ECRAN DE `mois` TEL QUE LA DESIGNATION D'AVANT LE LISAIT : chaque carte, dans son ordre (les engagements du mois,
/// puis les versements de rappels de ses contrats finis), avec son salarie, son debut (`Carte::debut_lu`) et son adresse.
fn l_ecran_d_avant(racine: &Path, mois: Mois) -> R<Vec<(Option<String>, Option<String>, AdresseDeLaCarte)>> {
    let stock = Stock::du_dossier(racine, &mur::catalogues(racine))?;
    let mut ecran = Vec::new();
    for o in stock.du_mois(mois)? {
        let c = o.carte();
        ecran.push((c.salarie.as_ref().map(|s| s.as_str().to_string()), c.debut_lu().map(|j| j.iso()), AdresseDeLaCarte::de_l_engagement(&o, mois)));
    }
    for (salarie, numero, _) in engagement::paies::versements_du_mois(racine, mois)? {
        let contrat = stock.du_contrat(&salarie, &numero).ok_or_else(|| socle::refus!("{} : le versement de rappels de {} ({}) n'a pas son contrat.", mois, salarie.as_str(), numero.as_str()))?;
        ecran.push((Some(salarie.as_str().to_string()), contrat.carte().debut_lu().map(|j| j.iso()), AdresseDeLaCarte::du_versement(&contrat, mois)));
    }
    Ok(ecran)
}

/// L'adresse que designait `d` dans `ecran` : la carte de son salarie et de son debut (un texte vide n'en est pas un),
/// au rang `rang` parmi elles. Refus : elle ne designe rien, ou une carte d'avant les numeros.
fn adresse_de(d: &DAvant, mois: Mois, ecran: &[(Option<String>, Option<String>, AdresseDeLaCarte)]) -> R<AdresseDeLaCarte> {
    let dit = |x: &Option<String>| x.clone().filter(|t| !t.trim().is_empty());
    let (salarie, debut) = (dit(&d.salarie), dit(&d.debut));
    let a = ecran
        .iter()
        .filter(|(s, j, _)| *s == salarie && *j == debut)
        .nth(d.rang)
        .map(|(_, _, a)| a.clone())
        .ok_or_else(|| socle::refus!("{} : aucune carte de {:?} au {:?}, rang {}", mois, salarie, debut, d.rang))?;
    if a.engagement.is_none() {
        return Err(socle::refus!("{} : la carte de {:?} au {:?} n'a pas de numero d'engagement", mois, salarie, debut));
    }
    Ok(a)
}

/// Une traduction : le rang du geste dans le scenario, et chaque designation d'avant de sa charge avec le texte de son
/// adresse, dans leur ordre.
type Traduction = (usize, Vec<(String, String)>);

/// LA CONVERSION : le scenario `scenario` se rejoue dans `inst`, chaque charge traduite au moment de son geste ; puis
/// chaque designation se remplace dans sa ligne. Rend le nombre de lignes et de designations traduites, et les ecarts
/// du rejeu.
fn convertir(scenario: &Path, inst: &Path) -> R<(usize, usize, Vec<String>)> {
    let traduites: Rc<RefCell<Vec<Traduction>>> = Rc::new(RefCell::new(Vec::new()));
    let gardees = traduites.clone();
    let traduire_le_geste = move |racine: &Path, i: usize, g: &Geste| -> R<Option<Geste>> {
        let Some(charge) = g.charge.as_ref() else { return Ok(None) };
        let texte = socle::ecriture::json_en_ligne(charge);
        let ds = designations(&texte);
        if ds.is_empty() {
            return Ok(None);
        }
        let au = |e: socle::echec::Echec| e.reformuler(|p| format!("geste {} : {}", i + 1, p));
        let mois = charge.mois().map_err(au)?.ok_or_else(|| au(socle::refus!("une carte designee sans le mois de son ecran")))?;
        let ecran = l_ecran_d_avant(racine, mois).map_err(au)?;
        let mut neuf = String::new();
        let mut fait = 0;
        let mut paires = Vec::new();
        for (debut, fin, d) in ds {
            let a = socle::ecriture::json_en_ligne(&adresse_de(&d, mois, &ecran).map_err(au)?);
            neuf.push_str(&texte[fait..debut]);
            neuf.push_str(&a);
            paires.push((texte[debut..fin].to_string(), a));
            fait = fin;
        }
        neuf.push_str(&texte[fait..]);
        let charge = routes::enveloppe::Charge::du_texte(neuf.as_bytes()).map_err(au)?;
        gardees.borrow_mut().push((i, paires));
        Ok(Some(Geste { charge: Some(charge), ..g.clone() }))
    };
    let options = OptionsRejeu { lectures: true, jusqu_au: None };
    let r = routes::scenario::rejouer_en_traduisant(scenario, inst, &options, Box::new(traduire_le_geste))?;
    let traduites = traduites.take();

    let f = scenario.join("gestes.jsonl");
    let texte = std::fs::read_to_string(&f).map_err(|e| socle::refus!("{} : {}", f.display(), e))?;
    let mut lignes = Vec::new();
    let mut i = 0;
    let mut oubliees = Vec::new();
    for (k, l) in texte.lines().enumerate() {
        if l.trim().is_empty() {
            lignes.push(l.to_string());
            continue;
        }
        let mut ligne = l.to_string();
        if let Some((_, paires)) = traduites.iter().find(|(j, _)| *j == i) {
            // Chaque designation, a sa place : la premiere qui reste apres la precedente.
            let mut depuis = 0;
            for (avant, apres) in paires {
                let Some(p) = ligne[depuis..].find(avant.as_str()) else {
                    return Err(socle::refus!("ligne {} : la designation {} n'est pas dans la ligne telle qu'elle est ecrite : rien n'est ecrit", k + 1, avant));
                };
                ligne.replace_range(depuis + p..depuis + p + avant.len(), apres);
                depuis += p + apres.len();
            }
        }
        if !designations(&ligne).is_empty() {
            oubliees.push(k + 1);
        }
        lignes.push(ligne);
        i += 1;
    }
    if !oubliees.is_empty() {
        return Err(socle::refus!("des cartes designees a l'ancienne n'ont ete traduites par aucun geste (lignes {:?}) : rien n'est ecrit", oubliees));
    }
    let mut neuf = lignes.join("\n");
    if texte.ends_with('\n') {
        neuf.push('\n');
    }
    std::fs::write(&f, neuf).map_err(|e| socle::refus!("{} : {}", f.display(), e))?;
    Ok((traduites.len(), traduites.iter().map(|(_, p)| p.len()).sum(), r.ecarts))
}

/// `moteur-atelier convertir-adresses SCENARIO INSTALLATION`.
pub fn commande(args: &[socle::ligne::Argument]) -> std::process::ExitCode {
    use std::process::ExitCode;
    let args: &[String] = &socle::ligne::textes(args);
    let [scenario, inst] = args else {
        eprintln!("{}", USAGE);
        return ExitCode::from(2);
    };
    // Rien ne sort de la machine (`garde_reseau`), comme au rejeu du banc.
    if std::env::var_os(socle::garde_reseau::VARIABLE).is_none() {
        std::env::set_var(socle::garde_reseau::VARIABLE, "1");
    }
    match convertir(Path::new(scenario), Path::new(inst)) {
        Ok((lignes, cartes, ecarts)) => {
            println!("{} : {} lignes reecrites, {} cartes designees par leur adresse.", scenario, lignes, cartes);
            if ecarts.is_empty() {
                return ExitCode::SUCCESS;
            }
            eprintln!("Le rejeu s'ecarte de l'enregistrement :\n{}", ecarts.join("\n"));
            ExitCode::FAILURE
        }
        Err(m) => {
            eprintln!("{}", m.en_lignes());
            ExitCode::FAILURE
        }
    }
}
