use socle::echec::{refus, R};
use socle::pays::{CodePays, Pays};

use crate::fiche::CodeNationalite;

pub fn code_du_pays(iso: &CodePays) -> R<CodeNationalite> {
    let listes = &crate::regles::regles()?.nationalites;
    Ok(if *iso == CodePays::france() {
        CodeNationalite::Francaise
    } else if listes.union_europeenne.etats.contains(iso) {
        CodeNationalite::UnionEuropeenne
    } else if listes.espace_economique_europeen.etats.contains(iso) {
        CodeNationalite::HorsUnionEuropeenne
    } else {
        CodeNationalite::Inconnue
    })
}

pub fn codification(p: &Pays) -> R<CodeNationalite> {
    if crate::regles::regles()?.nationalites.hors_des_traites.etats.contains(&p.code) {
        return code_du_pays(&p.code);
    }
    match &p.rattachement {
        Some(r) => crate::regles::regles()?.manieres.nationalite_d_un_territoire.pays.fait(|c| match c {
            crate::manieres::PaysDUnTerritoire::DeRattachement => code_du_pays(r),
        }),
        None => code_du_pays(&p.code),
    }
}

/// Les pays de nationalite qu'une liste offre (la case « Nationalité » de la fiche, la question du formulaire), tries par
/// nom.
pub fn servir() -> R<Vec<Pays>> {
    let mut l = (*socle::pays::liste()?).clone();
    l.sort_by_cached_key(|p| socle::pays::cle_de_nom(&p.nom));
    Ok(l)
}

/// CE QU'UNE FICHE DIT DE LA NATIONALITE : le code choisi (`code_nationalite_dsn`), le pays de la liste
/// (`pays_nationalite`), le pays ecrit hors de la liste (`pays_nationalite_hors_liste`, sans blancs), chacun `None`
/// quand elle ne le dit pas ; et qui elle nomme, pour les refus.
#[derive(Debug, Clone)]
pub struct Nationalite {
    pub code: Option<CodeNationalite>,
    pub pays: Option<CodePays>,
    pub hors: Option<String>,
    pub qui: String,
}

impl Nationalite {
    pub fn nouvelle(code: Option<CodeNationalite>, pays: Option<CodePays>, hors: Option<&str>, qui: Option<String>) -> Nationalite {
        let hors = hors.map(str::trim).filter(|t| !t.is_empty()).map(str::to_string);
        let qui = match qui {
            Some(nomme) => nomme,
            None => "ce salarié".to_string(),
        };
        Nationalite { code, pays, hors, qui }
    }
}

/// Ce qui ne va pas dans le pays de nationalite ecrit hors de la liste (`pays_nationalite_hors_liste`), avant toute
/// codification : un pays de la liste a cote, ou un pays que la liste connait (son nom ou son code). `None` : rien a
/// dire (pas de pays hors liste, ou un pays que la liste ne connait pas).
pub fn faute_hors_liste(fiche: &Nationalite) -> R<Option<String>> {
    let Some(hors) = fiche.hors.clone() else { return Ok(None) };
    if let Some(pays) = fiche.pays.clone() {
        return Ok(Some(format!(
            "La fiche de {} dit deux pays de nationalité : {} dans la liste, et « {} » hors de la liste. Gardez l'un ou \
             l'autre sur sa fiche ({}) : le pays de la liste, dont la nationalité DSN se déduit, ou le pays hors de la liste \
             avec la nationalité choisie.",
            fiche.qui,
            pays,
            hors,
            crate::page!(Salaries)
        )));
    }
    let connu = match socle::pays::du_nom(&hors)? {
        Some(p) => Some(p),
        None if hors.chars().count() == 2 => socle::pays::du_code(&hors)?,
        None => None,
    };
    Ok(connu.map(|p| {
        format!(
            "Le pays de nationalité de {} (« {} ») est dans la liste ({}, {}) : le choisir dans « Nationalité » et vider \
             « Pays de nationalité absent de la liste ».",
            fiche.qui,
            hors,
            p.nom,
            p.code
        )
    }))
}

/// Le code a declarer en `S21.G00.30.013` pour une fiche salarie. Refus : pas de code ; un 03 sans pays de nationalite
/// (la fiche ne dit pas si c'est l'EEE ou le reste du monde) ; un pays et un code qui se contredisent. Un pays de
/// nationalite hors de la liste livree (`socle::pays`) refuse aussi, sauf ecrit comme tel (`pays_nationalite_hors_liste`) :
/// la codification est alors celle que l'administrateur a choisie.
pub fn codification_ue(fiche: &Nationalite) -> R<Option<CodeNationalite>> {
    use CodeNationalite::{Francaise, HorsUnionEuropeenne, Inconnue, UnionEuropeenne};
    let code = fiche.code;
    if let Some(m) = faute_hors_liste(fiche)? {
        return Err(refus(m));
    }
    if let Some(hors) = fiche.hors.clone() {
        return match code {
            None => Err(socle::refus!(
                "Le pays de nationalité de {} (« {} ») n'est pas dans la liste du logiciel. Choisissez sur \
                 sa fiche ({}) ce que la DSN en déclare : Union européenne, Espace économique européen hors Union, ou reste du monde.",
                fiche.qui,
                hors,
                crate::page!(Salaries)
            )
            .selon(&crate::avis::textes()?.nationalite_declaree)),
            Some(Francaise) => Err(socle::refus!(
                "La fiche de {} dit la nationalité française (01) et un pays de nationalité hors de la liste (« {} ») : \
                 la France est dans la liste. Choisissez 02, 03 ou 04, ou la France dans « Nationalité », sur sa fiche ({}).",
                fiche.qui,
                hors,
                crate::page!(Salaries)
            )),
            Some(c) => Ok(Some(c)),
        };
    }
    let Some(pays) = fiche.pays.clone() else {
        return match code {
            None => Ok(None),
            Some(HorsUnionEuropeenne) => Err(socle::refus!(
                "La nationalité de {} est « Espace économique européen hors Union » (Islande, Liechtenstein, \
                 Norvège, Suisse, Andorre, Monaco, Saint-Marin) sans pays de nationalité. Choisissez sa nationalité sur sa fiche ({}).",
                fiche.qui,
                crate::page!(Salaries)
            )
            .selon(&crate::avis::textes()?.nationalite_declaree)),
            Some(c) => Ok(Some(c)),
        };
    };
    // LE PAYS SE LIT DANS LA LISTE LIVREE (`socle::pays`) : un code qu'elle ne connait pas refuse ; un territoire
    // prend la codification de son pays de rattachement.
    let Some(p) = socle::pays::du_code(&pays)? else {
        return Err(refus(socle::pays::inconnu_nationalite(&format!("Le pays de nationalité de {}", fiche.qui), &pays)));
    };
    let iso = p.code.clone();
    let attendu = codification(&p)?;
    match code {
        Some(c)
            if c != attendu
                && !matches!((c, attendu), (HorsUnionEuropeenne, Inconnue) | (Inconnue, HorsUnionEuropeenne) | (UnionEuropeenne, HorsUnionEuropeenne)) => Err(socle::refus!(
            "La fiche de {} porte le code de nationalité {}, et le pays {}, qui se déclare {} : choisissez sa nationalité \
             sur sa fiche ({}) et enregistrez.",
            fiche.qui,
            c,
            iso,
            attendu,
            crate::page!(Salaries)
        )),
        _ => Ok(Some(attendu)),
    }
}
