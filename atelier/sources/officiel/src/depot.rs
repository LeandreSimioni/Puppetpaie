//! LES TEXTES DEPOSES : une donnee y designe une phrase par ses premiers mots, et la phrase en sort entiere.
use std::collections::{BTreeMap, BTreeSet};
use std::io::BufRead;

use serde::Deserialize;
use socle::echec::R;
use socle::fichiers::CheminRelatif;
use socle::forme::{Objet, TexteDit, ValeurIllisible};
use socle::refus;

use crate::dila::Kaliarti;
use crate::idcc::Idcc;
use crate::phrase::Texte;
use crate::texte_de_convention::{servi_sous, TexteDeLaConvention, DOSSIER_DU_DEPOT};

/// OU SE LIT CE QU'UNE DONNEE CITE : son texte, son article, et les premiers mots de chaque phrase.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Endroit {
    fichier: Option<String>,
    article: Option<String>,
    idcc: Option<Idcc>,
    lien: Option<socle::adresse::Url>,
    #[serde(default)]
    phrases: Vec<TexteDit>,
    /// Une phrase que la grammaire lit encore coupee.
    citation: Option<TexteDit>,
}

/// La page des decisions de l'editeur : chacun de ses points est un texte, sa case « On fait ».
pub const DECISIONS: CheminRelatif = CheminRelatif::du_moteur("atelier/reference/decisions-de-l-editeur.md");

const PHRASES: &str = "phrases";
const CITATION: &str = "citation";
const ENDROIT: [&str; 6] = ["fichier", "article", "idcc", "lien", PHRASES, CITATION];

/// Les passages que la grammaire ne lit pas encore entiers ; la liste se vide un a un.
const LUES_COUPEES: [&str; 20] = [
    "vocabulaire.json/tranche_1/source/sources/1",
    "vocabulaire.json/abattement_de_la_csg/source/sources/0",
    "vocabulaire.json/limites_des_frais/sources/4",
    "vocabulaire.json/limites_des_frais/sources/9",
    "vocabulaire.json/limites_des_frais/sources/10",
    "vocabulaire.json/cotisations/assurance_maladie/taux/reduction",
    "vocabulaire.json/cotisations/assurance_vieillesse/taux/plein/sources/0",
    "vocabulaire.json/cotisations/assurance_vieillesse/taux/plein/sources/1",
    "vocabulaire.json/cotisations/allocations_familiales/taux/plein/sources/0",
    "vocabulaire.json/cotisations/allocations_familiales/taux/plein/sources/1",
    "vocabulaire.json/cotisations/allocations_familiales/taux/reduction",
    "vocabulaire.json/cotisations/contribution_sociale_generalisee/taux/part_deductible",
    "vocabulaire.json/cotisations/regime_local/taux/plein",
    "vocabulaire.json/cotisations/garantie_des_salaires/taux/plein",
    "vocabulaire.json/cotisations/assurance_chomage/taux/de_droit_commun",
    "vocabulaire.json/cotisations/assurance_chomage/taux/majoration_des_cddu",
    "vocabulaire.json/cotisations/formation_professionnelle/taux/conventionnelle_des_intermittents",
    "vocabulaire.json/cotisations/taxe_d_apprentissage/taux/solde",
    "vocabulaire.json/cotisations/sante_au_travail/taux/des_intermittents",
    "vocabulaire.json/cotisations/fonds_national_d_activites_sociales/taux/avec_un_comite",
];

/// Un fichier de donnees : son nom, et ce qu'il porte.
pub struct Donnee {
    pub nom: String,
    pub texte: String,
}

/// L'article d'un code, dans un entrepot de la DILA.
type Cle = (String, String);

/// LES TEXTES DEPOSES, chacun lu une fois.
pub struct Depot<'l> {
    /// Un fichier du depot, par son chemin.
    lire: &'l dyn Fn(&str) -> R<Vec<u8>>,
    conventions: BTreeMap<Idcc, TexteDeLaConvention>,
    entrepots: BTreeMap<String, BTreeMap<Cle, String>>,
    textes: BTreeMap<(String, Option<String>), Texte>,
}

impl<'l> Depot<'l> {
    pub fn nouveau(lire: &'l dyn Fn(&str) -> R<Vec<u8>>) -> Depot<'l> {
        Depot { lire, conventions: BTreeMap::new(), entrepots: BTreeMap::new(), textes: BTreeMap::new() }
    }

    /// LES DONNEES, CHAQUE PHRASE DESIGNEE ECRITE ENTIERE ; ou tout ce qui n'en designe aucune.
    pub fn citees(&mut self, donnees: &[Donnee]) -> Result<Vec<Donnee>, Vec<String>> {
        const ILLISIBLE: &str = "Une donnée livrée ne se lit pas.";
        let mut fautes = Vec::new();
        let mut lues: Vec<(&str, Objet)> = Vec::new();
        for d in donnees {
            match Objet::du_texte(&d.texte, ILLISIBLE, ILLISIBLE) {
                Ok(o) => lues.push((&d.nom, o)),
                Err(e) => fautes.push(format!("{} : {}", d.nom, e.en_lignes())),
            }
        }
        let mut voulus: BTreeMap<String, BTreeSet<Cle>> = BTreeMap::new();
        for (nom, o) in &lues {
            o.clone().echanger(CITATION, CITATION, &mut |ou, _| {
                let ou = format!("{}{}", nom, ou);
                if !LUES_COUPEES.contains(&ou.as_str()) {
                    fautes.push(format!("{} : une citation ne se recopie pas, la donnée désigne ses `phrases`", ou));
                }
                None
            });
            for cle in [PHRASES, CITATION] {
                o.clone().echanger(cle, CITATION, &mut |_, o| {
                    if let Ok(Endroit { fichier: Some(fichier), article: Some(article), .. }) = endroit(o) {
                        if let Some((entrepot, code)) = fichier.split_once('#') {
                            voulus.entry(entrepot.to_string()).or_default().insert((code.to_string(), article));
                        }
                    }
                    None
                });
            }
        }
        for (entrepot, cles) in &voulus {
            match self.articles(entrepot, cles) {
                Ok(a) => {
                    self.entrepots.insert(entrepot.clone(), a);
                }
                Err(e) => fautes.push(e.en_lignes()),
            }
        }
        let mut ecrites = Vec::new();
        for (nom, mut o) in lues {
            o.clone().echanger(CITATION, CITATION, &mut |ou, o| {
                fautes.extend(endroit(o).and_then(|e| self.coupee(&e)).err().map(|e| format!("{}{} : {}", nom, ou, e.phrase)));
                None
            });
            o.echanger(PHRASES, CITATION, &mut |ou, o| match endroit(o).and_then(|e| self.citation(&e)) {
                Ok(dite) => Some(dite),
                Err(e) => {
                    fautes.push(format!("{}{} : {}", nom, ou, e.phrase));
                    None
                }
            });
            ecrites.push(Donnee { nom: nom.to_string(), texte: socle::ecriture::json_en_ligne(&o) });
        }
        if fautes.is_empty() { Ok(ecrites) } else { Err(fautes) }
    }

    fn citation(&mut self, e: &Endroit) -> R<String> {
        self.texte(e)?.citation(&e.phrases)
    }

    /// Une citation coupee est au moins dans son texte.
    fn coupee(&mut self, e: &Endroit) -> R<()> {
        match &e.citation {
            Some(c) if !self.texte(e)?.dit(c) => Err(refus!("son texte ne dit pas « {} »", &**c)),
            _ => Ok(()),
        }
    }

    /// Le texte de cet endroit.
    fn texte(&mut self, e: &Endroit) -> R<&Texte> {
        let article = match (&e.fichier, &e.idcc) {
            (Some(f), _) if f.contains('#') || *f == DECISIONS.to_string() => e.article.clone(),
            (Some(_), _) => None,
            (None, _) => e.lien.as_ref().and_then(Kaliarti::de_l_adresse).map(|a| a.to_string()),
        };
        let cle = match (&e.fichier, &e.idcc) {
            (Some(f), _) => (f.clone(), article),
            (None, Some(idcc)) => (format!("{}/{}", DOSSIER_DU_DEPOT, servi_sous(idcc)), article),
            (None, None) => return Err(refus!("une source nomme son fichier, ou sa convention")),
        };
        if !self.textes.contains_key(&cle) {
            let lu = self.lu(e, &cle)?;
            self.textes.insert(cle.clone(), lu);
        }
        self.textes.get(&cle).ok_or_else(|| refus!("{} ne se lit pas", cle.0))
    }

    fn lu(&mut self, e: &Endroit, (chemin, article): &(String, Option<String>)) -> R<Texte> {
        if let Some((entrepot, code)) = chemin.split_once('#') {
            let article = article.as_ref().ok_or_else(|| refus!("un passage de l'entrepôt se nomme par la clé de son article"))?;
            let xml = self.entrepots.get(entrepot).and_then(|a| a.get(&(code.to_string(), article.clone())));
            return xml.map(|x| Texte::balise(x)).ok_or_else(|| refus!("{} {} : rien dans l'entrepôt déposé", code, article));
        }
        let (None, Some(idcc)) = (&e.fichier, &e.idcc) else {
            let octets = (self.lire)(chemin)?;
            return match article {
                Some(point) => {
                    let page = socle::texte::lettres(&octets);
                    let [on_fait, ..] = point_de_la_page(&page, point).ok_or_else(|| refus!("la page des décisions n'a pas de point {}", point))?;
                    Ok(Texte::ecrit(on_fait))
                }
                None => Ok(Texte::du_fichier(chemin, &octets)),
            };
        };
        let article = article.as_deref().map(Kaliarti::lire).transpose()?.ok_or_else(|| refus!("un article de convention se dit par son lien"))?;
        if !self.conventions.contains_key(idcc) {
            let brut = socle::texte::lettres(&(self.lire)(chemin)?);
            self.conventions.insert(idcc.clone(), socle::forme::lire_texte(&brut, "Le texte de la convention ne se lit pas.")?);
        }
        let texte = self.conventions.get(idcc).and_then(|c| Texte::de_la_convention(c, &article));
        texte.ok_or_else(|| refus!("{} : rien dans le texte de {}", article, idcc))
    }

    /// Les articles `cles` d'un entrepot.
    fn articles(&self, entrepot: &str, cles: &BTreeSet<Cle>) -> R<BTreeMap<Cle, String>> {
        let octets = (self.lire)(entrepot)?;
        let mut lecteur = std::io::BufReader::with_capacity(1 << 16, flate2::read::MultiGzDecoder::new(&octets[..]));
        let voulues: BTreeMap<String, &Cle> = cles.iter().map(|c| (format!("{{\"cle\": [\"{}\", \"{}\"", c.0, c.1), c)).collect();
        let mut lus: BTreeMap<Cle, String> = BTreeMap::new();
        let mut ligne = String::new();
        while lecteur.read_line(&mut ligne).map_err(|e| refus!("{} : {}", entrepot, e))? > 0 {
            let tete = ligne.match_indices('"').nth(5).map(|(i, _)| &ligne[..=i]);
            if let Some(cle) = tete.and_then(|t| voulues.get(t)) {
                let xml = ValeurIllisible::des_octets(ligne.as_bytes()).and_then(|v| v.sous("xml")?.lue::<String>());
                lus.entry((*cle).clone()).or_default().push_str(&xml.ok_or_else(|| refus!("{} : {} de {} ne se lit pas", entrepot, cle.1, cle.0))?);
            }
            ligne.clear();
        }
        Ok(lus)
    }
}

/// LE POINT `point` DE LA PAGE DES DECISIONS : ce qu'on fait, les mots de Leandre, le jour de sa confirmation.
pub fn point_de_la_page<'a>(page: &'a str, point: &str) -> Option<[&'a str; 3]> {
    let rangees = page.lines().map(|l| l.trim_matches('|').split('|').map(str::trim).collect::<Vec<_>>());
    rangees.filter_map(|r| <[&str; 5]>::try_from(r).ok()).find(|[numero, ..]| *numero == point).map(|[_, _, on_fait, mots, confirmee]| [on_fait, mots, confirmee])
}

fn endroit(o: &Objet) -> R<Endroit> {
    o.lire_cles(&ENDROIT, "La source d'une donnée ne se lit pas.")
}
