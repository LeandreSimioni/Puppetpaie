//! LES LIBELLES COURTS DES EXPORTS COMPTABLES : ce qui ne tient pas dans une zone du format du logiciel du comptable
//! (le libelle d'une ecriture, l'intitule d'un compte), la valeur courte que le moteur propose, et celle que la compagnie
//! a validee (`documents::libelles_courts`). L'export la lit ; sans elle, il se refuse et renvoie ici. Une route rend
//! l'ecran de ce qui depasse (sous les ecritures comptables, dans l'ecran des etats), une autre enregistre.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use documents::libelles_courts::{self as lc, Depasse, FormatBorne, Quoi};
use documents::plan_comptable::FormatDExport;
use droit::contexte::Contexte;
use socle::echec::{erreur, Echec, R};

use crate::catalogue::{Acte, Affiche, Ecran, Fiche, Forme, Place, Refus, Route, FORME, OPERATION};
use crate::declaration::{charge, dit, Legende, ParSaForme, ValeurDeLaCharge};
use crate::ecran::{ApresLeGeste, EcranRendu};
use crate::enveloppe::{en_json, Charge, Dite, Phrase, Porte, Rendu};

const FORMAT: Legende = dit("Format", "le format des écritures, celui d'un logiciel du comptable ; absent : celui du logiciel que les écritures proposent");


/// Les routes de ce module, et leurs fiches.
pub const ROUTES: &[Fiche] = &[
    Fiche {
        route: Route::LibellesCourts,
        geste: "Dire les libellés trop longs pour le format du comptable, et leur valeur courte.",
        charge: &ChargeLire::CHARGE,
        exemple: r#"{}"#,
        rend: "format, nom, et l'écran : une case par libellé trop long (sa clé quoi:cle, son texte long, sa zone, ce qu'elle montre : la valeur validée, sinon la proposition du moteur) ; le geste qui les enregistre",
        refus: &[OPERATION, FORME],
        acte: Acte::Lit,
        phrase: 160,
        // Un rang de l'ecran des etats se deplie sur elle, sous les ecritures comptables.
        ecran: Ecran::Deplie(crate::catalogue::Place::Exports),
    },
    Fiche {
        route: Route::LibellesCourtsEnregistrer,
        geste: "Valider la valeur courte de libellés trop longs pour le format du comptable.",
        charge: &ChargeEnregistrer::CHARGE,
        exemple: r#"{"format":"ximport","courts":{}}"#,
        rend: "ce que rend libelles-courts, après l'enregistrement, et sa phrase ; aucun libellé : rien n'est écrit",
        refus: &[
            Refus { classe: socle::echec::Classe::Refuse, corriger: "la valeur que la phrase nomme : vide, trop longue, ou d'un libellé qui ne dépasse pas ; rien n'est écrit" },
            FORME,
        ],
        acte: Acte::Ecrit,
        phrase: 160,
        // L'ecran que rend libelles-courts l'enregistre.
        ecran: Ecran::Geste(Place::Exports),
    },
];

/// Une route de ce module, branchee sur l'enveloppe.
pub fn route(porte: &Porte, charge: &Charge) -> R<Rendu> {
    match porte.route {
        Route::LibellesCourts => en_json(libelles_courts(porte.ctx, charge.lire()?)?),
        Route::LibellesCourtsEnregistrer => en_json(enregistrer(porte.ctx, charge.lire()?)?),
        autre => Err(crate::enveloppe::route_inconnue(autre.nom())),
    }
}

impl Dite for Libelles {
    fn phrase(&self) -> Option<&Phrase> {
        self.phrase.as_ref()
    }
}

charge! {
    /// La charge de « libelles-courts » : le format, celui du logiciel retenu s'il n'est pas dit.
    #[derive(Debug, Clone, Serialize)]
    pub(crate) struct ChargeLire {
        #[serde(default, deserialize_with = "format_ou_aucun", skip_serializing_if = "Option::is_none")]
        format: Option<FormatDExport> = FORMAT,
    }
}

impl ChargeLire {
    /// La charge qui lit les libelles trop longs pour le format `format` : celle du rang qui se deplie sur eux, sous les
    /// ecritures comptables (`archives`).
    pub(crate) fn du_format(format: FormatDExport) -> ChargeLire {
        ChargeLire { format: Some(format) }
    }
}

/// CE QU'IL Y A A RACCOURCIR POUR LE FORMAT `format`, en une phrase : rien (`None`) quand il ne borne pas ses libelles ou
/// que tous y tiennent. L'ecran des etats la montre sur le rang qui se deplie sur eux (`libelles-courts`).
pub(crate) fn a_raccourcir(ctx: &Contexte, format: FormatDExport) -> R<Option<Phrase>> {
    let Some(borne) = FormatBorne::de(format) else { return Ok(None) };
    let trop = depasses(ctx, format)?;
    if trop.is_empty() {
        return Ok(None);
    }
    let reste = trop.iter().filter(|d| d.court.is_none()).count();
    Ok(Some(if reste == 0 {
        socle::phrase!("{} : {}, chacun a sa valeur courte.", borne.nom(), socle::ecran::compte(trop.len(), "libellé trop long", "libellés trop longs"))
    } else {
        socle::phrase!("{} : {}, {} sans valeur courte.", borne.nom(), socle::ecran::compte(trop.len(), "libellé trop long", "libellés trop longs"), reste)
    }))
}

charge! {
    /// La charge de « libelles-courts-enregistrer » : le format, et les valeurs courtes validees.
    #[derive(Debug)]
    struct ChargeEnregistrer {
        #[serde(default, deserialize_with = "format_ou_aucun")]
        format: Option<FormatDExport> = FORMAT,
        courts: BTreeMap<CleDUnLibelle, Option<String>> = dit("Libellés courts", "{quoi:cle : court} : la clé de chaque case que libelles-courts rend, et la valeur validée (la proposition, ou une autre), de la largeur de sa zone au plus"),
    }
}

/// Le format d'une charge : absent, `null` ou vide (la page n'a pas de format choisi : son menu est vide), aucun ;
/// sinon un format d'export, ou le refus qui le dit.
fn format_ou_aucun<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<FormatDExport>, D::Error> {
    match Option::<String>::deserialize(d)? {
        None => Ok(None),
        Some(t) if t.is_empty() => Ok(None),
        Some(t) => FormatDExport::lire(&t).map(Some).map_err(|e| serde::de::Error::custom(e.phrase)),
    }
}

/// CE QU'UNE VALEUR COURTE REMPLACE (`quoi`) ET SA CLE (le libelle long, le numero du compte), ecrits `quoi:cle` : la cle
/// de sa case dans l'ecran des libelles courts, et dans la charge qui les enregistre.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct CleDUnLibelle {
    quoi: Quoi,
    cle: String,
}

impl CleDUnLibelle {
    /// La cle ecrite : `quoi:cle`.
    fn ecrite(&self) -> String {
        let quoi = match self.quoi {
            Quoi::Libelle => "libelle",
            Quoi::Compte => "compte",
            Quoi::Compagnie => "compagnie",
        };
        format!("{}:{}", quoi, self.cle)
    }
}

impl Serialize for CleDUnLibelle {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.ecrite())
    }
}

impl<'de> Deserialize<'de> for CleDUnLibelle {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<CleDUnLibelle, D::Error> {
        let t = String::deserialize(d)?;
        let quoi = |q: &str| match q {
            "libelle" => Some(Quoi::Libelle),
            "compte" => Some(Quoi::Compte),
            "compagnie" => Some(Quoi::Compagnie),
            _ => None,
        };
        match t.split_once(':').and_then(|(q, cle)| quoi(q).map(|quoi| CleDUnLibelle { quoi, cle: cle.to_string() })) {
            Some(c) => Ok(c),
            None => Err(serde::de::Error::custom(format!("« {} » n'est pas la clé d'un libellé que libelles-courts rend (libelle:…, compte:…, compagnie:…)", t))),
        }
    }
}

impl ValeurDeLaCharge<ParSaForme> for BTreeMap<CleDUnLibelle, Option<String>> {
    const FORME: Forme = Forme::Objet;
}

/// CE QUE REND L'ECRAN DES LIBELLES COURTS : le format et son nom, sa phrase, et l'ecran qui se pose a la place de celui ou
/// l'on a choisi ou enregistre (`apres`) : une case par libelle trop long (dit sous elle : sa zone), et le geste qui les
/// enregistre. Le format est celui que les ecritures comptables ont choisi : l'ecran des etats se deplie ici.
#[derive(Serialize)]
struct Libelles {
    #[serde(skip_serializing_if = "Option::is_none")]
    format: Option<FormatDExport>,
    #[serde(skip_serializing_if = "Option::is_none")]
    nom: Option<&'static str>,
    /// Ce qu'un geste vient de faire ; l'ecran qu'on lit n'en a pas.
    #[serde(skip_serializing_if = "Option::is_none")]
    phrase: Option<Phrase>,
    apres: ApresLeGeste,
    #[serde(flatten)]
    ecran: EcranRendu<FormatChoisi, CleDUnLibelle>,
}

/// Le format des libelles : la charge du geste qui les enregistre.
#[derive(Debug, Serialize)]
struct FormatChoisi {
    #[serde(skip_serializing_if = "Option::is_none")]
    format: Option<FormatDExport>,
}

const ENREGISTRER: Affiche = Affiche::new("Enregistrer");

impl Libelles {
    /// L'ecran du format `format` (aucun : aucun choisi), son nom, ce qui y depasse (`lignes`, une case chacune) et ce
    /// qu'il en dit.
    fn de(format: Option<FormatDExport>, nom: Option<&'static str>, lignes: Vec<Ligne>, dit: Phrase) -> Libelles {
        use crate::fiches::CaseDeLaFiche;
        let cases: Vec<CaseDeLaFiche<CleDUnLibelle>> = lignes
            .into_iter()
            .map(|l| CaseDeLaFiche::de_son_libelle(CleDUnLibelle { quoi: l.quoi, cle: l.cle }, l.long, Forme::Texte, socle::ecriture::ValeurDeCase::de(&l.valeur)).disant(vec![l.zone]))
            .collect();
        let enregistrer = (!cases.is_empty()).then(|| crate::ecran::EnregistrerLEcran::de(Route::LibellesCourtsEnregistrer, FormatChoisi { format }, "courts", ENREGISTRER));
        let encart = crate::Encart::de(socle::ecran::EtatDEcran::Information, "", dit.to_string());
        let ecran = EcranRendu { encarts: vec![encart], cases, enregistrer, ..EcranRendu::vide() };
        Libelles { format, nom, phrase: None, apres: ApresLeGeste::PoserLEcran, ecran }
    }
}

/// Une valeur trop longue : ce qu'elle est et sa cle, la zone en mots, son texte long, la valeur validee si elle tient,
/// et ce que sa case montre (`valeur` : la validee, sinon la proposition du moteur).
struct Ligne {
    quoi: Quoi,
    cle: String,
    zone: String,
    long: String,
    court: Option<String>,
    valeur: String,
}

/// Le format de la charge, ou celui du logiciel retenu ; `None` s'il n'y en a pas.
fn format_de(ctx: &Contexte, format: Option<FormatDExport>) -> R<Option<FormatDExport>> {
    match format {
        Some(f) => Ok(Some(f)),
        None => documents::etats_compta::format_retenu(ctx),
    }
}

/// Ce qui depasse les zones de `format`, sur tous les mois de la compagnie.
fn depasses(ctx: &Contexte, format: FormatDExport) -> R<Vec<Depasse>> {
    let journal = envois::journal::lu(&ctx.racine)?;
    let porteurs = compagnie::etat_dsn::porteurs_des_corrections(ctx, &journal, None)?;
    documents::etats_compta::trop_longs(ctx, format, &journal.departs, &porteurs)
}

fn zone(d: &Depasse) -> String {
    match d.quoi {
        Quoi::Libelle => format!("Libellé, {} caractères et le mois", d.largeur),
        Quoi::Compte => format!("Compte {}, {} caractères", d.cle, d.largeur),
        Quoi::Compagnie => format!("Nom de la compagnie, {} caractères", d.largeur),
    }
}

/// LIRE : ce qui depasse, sa proposition, sa valeur validee.
fn libelles_courts(ctx: &Contexte, c: ChargeLire) -> R<Libelles> {
    let (format, borne) = match format_de(ctx, c.format)? {
        None => return Ok(Libelles::de(None, None, Vec::new(), Phrase::fixe("Aucun logiciel du comptable retenu : rien à raccourcir."))),
        Some(f) => match FormatBorne::de(f) {
            Some(b) => (f, b),
            None => {
                let phrase = socle::phrase!("Le format « {} » ne borne pas ses libellés : rien à raccourcir.", f);
                return Ok(Libelles::de(Some(f), None, Vec::new(), phrase));
            }
        },
    };
    let trop = depasses(ctx, format)?;
    // Ce que la case montre : le court que la compagnie a ecrit, ou ce que le logiciel propose, sans redire une autre
    // valeur de la meme sorte (deux lignes d'ecriture, deux comptes, ne se confondent pas).
    let mut par_sorte: BTreeMap<Quoi, Vec<(usize, Depasse)>> = BTreeMap::new();
    for (i, d) in trop.into_iter().enumerate() {
        par_sorte.entry(d.quoi).or_default().push((i, d));
    }
    let mut rangees: Vec<(usize, Ligne)> = Vec::new();
    for (_, sorte) in par_sorte {
        let mut ecrits: Vec<(usize, Depasse, String)> = Vec::new();
        let mut a_proposer: Vec<(usize, Depasse)> = Vec::new();
        for (i, d) in sorte {
            match d.court.clone() {
                Some(court) => ecrits.push((i, d, court)),
                None => a_proposer.push((i, d)),
            }
        }
        let prises: Vec<&str> = ecrits.iter().map(|(_, _, c)| c.as_str()).collect();
        let longs: Vec<(&str, usize)> = a_proposer.iter().map(|(_, d)| (d.long.as_str(), d.largeur)).collect();
        let proposees = lc::proposer_sans_doublon(&longs, &prises);
        let ligne = |d: Depasse, valeur: String| Ligne { quoi: d.quoi, zone: zone(&d), cle: d.cle, long: d.long, court: d.court, valeur };
        rangees.extend(ecrits.into_iter().map(|(i, d, c)| (i, ligne(d, c))));
        rangees.extend(a_proposer.into_iter().zip(proposees).map(|((i, d), p)| (i, ligne(d, p))));
    }
    rangees.sort_by_key(|(i, _)| *i);
    let libelles: Vec<Ligne> = rangees.into_iter().map(|(_, l)| l).collect();
    let reste = libelles.iter().filter(|l| l.court.is_none()).count();
    let phrase = if libelles.is_empty() {
        socle::phrase!("Tous les libellés tiennent dans le format {}.", borne.nom())
    } else if reste == 0 {
        socle::phrase!("{} : {} libellés trop longs, chacun a sa valeur courte.", borne.nom(), libelles.len())
    } else {
        socle::phrase!("{} : {} libellés trop longs, {} sans valeur courte. Garder ou changer chaque proposition, puis enregistrer.", borne.nom(), libelles.len(), reste)
    };
    Ok(Libelles::de(Some(format), Some(borne.nom()), libelles, phrase))
}

/// Le refus d'une valeur : sa phrase, et sa cle a part (il se dit seul, sans ce qui manque pour demarrer).
fn faute(phrase: String, cle: &str) -> Echec {
    let a_part = socle::echec::Lieu { cle: Some(cle.to_string()), ..Default::default() };
    Echec { a_part: Some(a_part.into()), ..erreur(socle::echec::Classe::Refuse, phrase) }
}

/// ENREGISTRER : chaque valeur se verifie (un libelle qui depasse, une valeur non vide qui tient) ; une seule faute et
/// rien ne s'ecrit.
fn enregistrer(ctx: &Contexte, c: ChargeEnregistrer) -> R<Libelles> {
    let Some(format) = format_de(ctx, c.format)? else {
        return Err(erreur(socle::echec::Classe::Refuse, "Aucun logiciel du comptable retenu : aucun libellé court ne s'enregistre. Le choisir dans les Exports."));
    };
    let Some(borne) = FormatBorne::de(format) else {
        return Err(faute(format!("Le format « {} » ne borne pas ses libellés : il n'a pas de libellé court.", format), format.as_str()));
    };
    if c.courts.is_empty() {
        let phrase = socle::phrase!("Aucun libellé court à enregistrer pour {} : rien n'est écrit.", borne.nom());
        return Ok(Libelles { phrase: Some(phrase.clone()), ..Libelles::de(Some(format), Some(borne.nom()), Vec::new(), phrase) });
    }
    let trop: Vec<Depasse> = depasses(ctx, format)?;
    let mut fichier = lc::lire(&ctx.racine)?;
    let courts = fichier.formats.entry(borne).or_default();
    let mut vus = BTreeSet::new();
    for (v, court) in &c.courts {
        // La faute nomme la case, par sa cle (`quoi:cle`).
        let case = v.ecrite();
        let Some(d) = trop.iter().find(|d| d.quoi == v.quoi && d.cle == v.cle) else {
            return Err(faute(format!("« {} » n'est pas un libellé trop long pour {} : rien n'est enregistré.", v.cle, borne.nom()), &case));
        };
        let vide = || faute(format!("La valeur courte de « {} » est vide : rien n'est enregistré.", d.long), &case);
        let Some(court) = court.as_deref() else { return Err(vide()) };
        let court = court.split_whitespace().collect::<Vec<_>>().join(" ");
        if court.is_empty() {
            return Err(vide());
        }
        let n = court.chars().count();
        if n > d.largeur {
            return Err(faute(format!("« {} » a {} caractères, la zone en prend {} pour {} : la raccourcir, rien n'est enregistré.", court, n, d.largeur, borne.nom()), &case));
        }
        if !vus.insert((v.quoi, v.cle.clone())) {
            return Err(faute(format!("« {} » est donné deux fois : rien n'est enregistré.", d.long), &case));
        }
        courts.poser(v.quoi, v.cle.clone(), court);
    }
    if fichier.quoi.is_none() {
        fichier.quoi = Some("Les libellés courts que la compagnie a validés, par format du logiciel du comptable (Exports, « Libellés courts »).".to_string());
    }
    lc::ecrire(&ctx.racine, &fichier)?;
    let mut r = libelles_courts(ctx, ChargeLire { format: Some(format) })?;
    let reste = depasses(ctx, format)?.iter().filter(|d| d.court.is_none()).count();
    let suite = if reste == 0 { format!("chaque libellé trop long pour {} a sa valeur courte", borne.nom()) } else { format!("{} encore sans valeur courte pour {}", reste, borne.nom()) };
    r.phrase = Some(socle::phrase!("{} enregistré{} ; {}.", socle::ecran::compte(c.courts.len(), "libellé court", "libellés courts"), if c.courts.len() > 1 { "s" } else { "" }, suite));
    Ok(r)
}
