//! Les clauses conventionnelles (`clauses-conventionnelles-base.json`) contre `clauses/` : profil, preavis, lecture des
//! baremes, paliers, clause d'annexe, indemnites, prime d'anciennete. Des blocs (une grille par jeu de parametres, ses
//! resultats resumes par leur empreinte, `typee::empreinte`) et des cas lisibles (un resultat type par cas). Les grilles
//! (`clauses/grilles.json`) sont les entrees : une fiche s'y ecrit en texte et se lit par la porte du socle, comme une
//! fiche du releve. `PUPPETPAIE_REECRIRE_ORACLES=1` reecrit les references.

use crate::outils::typee::{cas_de, chemin_donnee, empreinte, jouer, lire_chemin, Rendu};
use crate::outils::typee::lu;
use droit::clauses::{self as c, Bande, DitParLEngagement, Indemnite, PreavisDit, Prime, Profil, Retraite, Tranche};
use droit::fiche::{ChampsSalarie, Idcc, Statut};
use serde::{Deserialize, Serialize};
use socle::date::{Anciennete, Duree, Jour};
use socle::echec::R;
use socle::grandeurs::{MoisDeSalaire, Montant};

// ------------------------------------------------------------- les entrees

/// Ce qu'un engagement de la grille dit du salarie.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Eng {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub statut: Option<Statut>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metier: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cadre: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub debut: Option<Jour>,
    /// Le niveau que la carte dit (`saisie::Carte.niveau`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub niveau: Option<String>,
}

/// Un profil de la grille (`{categorie, grille}`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Prof {
    pub categorie: Option<String>,
    pub grille: Option<String>,
}

/// Les grilles : les entrees que chaque bloc croise.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Grilles {
    pub fiches: Vec<String>,
    pub engagements: Vec<Option<Eng>>,
    pub anc_p: Vec<String>,
    pub ages_p: Vec<Option<String>>,
    pub annees: Vec<String>,
    pub profs: Vec<Prof>,
    pub motifs: Vec<Option<String>>,
    pub motifs_l: Vec<Option<String>>,
    pub anc_l: Vec<String>,
    pub refs_peu: Vec<String>,
    pub ages_l: Vec<Option<String>>,
    pub anc: Vec<String>,
    pub refs: Vec<String>,
    pub fiches_p: Vec<String>,
    pub eng_p: Vec<Option<Eng>>,
    pub jours: Vec<Jour>,
    pub jauges: Vec<Option<String>>,
}

pub(crate) fn grilles() -> Grilles {
    lire_chemin(&chemin_donnee("clauses/grilles.json"))
}

/// Le salaire de reference d'un oracle, ecrit en texte.
fn reference_lue(s: &str) -> Montant {
    socle::grandeurs::lu::texte(s).unwrap()
}

/// L'anciennete d'un oracle, en mois, ecrite en texte : lue par sa porte.
fn anc(s: &str) -> Anciennete {
    lu(&socle::ecriture::json_en_ligne(s))
}

/// Une anciennete lue d'un nombre d'annees.
#[derive(Deserialize)]
struct AnneesLues(#[serde(deserialize_with = "Anciennete::en_annees")] Anciennete);

/// L'age d'un oracle, en annees, ecrit en texte : lu par sa porte.
fn age_lu(s: &str) -> Anciennete {
    lu::<AnneesLues>(&socle::ecriture::json_en_ligne(s)).0
}

/// La fiche ecrite `texte`, avec la case `cle` posee a `valeur` (un texte).
pub(crate) fn avec(texte: &str, cle: &str, valeur: &str) -> String {
    let corps = texte.trim().strip_prefix('{').and_then(|t| t.strip_suffix('}')).unwrap().trim();
    let case = format!("{}: {}", socle::ecriture::json_en_ligne(cle), socle::ecriture::json_en_ligne(valeur));
    if corps.is_empty() {
        format!("{{{}}}", case)
    } else {
        format!("{{{}, {}}}", corps, case)
    }
}

/// La fiche du releve, lue par sa forme : celle que la forme refuse ne parvient pas au droit.
pub(crate) fn champs(texte: &str) -> R<ChampsSalarie> {
    socle::forme::lire_texte(texte, "la fiche du releve")
}

/// Ce qu'un engagement dit du salarie, lu comme le lit `engagement::solde` : une case vide ne dit rien ; un debut
/// illisible, sa forme l'a refuse.
pub(crate) fn dit(e: Option<&Eng>) -> R<DitParLEngagement> {
    let Some(e) = e else { return Ok(DitParLEngagement::default()) };
    let dite = |v: &Option<String>| v.clone().filter(|s| !s.is_empty());
    // Les codes de l'oracle sont du catalogue : ils ne lisent aucune compagnie.
    let metier = dite(&e.metier).map(|c| droit::emplois::CodeEmploi::lire(&c).and_then(|c| c.du_catalogue_ou_de_la_nomenclature())).transpose()?;
    let niveau = dite(&e.niveau).map(|n| droit::minima::CleDeGrille::lire(&n)).transpose()?;
    Ok(DitParLEngagement { statut: e.statut, metier, debut: e.debut, niveau })
}

/// Une categorie dans la convention des oracles, ou son vide (`""` : rien n'est dit).
pub(crate) fn categorie_dite(t: Option<&str>) -> Option<droit::fiche::CategorieConventionnelle> {
    t.filter(|t| !t.is_empty()).map(|t| match droit::fiche::CategorieConventionnelle::de_la_convention(t) {
        Ok(cat) => cat,
        Err(e) => panic!("la catégorie {:?} de l'oracle n'en est pas une : donnee invalide ({})", t, e.phrase),
    })
}

/// Une annexe de la CCNEAC des oracles : celle de la case de la fiche Employeur, que la compagnie choisit dans sa
/// liste ; un texte hors de la liste (`""`, `"10"`, `"zzz"`) ne dit aucune annexe.
pub(crate) fn annexe_dite(t: &str) -> Option<droit::fiche::AnnexeConvention> {
    droit::fiche::AnnexeConvention::du_code(t)
}

pub(crate) fn profil_de(p: &Prof) -> Profil {
    let grille = p.grille.as_deref().map(|g| match droit::minima::CleDeGrille::lire(g) {
        Ok(g) => g,
        Err(e) => panic!("la grille {:?} de l'oracle n'en est pas une : donnee invalide ({})", g, e.phrase),
    });
    let categorie = categorie_dite(p.categorie.as_deref());
    Profil { categorie, grille, source: String::new(), annexe_a_dire: None }
}

// ------------------------------------------------------------- les calculs

/// Le motif de rupture d'un oracle (S21.G00.62.002) : un code hors de la liste de la norme est une donnee invalide, que
/// le test refuse en la nommant.
pub(crate) fn motif_lu(m: Option<&str>) -> Option<droit::natures::MotifDeRupture> {
    m.map(|c| droit::natures::MotifDeRupture::du_code(c).unwrap_or_else(|| panic!("le motif {:?} de l'oracle n'est pas un code de S21.G00.62.002 : donnee invalide", c)))
}

/// L'IDCC d'un oracle, ou son vide (`""` : la compagnie n'en dit pas) ; un texte qui n'est pas un IDCC est une donnee
/// invalide, que le test refuse en la nommant.
pub(crate) fn idcc_dit(t: &str) -> Option<Idcc> {
    if t.is_empty() {
        return None;
    }
    match Idcc::lire(t) {
        Ok(i) => Some(i),
        Err(e) => panic!("l'IDCC {:?} de l'oracle n'en est pas un : donnee invalide ({})", t, e.phrase),
    }
}

/// Le profil, sur la fiche telle que l'engagement la voit, comme `engagement::solde` la lit : le metier de la carte,
/// resolu (`emplois::resoudre`, la cle gardee `cadre` comprise), ecrit son statut categoriel sur la fiche
/// (`emplois::emploi_de`).
pub(crate) fn profil_lu(idcc: &str, fiche: &str, eng: Option<&Eng>) -> R<Profil> {
    let idcc = idcc_dit(idcc);
    let mut champs = champs(fiche)?;
    let d = dit(eng)?;
    if let Some(m) = &d.metier {
        let r = droit::emplois::resoudre(m, eng.and_then(|e| e.cadre), false, idcc.as_ref(), d.niveau.as_ref())?;
        champs.statut_categoriel_rc = Some(r.statut_categoriel_rc);
    }
    c::profil(idcc.as_ref(), None, &champs, &d)
}

pub(crate) fn bloc_profil(g: &Grilles, idcc: &str, code: &str) -> Vec<R<Profil>> {
    let mut out = Vec::new();
    for fi in &g.fiches {
        for en in &g.engagements {
            let par_l_engagement = Eng { metier: Some(code.to_string()), ..en.clone().unwrap_or_default() };
            out.push(profil_lu(idcc, fi, Some(&par_l_engagement)));
            out.push(profil_lu(idcc, &avec(fi, "code_emploi_ft", code), en.as_ref()));
        }
    }
    out
}

pub(crate) fn bloc_preavis(g: &Grilles, idcc: &str, categorie: Option<&str>, motif: Option<&str>) -> Vec<R<PreavisDit>> {
    g.anc_p.iter().flat_map(|a| g.ages_p.iter().map(move |age| c::preavis_mois(idcc_dit(idcc).as_ref(), categorie_dite(categorie).as_ref(), anc(a), motif_lu(motif), age.as_deref().map(age_lu)))).collect()
}

pub(crate) fn annees(g: &Grilles) -> Vec<Anciennete> {
    g.annees.iter().map(|a| age_lu(a)).collect()
}

/// La lecture d'une liste du bareme (`texte`), en tranches ou en bandes (`genre`), a chaque anciennete de la grille ;
/// `None` : elle ne se lit pas ainsi.
pub(crate) fn bloc_lecture(g: &Grilles, texte: &str, genre: &str) -> Option<Vec<MoisDeSalaire>> {
    match genre {
        "tranches" => {
            let taux: Vec<Tranche> = socle::forme::lire_texte(texte, "").ok()?;
            Some(annees(g).into_iter().flat_map(|a| [c::par_tranches(&taux, a, true), c::par_tranches(&taux, a, false), c::Bareme { motifs: None, taux: Some(taux.clone()), bandes: None }.mois(a).unwrap()]).collect())
        }
        _ => {
            let bandes: Vec<Bande> = socle::forme::lire_texte(texte, "").ok()?;
            Some(annees(g).into_iter().map(|a| c::par_bandes(&bandes, a)).collect())
        }
    }
}

pub(crate) fn bloc_paliers(g: &Grilles, idcc: &str, section: &str) -> Vec<(MoisDeSalaire, Option<Anciennete>)> {
    let t = c::table().unwrap();
    let conv = t.convention(idcc_dit(idcc).as_ref()).unwrap();
    let (paliers, prorata) = match section {
        "mise_a_la_retraite" => conv.mise_a_la_retraite.as_ref().map(|m| (m.paliers.as_ref().unwrap(), m.prorata.as_ref())).unwrap(),
        _ => conv.depart_a_la_retraite.as_ref().map(|m| (m.paliers.as_ref().unwrap(), m.prorata.as_ref())).unwrap(),
    };
    g.annees.iter().map(|a| c::paliers(paliers, prorata, age_lu(a))).map(|(m, p)| (m, p.map(Anciennete::ans_revolus))).collect()
}

pub(crate) fn bloc_annexe(g: &Grilles, idcc: &str, annexe: &str) -> Vec<R<Option<c::ClauseDAnnexe>>> {
    g.profs.iter().flat_map(|pr| g.motifs.iter().map(move |m| c::clause_d_annexe(idcc_dit(idcc).as_ref(), annexe_dite(annexe), &profil_de(pr), motif_lu(m.as_deref())))).collect()
}

pub(crate) fn indemnite(idcc: &str, annexe: &str, pr: &Prof, a: &str, r: &str, motif: Option<&str>, age: Option<&str>) -> R<Indemnite> {
    c::indemnite_licenciement(idcc_dit(idcc).as_ref(), annexe_dite(annexe), &profil_de(pr), anc(a), &mut || Ok(reference_lue(r)), motif_lu(motif), age.map(age_lu))
}

pub(crate) fn bloc_indemnite(g: &Grilles, idcc: &str, annexe: &str, pr: &Prof) -> Vec<R<Indemnite>> {
    let mut out = Vec::new();
    for m in &g.motifs_l {
        for a in &g.anc_l {
            for r in &g.refs_peu {
                for age in &g.ages_l {
                    out.push(indemnite(idcc, annexe, pr, a, r, m.as_deref(), age.as_deref()));
                }
            }
        }
    }
    out
}

pub(crate) fn mise(idcc: &str, a: &str, r: &str) -> R<Retraite> {
    c::indemnite_mise_a_la_retraite(idcc_dit(idcc).as_ref(), anc(a), &mut || Ok(reference_lue(r)))
}

pub(crate) fn depart(idcc: &str, a: &str, r: &str) -> R<Retraite> {
    c::indemnite_depart_retraite(idcc_dit(idcc).as_ref(), anc(a), &mut || Ok(reference_lue(r)))
}

pub(crate) fn bloc_retraite(g: &Grilles, f: impl Fn(&str, &str) -> R<Retraite>) -> Vec<R<Retraite>> {
    g.anc.iter().flat_map(|a| g.refs.iter().map(|r| f(a, r)).collect::<Vec<_>>()).collect()
}

pub(crate) fn prime(idcc: &str, annexe: &str, fiche: &str, eng: Option<&Eng>, j: &Jour, jauge: Option<&str>) -> R<Option<Prime>> {
    // Une jauge des oracles hors de la liste de la case (`""`, `"zzz"`) ne dit aucune jauge.
    let jauge = jauge.and_then(droit::fiche::JaugeAnnexe1::du_code);
    c::prime_anciennete(idcc_dit(idcc).as_ref(), annexe_dite(annexe), &champs(fiche)?, &dit(eng)?, j, |_| jauge, || {
        // La grille du premier jour du mois, comme la paie la lit ; une compagnie d'aucune organisation patronale.
        static MINIMA: std::sync::OnceLock<std::sync::Arc<droit::minima::Table>> = std::sync::OnceLock::new();
        let table = MINIMA.get_or_init(|| droit::minima::table().unwrap());
        Ok(idcc_dit(idcc).and_then(|i| droit::minima::grille_au(table, &i, None, Some(socle::mois::Mois::du_jour(j).premier_jour()))).map(|(g, _, _)| g))
    })
}

pub(crate) fn bloc_prime(g: &Grilles, idcc: &str, annexe: &str, code: &str) -> Vec<R<Option<Prime>>> {
    let mut out = Vec::new();
    for fi in &g.fiches_p {
        let fiche = avec(fi, "code_emploi_ft", code);
        for en in &g.eng_p {
            for j in &g.jours {
                for jg in &g.jauges {
                    out.push(prime(idcc, annexe, &fiche, en.as_ref(), j, jg.as_deref()));
                }
            }
        }
    }
    out
}

// ------------------------------------------------------------- les resultats ecrits

/// Un montant tel que la reference l'ecrit (`1234.50`).
fn montant_ecrit(m: Montant) -> String {
    socle::grandeurs::ecrit::texte::texte(m).unwrap()
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ProfilLu {
    categorie: Option<String>,
    grille: Option<String>,
    source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PreavisLu {
    #[serde(skip_serializing_if = "Option::is_none")]
    mois: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    article: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    jours: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pourquoi: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct IndemniteLue {
    releve: bool,
    du: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    bas: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    haut: Option<String>,
    lectures: Vec<(String, String)>,
    hors_primes: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    article: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pourquoi: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RetraiteLue {
    releve: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    montant: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    mois: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none", serialize_with = "Anciennete::ecrite_en_annees_entieres_opt", deserialize_with = "Anciennete::en_annees_entieres_opt")]
    palier: Option<Anciennete>,
    #[serde(skip_serializing_if = "Option::is_none")]
    article: Option<String>,
    hors_primes: bool,
    #[serde(default, skip_serializing_if = "Option::is_none", serialize_with = "Duree::ecrite_en_mois_opt", deserialize_with = "Duree::en_mois_opt")]
    prevenance_mois: Option<Duree<socle::date::EnMois>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    cadre_de_direction: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pourquoi: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PrimeLue {
    #[serde(serialize_with = "socle::grandeurs::ecrit::nombre_json::serialize")]
    pourcentage: socle::grandeurs::Taux,
    base: Option<String>,
    article: String,
    pourquoi: Option<String>,
    #[serde(serialize_with = "Anciennete::ecrite_en_annees_entieres", deserialize_with = "Anciennete::en_annees_entieres")]
    annees: Anciennete,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct AnnexeLue {
    article: String,
    lectures: Vec<String>,
    hors_primes: Option<bool>,
    anciennete_minimale_mois: String,
    plafond_mois: Option<String>,
    motifs_legaux_seulement: Option<Vec<String>>,
}

/// Un resultat ecrit ; un refus, par sa phrase (ce qu'il porte a part nomme des chemins de la machine).
pub(crate) fn rendu<T, U>(r: R<T>, f: impl Fn(T) -> U) -> Rendu<U> {
    match r { Ok(v) => Rendu::Ok(f(v)), Err(e) => Rendu::Err(e.phrase) }
}

pub(crate) fn profil_ecrit(p: Profil) -> ProfilLu {
    ProfilLu { categorie: p.categorie.map(|c| c.as_str().to_string()), grille: p.grille.map(String::from), source: p.source }
}

/// Ce qu'une clause dit de son calcul : son texte, le type le porte a part.
fn dite(d: Option<droit::avis::Detail>) -> Option<String> {
    d.map(|d| d.to_string())
}

pub(crate) fn preavis_ecrit(p: PreavisDit) -> PreavisLu {
    use socle::grandeurs::ecrit::texte::dit;
    PreavisLu { mois: p.mois.map(dit), article: p.article, jours: p.jours.map(dit), pourquoi: dite(p.pourquoi) }
}

pub(crate) fn indemnite_ecrite(i: Indemnite) -> IndemniteLue {
    IndemniteLue {
        releve: i.releve,
        du: i.du,
        bas: i.bas.map(montant_ecrit),
        haut: i.haut.map(montant_ecrit),
        lectures: i.lectures.into_iter().map(|(k, v)| (k, montant_ecrit(v))).collect(),
        hors_primes: i.hors_primes,
        article: i.article,
        pourquoi: dite(i.pourquoi),
    }
}

pub(crate) fn retraite_ecrite(r: Retraite) -> RetraiteLue {
    RetraiteLue {
        releve: r.releve,
        montant: r.montant.map(montant_ecrit),
        mois: r.mois.map(MoisDeSalaire::ecrits),
        palier: r.palier.map(Anciennete::ans_revolus),
        article: r.article,
        hors_primes: r.hors_primes,
        prevenance_mois: r.prevenance_mois,
        cadre_de_direction: r.cadre_de_direction,
        pourquoi: dite(r.pourquoi),
    }
}

pub(crate) fn prime_ecrite(p: Option<Prime>) -> Option<PrimeLue> {
    p.map(|p| PrimeLue { pourcentage: p.pourcentage, base: p.base.map(socle::grandeurs::ecrit::texte::dit), article: p.article, pourquoi: dite(p.pourquoi), annees: p.annees.ans_revolus() })
}

pub(crate) fn annexe_ecrite(a: Option<c::ClauseDAnnexe>) -> Option<AnnexeLue> {
    a.map(|a| AnnexeLue {
        article: a.article,
        lectures: a.lectures.iter().map(|(n, _)| n.clone()).collect(),
        hors_primes: a.hors_primes,
        anciennete_minimale_mois: a.anciennete_minimale_mois.mois_ecrits(),
        plafond_mois: a.plafond_mois.map(MoisDeSalaire::ecrits),
        motifs_legaux_seulement: a.motifs_legaux_seulement.map(|l| l.iter().map(|m| m.code().to_string()).collect()),
    })
}

/// L'empreinte d'un bloc : ses resultats ecrits, un par ligne.
fn bloc<T, U: Serialize>(r: Vec<R<T>>, f: impl Fn(T) -> U + Copy) -> String {
    empreinte(&r.into_iter().map(|x| rendu(x, f)).collect::<Vec<_>>())
}

// ------------------------------------------------------------- les cas

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct CasProfil {
    pub idcc: String,
    pub fiche: String,
    pub engagement: Option<Eng>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct CasPreavis {
    pub idcc: String,
    pub categorie: Option<String>,
    pub anciennete: String,
    pub motif: Option<String>,
    pub age: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct CasAnnexe {
    pub idcc: String,
    pub annexe: String,
    pub profil: Prof,
    pub motif: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct CasIndemnite {
    pub idcc: String,
    pub annexe: String,
    pub profil: Prof,
    pub anciennete: String,
    pub reference: String,
    pub motif: Option<String>,
    pub age: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct CasRetraite {
    pub idcc: String,
    pub anciennete: String,
    pub reference: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct CasPrime {
    pub idcc: String,
    pub annexe: String,
    pub fiche: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub engagement: Option<Eng>,
    pub jour: Jour,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub jauge: Option<String>,
}

pub(crate) fn cas_profil(c: &CasProfil) -> Rendu<ProfilLu> {
    rendu(profil_lu(&c.idcc, &c.fiche, c.engagement.as_ref()), profil_ecrit)
}

pub(crate) fn cas_preavis(x: &CasPreavis) -> Rendu<PreavisLu> {
    rendu(c::preavis_mois(idcc_dit(&x.idcc).as_ref(), categorie_dite(x.categorie.as_deref()).as_ref(), anc(&x.anciennete), motif_lu(x.motif.as_deref()), x.age.as_deref().map(age_lu)), preavis_ecrit)
}

pub(crate) fn cas_annexe(x: &CasAnnexe) -> Rendu<Option<AnnexeLue>> {
    rendu(c::clause_d_annexe(idcc_dit(&x.idcc).as_ref(), annexe_dite(&x.annexe), &profil_de(&x.profil), motif_lu(x.motif.as_deref())), annexe_ecrite)
}

pub(crate) fn cas_indemnite(x: &CasIndemnite) -> Rendu<IndemniteLue> {
    rendu(indemnite(&x.idcc, &x.annexe, &x.profil, &x.anciennete, &x.reference, x.motif.as_deref(), x.age.as_deref()), indemnite_ecrite)
}

pub(crate) fn cas_mise(x: &CasRetraite) -> Rendu<RetraiteLue> {
    rendu(mise(&x.idcc, &x.anciennete, &x.reference), retraite_ecrite)
}

pub(crate) fn cas_depart(x: &CasRetraite) -> Rendu<RetraiteLue> {
    rendu(depart(&x.idcc, &x.anciennete, &x.reference), retraite_ecrite)
}

pub(crate) fn cas_prime(x: &CasPrime) -> Rendu<Option<PrimeLue>> {
    rendu(prime(&x.idcc, &x.annexe, &x.fiche, x.engagement.as_ref(), &x.jour, x.jauge.as_deref()), prime_ecrite)
}

// ------------------------------------------------------------- les blocs joues

pub(crate) fn empreinte_profil(g: &Grilles, (idcc, code): &(String, String)) -> String {
    bloc(bloc_profil(g, idcc, code), profil_ecrit)
}

pub(crate) fn empreinte_preavis(g: &Grilles, (idcc, categorie, motif): &(String, Option<String>, Option<String>)) -> String {
    bloc(bloc_preavis(g, idcc, categorie.as_deref(), motif.as_deref()), preavis_ecrit)
}

/// Une liste d'un bareme, son chemin dans le fichier livre (ce qu'elle est), son texte, et sa lecture.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct CasLecture {
    pub chemin: Vec<String>,
    pub liste: String,
    pub genre: String,
}

pub(crate) fn empreinte_lecture(g: &Grilles, x: &CasLecture) -> String {
    empreinte(&bloc_lecture(g, &x.liste, &x.genre).unwrap().into_iter().map(MoisDeSalaire::ecrits).collect::<Vec<_>>())
}

pub(crate) fn empreinte_paliers(g: &Grilles, (idcc, section): &(String, String)) -> String {
    empreinte(&bloc_paliers(g, idcc, section).into_iter().map(|(m, p)| (m.ecrits(), p.map(EnAnnees))).collect::<Vec<_>>())
}

/// Un palier ecrit dans une empreinte en nombre entier d'annees.
#[derive(Serialize)]
struct EnAnnees(#[serde(serialize_with = "Anciennete::ecrite_en_annees_entieres")] Anciennete);

pub(crate) fn empreinte_annexe(g: &Grilles, (idcc, annexe): &(String, String)) -> String {
    bloc(bloc_annexe(g, idcc, annexe), annexe_ecrite)
}

pub(crate) fn empreinte_indemnite(g: &Grilles, (idcc, annexe, pr): &(String, String, Prof)) -> String {
    bloc(bloc_indemnite(g, idcc, annexe, pr), indemnite_ecrite)
}

pub(crate) fn empreinte_mise(g: &Grilles, idcc: &String) -> String {
    bloc(bloc_retraite(g, |a, r| mise(idcc, a, r)), retraite_ecrite)
}

pub(crate) fn empreinte_depart(g: &Grilles, idcc: &String) -> String {
    bloc(bloc_retraite(g, |a, r| depart(idcc, a, r)), retraite_ecrite)
}

pub(crate) fn empreinte_prime(g: &Grilles, (idcc, annexe, code): &(String, String, String)) -> String {
    bloc(bloc_prime(g, idcc, annexe, code), prime_ecrite)
}

// ----------------------------------------------------------------- les tests
#[test]
fn profil() {
    let g = grilles();
    jouer("clauses/profil-blocs.json", cas_de("clauses/profil-blocs.json"), |p| empreinte_profil(&g, p));
    jouer("clauses/profil.json", cas_de("clauses/profil.json"), cas_profil);
    jouer("clauses/nom.json", cas_de::<String>("clauses/nom.json"), |i| c::nom(idcc_dit(i).as_ref()));
    jouer("clauses/releve.json", cas_de::<String>("clauses/releve.json"), |i| rendu(c::releve(idcc_dit(i).as_ref()), |r| r.is_some()));
}

#[test]
fn preavis() {
    let g = grilles();
    jouer("clauses/preavis_mois-blocs.json", cas_de("clauses/preavis_mois-blocs.json"), |p| empreinte_preavis(&g, p));
    jouer("clauses/preavis_mois.json", cas_de("clauses/preavis_mois.json"), cas_preavis);
}

/// Les baremes : chaque liste de la grille lue comme des tranches (en annees revolues ou non, et comme elle le dit) ou
/// comme des bandes, selon sa forme ; les paliers de retraite de chaque section relevee.
#[test]
fn les_baremes() {
    let g = grilles();
    jouer("clauses/lecture-blocs.json", cas_de("clauses/lecture-blocs.json"), |p| empreinte_lecture(&g, p));
    jouer("clauses/paliers-blocs.json", cas_de("clauses/paliers-blocs.json"), |p| empreinte_paliers(&g, p));
}

#[test]
fn clause_d_annexe() {
    let g = grilles();
    jouer("clauses/clause_d_annexe-blocs.json", cas_de("clauses/clause_d_annexe-blocs.json"), |p| empreinte_annexe(&g, p));
    jouer("clauses/clause_d_annexe.json", cas_de("clauses/clause_d_annexe.json"), cas_annexe);
}

#[test]
fn indemnite_de_licenciement() {
    let g = grilles();
    jouer("clauses/indemnite_licenciement-blocs.json", cas_de("clauses/indemnite_licenciement-blocs.json"), |p| empreinte_indemnite(&g, p));
    jouer("clauses/indemnite_licenciement.json", cas_de("clauses/indemnite_licenciement.json"), cas_indemnite);
}

#[test]
fn retraite() {
    let g = grilles();
    jouer("clauses/indemnite_mise_a_la_retraite-blocs.json", cas_de("clauses/indemnite_mise_a_la_retraite-blocs.json"), |p| empreinte_mise(&g, p));
    jouer("clauses/indemnite_depart_retraite-blocs.json", cas_de("clauses/indemnite_depart_retraite-blocs.json"), |p| empreinte_depart(&g, p));
    jouer("clauses/indemnite_mise_a_la_retraite.json", cas_de("clauses/indemnite_mise_a_la_retraite.json"), cas_mise);
    jouer("clauses/indemnite_depart_retraite.json", cas_de("clauses/indemnite_depart_retraite.json"), cas_depart);
}

#[test]
fn prime_d_anciennete() {
    let g = grilles();
    jouer("clauses/prime_anciennete-blocs.json", cas_de("clauses/prime_anciennete-blocs.json"), |p| empreinte_prime(&g, p));
    jouer("clauses/prime_anciennete.json", cas_de("clauses/prime_anciennete.json"), cas_prime);
}

/// Les textes d'une echeance, leurs mots et leurs noms.
fn textes(e: &droit::echeances::Echeance) -> String {
    e.selon.ecrits().join("\n")
}

/// LA REMISE DU CONTRAT A DUREE DETERMINEE : « au plus tard, dans les deux jours ouvrables suivant l'embauche »
/// (code du travail, L. 1242-13, `atelier/reference/sources/code-du-travail/xml/L1242-13.xml`) ; pour l'artiste
/// musicien de la 1285, « au plus tard 15 jours ouvrables précédant l'engagement » (titre XV, `remise_du_contrat` de sa
/// couche, `atelier/reference/sources/chomage-intermittents/kali-1285-organisation-travail-repetitions-representations-
/// 20261020.md`, l. 763). Un jour ouvrable va du lundi au samedi.
#[test]
fn la_remise_du_contrat_suit_l1242_13_et_la_1285_pour_ses_musiciens() {
    let j = crate::outils::le_jour;
    let code = |c: &str| droit::fiche::CodeEmploiFt::lire(c).unwrap();
    // Un vendredi : le samedi, puis le lundi (le dimanche n'est pas ouvrable).
    let loi = droit::echeances::remise_du_contrat(&j("2026-11-20"), Some(&droit::fiche::IDCC_3090), Some(&code("ART170")), None).unwrap();
    assert_eq!(loi.jour(), j("2026-11-23"));
    assert!(textes(&loi).contains("1242-13"), "{}", textes(&loi));
    // Le meme musicien sous la 1285 : quinze jours ouvrables avant le jeudi 10/12, sans compter les dimanches.
    let musicien = droit::echeances::remise_du_contrat(&j("2026-12-10"), Some(&c::IDCC_CCNEAC), Some(&code("ART170")), None).unwrap();
    assert_eq!(musicien.jour(), j("2026-11-23"));
    assert!(textes(&musicien).contains("1285") && textes(&musicien).contains("15 jours ouvrables"), "{}", textes(&musicien));
    // Un metier hors du titre XV, sous la 1285 : la loi seule.
    let autre = droit::echeances::remise_du_contrat(&j("2026-12-10"), Some(&c::IDCC_CCNEAC), Some(&code("ZZZ999")), None).unwrap();
    assert_eq!(autre.jour(), j("2026-12-12"));
    assert!(textes(&autre).contains("1242-13"), "{}", textes(&autre));
}

/// L'AVENANT ECRIT : « au plus tard 15 jours ouvrés après l'accord verbal des parties » (3090, art. 7.1 ; 1285, V.3,
/// `avenant_ecrit` de leur couche), et « au plus tard à la date de prise d'effet » (R. 1221-40). Un jour ouvre va du
/// lundi au vendredi.
#[test]
fn l_avenant_s_ecrit_avant_son_effet_et_15_jours_ouvres_apres_l_accord() {
    let j = crate::outils::le_jour;
    // Un accord le mardi 01/12 : trois semaines de cinq jours, le mardi 22/12.
    for idcc in [&droit::fiche::IDCC_3090, &c::IDCC_CCNEAC] {
        let e = droit::echeances::avenant_ecrit(&j("2026-12-01"), &j("2027-02-01"), true, Some(idcc), None).unwrap();
        assert_eq!(e.jour(), j("2026-12-22"), "{}", textes(&e));
    }
    // Un CDD : la 3090 ne fixe le délai que pour un contrat à durée indéterminée ; la 1285, pour tout contrat.
    let cdd = |effet: &str, idcc: &droit::fiche::Idcc| droit::echeances::avenant_ecrit(&j("2026-12-01"), &j(effet), false, Some(idcc), None).unwrap();
    assert_eq!(cdd("2027-02-01", &droit::fiche::IDCC_3090).jour(), j("2027-02-01"));
    assert_eq!(cdd("2027-02-01", &c::IDCC_CCNEAC).jour(), j("2026-12-22"));
    // Un jour ajouté le 10, convenu le 1er : le 10. Convenu après son premier jour : le jour de l'accord.
    assert_eq!(cdd("2026-12-10", &c::IDCC_CCNEAC).jour(), j("2026-12-10"));
    assert_eq!(cdd("2026-11-20", &c::IDCC_CCNEAC).jour(), j("2026-12-01"));
    assert!(textes(&cdd("2026-12-10", &c::IDCC_CCNEAC)).contains("1221-40"));
}
