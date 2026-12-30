//! LES TEXTES DEPOSES : une donnee y designe une phrase par ses premiers mots, et la phrase en sort entiere.
use std::collections::{BTreeMap, BTreeSet};
use std::io::BufRead;

use serde::Deserialize;
use socle::echec::R;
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
    phrases: Vec<TexteDit>,
}

const PHRASES: &str = "phrases";
const CITATION: &str = "citation";
const ENDROIT: [&str; 5] = ["fichier", "article", "idcc", "lien", PHRASES];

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

/// Un fichier de donnees : son nom, et ce qu'il porte.
pub struct Donnee {
    pub nom: String,
    pub texte: String,
}

/// L'article d'un code, dans un entrepot de la DILA.
pub type Cle = (String, String);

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
                if !LUES_COUPEES.iter().any(|l| ou.starts_with(l)) {
                    fautes.push(format!("{} : une citation ne se recopie pas, la donnée désigne ses `phrases`", ou));
                }
                None
            });
            o.clone().echanger(PHRASES, CITATION, &mut |_, o| {
                if let Ok(Endroit { fichier: Some(fichier), article: Some(article), .. }) = endroit(o) {
                    if let Some((entrepot, code)) = fichier.split_once('#') {
                        voulus.entry(entrepot.to_string()).or_default().insert((code.to_string(), article));
                    }
                }
                None
            });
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

    // MIGRATION DEBUT
    pub fn migrer(&mut self, o: &Objet, voulus: &BTreeMap<String, BTreeSet<Cle>>) -> Result<(Vec<String>, String), String> {
        #[derive(Deserialize)]
        struct Ancien {
            citation: String,
        }
        for (entrepot, cles) in voulus {
            if !self.entrepots.contains_key(entrepot) {
                let a = self.articles(entrepot, cles).map_err(|e| e.en_lignes())?;
                self.entrepots.insert(entrepot.clone(), a);
            }
        }
        let a: Ancien = o.lire_cles(&["citation"], "x").map_err(|e| e.en_lignes())?;
        let mut e = o.lire_cles::<EndroitSans>(&["fichier", "article", "idcc", "lien"], "x").map_err(|e| e.en_lignes())?.endroit();
        let debuts = self.texte(&e).map_err(|e| e.phrase)?.debuts_de(&a.citation)?;
        e.phrases = debuts.iter().map(|d| TexteDit::lire(d).unwrap()).collect();
        let dite = self.citation(&e).map_err(|e| e.phrase)?;
        Ok((debuts, dite))
    }
    // MIGRATION FIN

    fn citation(&mut self, e: &Endroit) -> R<String> {
        self.texte(e)?.citation(&e.phrases)
    }

    /// Le texte de cet endroit.
    fn texte(&mut self, e: &Endroit) -> R<&Texte> {
        let article = match (&e.fichier, &e.idcc) {
            (Some(f), _) if f.contains('#') => e.article.clone(),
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
            return Ok(Texte::du_fichier(chemin, &(self.lire)(chemin)?));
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
                lus.entry((*cle).clone()).or_default().extend(xml);
            }
            ligne.clear();
        }
        Ok(lus)
    }
}

fn endroit(o: &Objet) -> R<Endroit> {
    o.lire_cles(&ENDROIT, "La source d'une donnée ne se lit pas.")
}

// MIGRATION DEBUT
#[derive(Deserialize)]
struct EndroitSans {
    fichier: Option<String>,
    article: Option<String>,
    idcc: Option<Idcc>,
    lien: Option<socle::adresse::Url>,
}
impl EndroitSans {
    fn endroit(self) -> Endroit {
        Endroit { fichier: self.fichier, article: self.article, idcc: self.idcc, lien: self.lien, phrases: Vec::new() }
    }
}
// MIGRATION FIN
