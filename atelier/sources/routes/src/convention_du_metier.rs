//! L'AIDE D'UNE LIGNE DE PAIE (`convention-du-metier`) : ce que la convention de la compagnie fixe au metier de la carte,
//! rubrique par rubrique, telle que la bulle « i » au bout de la ligne le montre, chaque regle une fois, au niveau ou le
//! texte la pose : d'abord ce que la convention fixe a chaque personnel dont est le metier, ou a l'ensemble de son
//! personnel (`convention`, chacun sous son libelle) ; puis, annexe par annexe, deux lignes : l'annexe et le minimum le
//! plus bas qu'elle fixe pour les representations du salarie dans le mois
//! (`droit::minima::RubriqueDeLAnnexe::minimum_pour`, le meme que l'avertissement de minimum), puis ce a quoi il
//! correspond ; « voir plus » deplie ce que l'annexe fixe au metier (`detail`), puis ce qu'elle fixe a chaque personnel
//! dont il est (`personnel`, chacun sous son libelle), chaque ligne avec chaque passage que sa source cite : un passage de
//! la convention, l'adresse de la convention ouverte a son article, le passage surligne (`droit::source::lus`) ; un
//! passage d'un autre texte, recopie avec son nom, et l'article ouvert sur Legifrance quand sa source le situe (`passages`). L'annexe de la compagnie vient seule, les autres se deplient. Une lecture : elle repond
//! toujours, et un metier dont rien n'est releve, ou un code qu'aucune liste n'a (une frappe en cours), ne rend aucune
//! rubrique.

use serde::Serialize;
use socle::echec::R;
use socle::forme::TexteDit;
use socle::grandeurs::{Cachets, MontantUnitaire};
use socle::mois::Mois;
use socle::texte::{euros, virgule};

use crate::catalogue::{Acte, Ecran, Fiche, Place, Refus, Route, FORME};
use crate::declaration::{charge, dit, legendes};
use crate::enveloppe::{en_json, Charge, Dite, Phrase, Porte, Rendu};
use droit::catalogue::CodeDeRubrique;
use droit::contexte::{Contexte, IdSalarie, IdSpectacle};
use droit::emplois::CodeEmploi;
use droit::fiche::{CaseEntreprise, Idcc, NomDeFiche};
use droit::minima::{CompteDuMois, Convention, FicheLue, MetierDansLAnnexe, PartieDeLaConvention, RubriqueDeLAnnexe, SiSalarie};
use droit::source::{Fondement, TexteALire};
use engagement::minima::{ce_que_fixe_la_convention, minimum_de_la_rubrique, CeQueFixeAuMetier, LuPour};
use socle::date::Jour;
use socle::echec::Classe;

/// Les routes de ce module, et leurs fiches.
pub const ROUTES: &[Fiche] = &[Fiche {
    route: Route::ConventionDuMetier,
    geste: "Dire ce que la convention fixe au métier pour une rubrique.",
    charge: &ChargeDuMetier::CHARGE,
    exemple: r#"{"mois":"2026-11","metier":"MAR010","rubrique":"cachet","carte":{"neuve":"cddu_spectacle"}}"#,
    rend: "phrase : la convention ; manque : ce qui empêche de lire la convention de la carte ; etiquette : le nom du « i » ; rubriques : l'aide de la rubrique de la charge, quand la convention en dit quelque chose (rubrique), tete : la convention et les représentations du salarié dans le mois, quand un minimum d'une annexe montrée d'emblée en dépend, et manque : ce qui empêche de les compter (le mois ne se lit pas), l'aide dit alors le plus bas des minimums ; convention : ce que la convention fixe à tout un personnel dont est le métier, une fois, chacun son libellé (à qui) et ses lignes, chaque règle avec lire : un lien par passage que la règle cite, le premier étant la règle elle-même (libelle ; adresse : la convention ouverte au passage ; pour le passage d'un autre texte, que son libellé recopie avec son nom, l'article sur Légifrance, ou rien) ; ses annexes (tete : l'annexe et « à partir de », minimum : le plus bas, convention : le montant de la convention, smic : le SMIC horaire du jour quand il passe par-dessus, le montant de la convention se barre ; dit : ce que paie ce minimum, ou, quand il est lui-même sous le SMIC, la phrase qui le dit, et smic_du : le jour de ce SMIC ; voir_plus, detail : ce que l'annexe fixe au métier, chaque minimum, son montant de même, et chaque règle, avec lire ; personnel : ce qu'elle fixe à tout un personnel dont est le métier, chacun son libellé et ses lignes ; une rubrique que l'annexe règle sans minimum ni tarif n'a ni dit ni voir_plus, detail et personnel se lisent d'emblée), et autres : les autres annexes, à déplier (libelle ; tete et manque, comme pour celles qui viennent d'emblée, quand un minimum de l'une d'elles dépend des représentations du mois ; annexes)",
    refus: &[
        FORME,
        Refus { classe: Classe::Disque, corriger: "le fichier que la phrase dit illisible" },
        Refus { classe: Classe::FichierAbsent, corriger: "rien : le fichier que la phrase dit manquant est livré avec le logiciel" },
    ],
    acte: Acte::Lit,
    phrase: 100,
    ecran: Ecran::Piece(Place::Paie),
}];

charge! {
    /// La charge : le mois de la carte, la carte elle-meme (celle que `enregistrer-saisie` vise : ses representations
    /// ecrites comptent au palier avec celles des cartes validees du salarie), le code de son metier, tel que la carte
    /// l'ecrit, son salarie, dont les representations du mois font le palier, et son spectacle (une emission de
    /// television change la convention du contrat : `engagement::minima::convention_du_contrat`), et la rubrique de la
    /// ligne dont on ouvre la bulle : l'aide ne dit qu'elle.
    #[derive(Debug)]
    struct ChargeDuMetier {
        mois: Mois = legendes::MOIS,
        carte: crate::mois::CarteVisee = crate::mois::CARTE_VISEE,
        metier: TexteDit = dit("Métier", "le code du métier (MAR010…)"),
        rubrique: CodeDeRubrique = dit("Rubrique", "le code de la rubrique de la ligne dont on ouvre la bulle"),
        niveau: Option<droit::minima::CleDeGrille> = dit("Niveau dans la grille", "le niveau du métier que la carte dit (sa case « Niveau dans la grille »), quand le catalogue ne le sait pas"),
        salarie: Option<IdSalarie> = dit("Salarié", "la clé de la fiche du salarié de la carte ; ses représentations du mois font le palier"),
        spectacle: Option<IdSpectacle> = dit("Spectacle", "la clé de la fiche du spectacle de la carte ; une émission de télévision change la convention du contrat"),
    }
}

/// Ce que la route rend : sa phrase (la convention, ou qu'elle ne fixe rien),
/// ce qui empeche de lire la convention de la carte, le nom du « i », et l'aide de chaque rubrique que la convention
/// prevoit pour le metier.
#[derive(Debug, Serialize)]
pub(crate) struct ConventionDuMetier {
    phrase: Phrase,
    /// Ce qui empeche de lire la convention de la carte (une fiche, le metier d'un contrat de television), tel quel ;
    /// `None` : rien n'empeche.
    #[serde(skip_serializing_if = "Option::is_none")]
    manque: Option<String>,
    /// Le nom lisible du « i » qui ouvre la bulle ; `None` : rien ne se dit, il n'y a pas de « i ».
    etiquette: Option<String>,
    rubriques: Vec<AideDeLaRubrique>,
}

/// L'AIDE D'UNE RUBRIQUE, chaque regle une fois, au niveau ou le texte la pose : sa tete (`tete`, la convention et les
/// representations du salarie dans le mois, quand un minimum d'une annexe qui se montre d'emblee en depend :
/// `droit::minima::RubriqueDeLAnnexe::compte_les_representations` ; et `manque`, ce qui empeche de les compter) ; ce que
/// la convention fixe a tout un personnel dont est le metier (`convention`, chacun sous son libelle) ; les annexes qui
/// se montrent d'emblee (celle de la compagnie, ou toutes celles qui nomment le metier quand elle ne dit pas la sienne),
/// et les autres, a deplier.
#[derive(Debug, Serialize)]
struct AideDeLaRubrique {
    rubrique: CodeDeRubrique,
    #[serde(skip_serializing_if = "Option::is_none")]
    tete: Option<String>,
    /// Ce qui empeche de compter les representations du salarie : le refus du mois (`compte_de_la_carte`), tel
    /// quel ; l'aide dit alors le plus bas des minimums. Seulement avec `tete`.
    #[serde(skip_serializing_if = "Option::is_none")]
    manque: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    convention: Vec<ReglesDuPersonnel>,
    annexes: Vec<AideDeLAnnexe>,
    #[serde(skip_serializing_if = "Option::is_none")]
    autres: Option<AutresAnnexes>,
}

/// Les annexes qui ne viennent pas d'emblee, et ce qui les deplie (`libelle`) ; en tete, comme pour celles qui viennent
/// d'emblee (`AideDeLaRubrique::tete`, `manque`), les representations du salarie dans le mois quand un minimum de
/// l'une d'elles en depend, et ce qui empeche de les compter.
#[derive(Debug, Serialize)]
struct AutresAnnexes {
    libelle: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    tete: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    manque: Option<String>,
    annexes: Vec<AideDeLAnnexe>,
}

/// L'AIDE D'UNE ANNEXE, en deux lignes : `tete` (l'annexe, et « à partir de » devant `minimum`, le plus bas pour les
/// representations du mois), `dit` (ce a quoi il correspond ; quand le SMIC passe par-dessus ce plus bas, la phrase qui
/// le dit, et `smic_du`, le jour de ce SMIC) ; puis `voir_plus`, qui deplie `detail` : ce que l'annexe fixe a ce
/// metier pour cette rubrique, puis `personnel` : ce qu'elle fixe a tout un personnel dont il est. Une annexe de la
/// compagnie qui ne prevoit rien pour lui n'a que ses deux lignes. Une rubrique que l'annexe regle sans minimum ni tarif
/// n'a ni `dit` ni `voir_plus` : sous sa `tete`, `detail` et `personnel` se lisent d'emblee, chaque regle une fois.
#[derive(Debug, Serialize)]
struct AideDeLAnnexe {
    tete: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    minimum: Option<MontantDeLAide>,
    #[serde(skip_serializing_if = "Option::is_none")]
    dit: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    smic_du: Option<Jour>,
    #[serde(skip_serializing_if = "Option::is_none")]
    voir_plus: Option<&'static str>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    detail: Vec<LigneDuDetail>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    personnel: Vec<ReglesDuPersonnel>,
}

/// CE QU'UN TEXTE FIXE A TOUT UN PERSONNEL DONT EST LE METIER, dans l'aide, une fois, au niveau ou le texte le pose (la
/// convention, `AideDeLaRubrique::convention` ; une annexe, `AideDeLAnnexe::personnel`) : a qui (`libelle`, « Pour
/// tous ses artistes : », « Pour tout le personnel de la convention : »), et chaque regle, avec ses passages
/// (`droit::minima::RubriqueDUnPersonnel`).
///
/// Ce qu'un texte fixe à tout un personnel dont est le métier, dans l'aide d'une ligne : route `convention-du-metier`),
/// au niveau où le texte le pose : la convention, au-dessus des annexes ; une annexe, après ce qu'elle fixe au métier :
/// à qui, tel que les personnels visés le disent (`RubriqueDUnPersonnel::libelle_dans_l_annexe`, « Pour tous ses
/// artistes : », « Pour tout son personnel : » ; `libelle_dans_la_convention`, « Pour tout le personnel de la
/// convention : » ; l'information du 1er mai d'une ligne les lit aussi), et chaque règle avec chaque passage qu'elle
/// cite (`TexteALire`.
#[derive(Debug, Serialize)]
struct ReglesDuPersonnel {
    libelle: String,
    lignes: Vec<LigneDuDetail>,
}

/// UNE LIGNE DE « VOIR PLUS » : un minimum (ce qu'il paie, `dit`, puis son montant, `minimum`) ou une regle (`dit`), et
/// chaque passage que sa source cite, dans son ordre (`lire`, `passages`) : le premier est la regle elle-meme.
#[derive(Debug, Serialize)]
struct LigneDuDetail {
    dit: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    minimum: Option<MontantDeLAide>,
    lire: Vec<TexteALire>,
}

/// UN MONTANT QUE L'AIDE DIT : le minimum que la convention fixe (`convention`), tel que son texte le dit, meme sous le
/// SMIC ; et le SMIC horaire du jour de l'aide quand il passe par-dessus (`smic`, `engagement::minima::smic_par_dessus`) :
/// le minimum de la convention est alors barre, le SMIC s'applique. `apres` : ce qui suit le SMIC, la ou la ligne le
/// nomme (« (SMIC) »).
#[derive(Debug, Serialize)]
struct MontantDeLAide {
    convention: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    smic: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    apres: Option<&'static str>,
}

/// La phrase de l'aide d'une annexe dont un minimum est sous le SMIC du jour `jour`.
fn sous_le_smic_dit(jour: &Jour) -> String {
    format!("Minimum de la convention sous le SMIC du {} : le SMIC s'applique.", jour.dit())
}

impl Dite for ConventionDuMetier {
    fn phrase(&self) -> Option<&Phrase> {
        Some(&self.phrase)
    }
}

/// Une route de ce module, branchee sur l'enveloppe.
pub fn route(porte: &Porte, charge: &Charge) -> R<Rendu> {
    match porte.route {
        Route::ConventionDuMetier => en_json(convention_du_metier(porte.ctx, charge.lire()?)?),
        autre => Err(crate::enveloppe::route_inconnue(autre.nom())),
    }
}

/// « 3 représentations », « 1 représentation », « aucune représentation ».
fn representations_dites(n: Cachets) -> String {
    if n.est_nul() {
        "aucune représentation".to_string()
    } else if n == Cachets::UN {
        "1 représentation".to_string()
    } else {
        format!("{} représentations", virgule(n))
    }
}

/// Le titre d'une partie de la convention `c` : celui d'une annexe de la fiche Employeur, tel que la fiche le dit
/// (`champs-base.json`, les libelles de « Annexe de la convention » : son numero et son nom court) ; celui d'une autre
/// partie, son nom dans la table (`Convention::partie_dite`).
fn titre_de(c: &Convention, partie: &PartieDeLaConvention) -> R<String> {
    let Some(annexe) = partie.annexe() else { return c.partie_dite(partie) };
    let champ = droit::cases_des_fiches::champ(NomDeFiche::Entreprise, CaseEntreprise::AnnexeConvention)?;
    champ.and_then(|c| c.libelles).and_then(|l| l.de(annexe.as_str()).map(str::to_string)).ok_or_else(|| socle::fichiers::absent(&format!("annexe_convention.libelles.{}", annexe)))
}

/// LA PARTIE `p` DE LA CONVENTION `c` QUAND UNE PHRASE DIT CE QU'ELLE FIXE : « l'annexe » pour une annexe (son titre
/// est en tete de son aide), son nom pour une autre partie (« « Artistes dramatiques » »), qui n'est pas une annexe ;
/// `majuscule` : en tete de phrase.
fn qui_fixe(c: &Convention, p: &PartieDeLaConvention, majuscule: bool) -> R<String> {
    Ok(match (p.annexe(), majuscule) {
        (Some(_), true) => "L'annexe".to_string(),
        (Some(_), false) => "l'annexe".to_string(),
        (None, _) => format!("« {} »", c.partie_dite(p)?),
    })
}

/// CHAQUE PASSAGE QUE CITE LA SOURCE `source` d'une valeur, dans son ordre, lu dans la convention `idcc`
/// (`droit::source::lus`, la seule redaction d'un passage cite).
fn passages(idcc: &Idcc, source: &Fondement) -> R<Vec<TexteALire>> {
    let lus = droit::source::lus(source.sources().into_iter().map(|s| (s, Some(idcc))));
    if lus.is_empty() {
        return Err(socle::fichiers::absent("source"));
    }
    Ok(lus)
}

/// CE QUE DIT L'AIDE D'UNE RUBRIQUE A LAQUELLE LA CONVENTION NE FIXE PAS DE MINIMUM POUR LE METIER : cela, et rien
/// d'autre. Sous un plancher, l'avertissement de la ligne sonne quand meme (`engagement::minima::sous_le_smic`, le
/// plancher des cachets de la convention : `engagement::minima::avertissements`).
const SANS_MINIMUM: &str = "Il n'y a pas de minimum fixé par la convention pour ce métier.";

/// LES RUBRIQUES DE SALAIRE QU'UNE CARTE EMPLOIE AU METIER `code` au `jour`
/// (`engagement::proposees::que_ce_genre_de_carte_emploie`, pour son statut) : celles dont le travail se declare en
/// heures ou en cachets (`droit::catalogue::Rubrique::declaree_en`), que l'avertissement compare a un plancher quand la
/// convention ne fixe pas de minimum au metier ; chaque regle une fois (`Rubrique::regle`).
fn rubriques_de_salaire(ctx: &Contexte, code: &CodeEmploi, jour: &Jour) -> R<Vec<droit::catalogue::RegleDeRubrique>> {
    let metier = code.metier(&ctx.lu)?;
    let mut out = Vec::new();
    let catalogues = ctx.lu.catalogues()?;
    for c in &engagement::proposees::que_ce_genre_de_carte_emploie(ctx, Some(metier.statut()), Some(&metier), jour)? {
        let r = catalogues.rubrique(c, jour)?;
        if r.declaree_en().is_some() && !out.contains(&r.regle()) {
            out.push(r.regle());
        }
    }
    Ok(out)
}

/// CE QUE DIT L'AIDE D'UN MINIMUM QUE LE TEXTE NOMME SANS MONTANT QUI SE LISE (`droit::minima::MinimumDeLAnnexe::montant`).
const SANS_MONTANT: &str = "le texte n'en donne pas le montant";

/// CE QUE DIT L'AIDE D'UN TARIF DE LA CONVENTION QUE LE LOGICIEL N'A PAS AU JOUR DE L'AIDE : celui d'une rubrique sans
/// minimums, ou celui qu'un minimum reprend (`droit::minima::TarifRepris`).
const SANS_TARIF: &str = "le logiciel n'a pas le tarif de la convention à ce jour";

/// L'aide de la rubrique `r` dans l'annexe `a`, ses montants lus dans la grille qui lie la compagnie pour le mois de la
/// carte (`convention`, `CeQueFixeAuMetier::grille`, comme l'avertissement les lit), pour ce que le salarie compte dans
/// le mois (`compte` ; sans compte, le plus bas de ses minimums) et ce que sa fiche dit (`fiche` : un minimum qui attend
/// une case de la fiche, l'echelon de la CCNEAC, ne se dit que s'il peut valoir pour elle ; la case vide, ou sans
/// salarie, chacun), le salarie de la carte tel que l'avertissement le lit (`salarie` : le plus bas des minimums, sa
/// tete, prend la majoration de la ligne de grille qu'il reprend et l'abattement de sa categorie ; une case de sa fiche
/// qui manque pour le lire se dit comme un tarif qui ne se lit pas ; sans salarie, le minimum entier), au `jour` (celui
/// du tarif d'une rubrique sans minimums : `engagement::minima::minimum_de_la_rubrique` ; celui du SMIC `smic` que
/// l'aide met par-dessus les minimums de la convention, `droit::contexte::Contexte::smic_livre`).
#[allow(clippy::too_many_arguments)]
fn aide_de_l_annexe(
    lu: &LuPour,
    f: &CeQueFixeAuMetier,
    convention: &Convention,
    a: &MetierDansLAnnexe,
    r: &RubriqueDeLAnnexe,
    compte: Option<&CompteDuMois>,
    fiche: Option<FicheLue>,
    salarie: Option<droit::minima::SalarieLu>,
    jour: &Jour,
    smic: Option<MontantUnitaire>,
) -> R<AideDeLAnnexe> {
    let idcc = &f.idcc;
    let titre = titre_de(f.convention()?, &a.annexe)?;
    // Un minimum de la convention, et le SMIC par-dessus quand il est plus haut ; `apres`, ce qui suit le SMIC.
    let montant_dit = |montant: MontantUnitaire, apres: Option<&'static str>| -> R<MontantDeLAide> {
        let par_dessus = match smic {
            Some(s) => engagement::minima::smic_par_dessus(lu, &r.rubrique, montant, s)?,
            None => None,
        };
        Ok(MontantDeLAide { convention: euros(montant), smic: par_dessus.map(euros), apres: par_dessus.and(apres) })
    };
    // Ce que la compagnie a pose empeche de lire le tarif : l'aide le dit, et le reste se lit.
    let (minimum, illisible) = match minimum_de_la_rubrique(lu, convention, r, compte, fiche, Some(jour), salarie)? {
        Ok(m) => (m, None),
        Err(e) => (None, Some(e.phrase)),
    };
    // Le minimum de l'autre grille qui range aussi le metier (le souffleur, technique et administratif) : l'aide met en
    // tete le plus bas des deux, celui que l'avertissement compare (`engagement::minima`, `minimum_dans`), et dit l'autre
    // sous les siens.
    let autre_grille = f.minimum_de_l_autre_grille(convention, &r.rubrique)?;
    let minimum = match (minimum, &autre_grille) {
        (Some((m, _, _)), Some((quoi, a))) if *a < m => Some((*a, quoi.clone(), Vec::new())),
        (m, _) => m,
    };
    // Les tarifs que ses minimums reprennent, au meme jour (`engagement::minima::tarifs_repris`) : un tarif que ce que la
    // compagnie a pose empeche de lire n'a pas de montant, et la ligne de son minimum dit pourquoi.
    let (tarifs, tarif_illisible) = match engagement::minima::tarifs_repris(lu, &r.minima, Some(jour))? {
        Ok(t) => (t, None),
        Err(e) => (None, Some(e.phrase)),
    };
    let tarifs = tarifs.as_ref();
    // Pourquoi un minimum n'a pas de montant qui se lise : le texte n'en donne pas, ou le tarif qu'il reprend ne se lit
    // pas ce jour-la.
    let sans_montant = |m: &droit::minima::MinimumDeLAnnexe| -> String {
        match (m.tarif_repris(), &tarif_illisible) {
            (None, _) => SANS_MONTANT.to_string(),
            (Some(_), Some(phrase)) => phrase.clone(),
            (Some(_), None) => SANS_TARIF.to_string(),
        }
    };
    let le_plus_bas = minimum.as_ref().map(|(montant, _, _)| montant_dit(*montant, None)).transpose()?;
    // Une rubrique que le texte regle sans minimum ni tarif (une mention, une majoration d'heures) : l'aide n'a que ses
    // regles, chacune une fois, a son niveau et a son passage, sans rien a deplier.
    let que_des_regles = r.minima.is_empty() && !engagement::a_un_tarif_conventionnel(&r.rubrique) && r.toutes_les_regles().next().is_some();
    let (tete, dit) = match (&minimum, illisible) {
        (Some((_, quoi, _)), _) => (format!("{} · à partir de", titre), Some(format!("{}, {}", r.nom, quoi))),
        (None, Some(phrase)) => (titre, Some(format!("{} : {}", r.nom, phrase))),
        (None, None) if que_des_regles => (titre, None),
        // Une rubrique sans minimum dont la convention ne fixe pas le tarif.
        (None, None) if r.minima.is_empty() && !engagement::a_un_tarif_conventionnel(&r.rubrique) => (titre, Some(SANS_MINIMUM.to_string())),
        (None, None) if r.minima.is_empty() => (titre, Some(format!("{} : {}", r.nom, SANS_TARIF))),
        // Des minimums, dont aucun ne vaut pour les representations du salarie dans le mois : sans compte, chacun
        // peut valoir, et le plus bas est la. Ou l'un de ceux qui peuvent valoir n'a pas de montant qui se lise : le
        // plus bas ne se sait pas, l'aide n'en annonce aucun (`RubriqueDeLAnnexe::minimum_pour`).
        (None, None) => match r.sans_montant_qui_peut_valoir(compte, fiche, convention, tarifs)? {
            Some(m) => (titre, Some(format!("{} : {} : {}", r.nom, m.dit(), sans_montant(m)))),
            None => {
                let n = compte.map(|x| x.representations);
                let qui = qui_fixe(f.convention()?, &a.annexe, false)?;
                let dit = match n {
                    Some(n) => format!("{} : {} ne fixe pas de minimum pour {} dans le mois", r.nom, qui, representations_dites(n)),
                    None => format!("{} : {} ne fixe pas de minimum", r.nom, qui),
                };
                (titre, Some(dit))
            }
        },
    };
    let mut detail = Vec::new();
    // Chaque minimum, ses paliers tous dits ; un minimum que la fiche du salarie ecarte (un autre echelon que le sien), ou
    // qui reprend une ligne que la grille du mois n'a pas (`MinimumDeLAnnexe::peut_valoir`), ne se dit pas.
    for m in r.minima.iter().filter(|m| m.peut_valoir(None, fiche, convention)) {
        let ligne = match convention.montant_du(m, tarifs)? {
            Some(x) => LigneDuDetail { dit: format!("{}, {} :", a.nom, m.dit()), minimum: Some(montant_dit(x, Some("(SMIC)"))?), lire: passages(idcc, &m.source)? },
            None => LigneDuDetail { dit: format!("{}, {} : {}", a.nom, m.dit(), sans_montant(m)), minimum: None, lire: passages(idcc, &m.source)? },
        };
        detail.push(ligne);
    }
    // Le minimum de l'autre grille qui range aussi le metier (le souffleur, technique et administratif), sous les siens.
    if let Some((quoi, montant)) = autre_grille {
        detail.push(LigneDuDetail { dit: format!("{} :", quoi), minimum: Some(montant_dit(montant, Some("(SMIC)"))?), lire: Vec::new() });
    }
    // Les abattements que le texte fixe a une categorie de salaries sur la grille dont ces minimums reprennent les
    // montants (`droit::minima::AbattementDUneCategorie`) : chacun une fois, sous eux.
    let mut abattements: Vec<&droit::minima::AbattementDUneCategorie> = Vec::new();
    for x in r.minima.iter().flat_map(|m| convention.abattements_du(m)) {
        if !abattements.iter().any(|y| std::ptr::eq(*y, x)) {
            abattements.push(x);
        }
    }
    for x in abattements {
        detail.push(LigneDuDetail { dit: format!("{} : chaque minimum ci-dessus moins {}.", socle::texte::capitaliser(&x.quoi), socle::texte::pourcent(x.taux)), minimum: None, lire: passages(idcc, &x.source)? });
    }
    // Le tarif d'une rubrique sans minimums, avec les passages de la source des tarifs qui le portent : la lecture du
    // dessus (`minimum`) les rend.
    if let (true, Some((montant, quoi, sources))) = (r.minima.is_empty(), &minimum) {
        detail.push(LigneDuDetail { dit: format!("{}, {} :", r.nom, quoi), minimum: Some(montant_dit(*montant, Some("(SMIC)"))?), lire: passages(idcc, &Fondement::Texte(sources.clone().into()))? });
    }
    detail.extend(lignes_des_regles(idcc, &r.regles)?);
    let personnel = r.du_personnel.iter().map(|p| regles_pour(idcc, p.libelle_dans_l_annexe(), &p.regles)).collect::<R<Vec<_>>>()?;
    // Le minimum « à partir de » lui-meme sous le SMIC : la deuxieme ligne le dit, avec le jour de ce SMIC. Un minimum du
    // detail seul sous le SMIC se lit barre dans « voir plus », et la deuxieme ligne reste ce a quoi le plus bas
    // correspond.
    let sous_le_smic = le_plus_bas.as_ref().is_some_and(|m| m.smic.is_some());
    let (dit, smic_du) = if sous_le_smic { (Some(sous_le_smic_dit(jour)), Some(*jour)) } else { (dit, None) };
    let voir_plus = (!que_des_regles).then_some("voir plus");
    Ok(AideDeLAnnexe { tete, minimum: le_plus_bas, dit, smic_du, voir_plus, detail, personnel })
}

/// Ce qu'un texte fixe a tout un personnel, dans l'aide : son libelle (`libelle`, a qui, « Pour tous ses artistes : »),
/// et chaque regle de `regles`, avec ses passages (`passages`, la convention `idcc`).
fn regles_pour(idcc: &Idcc, libelle: String, regles: &[droit::minima::RegleDeLAnnexe]) -> R<ReglesDuPersonnel> {
    Ok(ReglesDuPersonnel { libelle, lignes: lignes_des_regles(idcc, regles)? })
}

/// Les lignes de « voir plus » des regles `regles` : chacune ce qu'elle dit, et chaque passage qu'elle cite (`passages`,
/// la convention `idcc`).
fn lignes_des_regles<'a>(idcc: &Idcc, regles: impl IntoIterator<Item = &'a droit::minima::RegleDeLAnnexe>) -> R<Vec<LigneDuDetail>> {
    regles.into_iter().map(|g| Ok(LigneDuDetail { dit: g.dit.clone(), minimum: None, lire: passages(idcc, &g.source)? })).collect()
}

/// CE QUE FIXE LA CONVENTION DU CONTRAT D'UNE CARTE pour le metier `code` (de niveau `niveau`, au mois `mois`) : celle
/// que lient son salarie `salarie` et son spectacle `spectacle` (`ce_que_fixe_la_convention`) ; sans salarie, celle de
/// la compagnie. La seule lecture de l'aide de la convention (route `convention-du-metier`) et du pourcentage qu'une
/// ligne neuve prend (`crate::mois::avec_les_pourcentages`).
pub(crate) fn de_la_carte(
    ctx: &Contexte,
    code: &CodeEmploi,
    niveau: Option<&droit::minima::CleDeGrille>,
    mois: Mois,
    salarie: Option<&droit::contexte::IdSalarie>,
    spectacle: Option<&droit::contexte::IdSpectacle>,
) -> R<Option<CeQueFixeAuMetier>> {
    let salarie = salarie.map(|s| ctx.fiche_de(s)).transpose()?;
    let spectacle = spectacle.map(|s| engagement::fiche_du_spectacle(ctx, s)).transpose()?;
    let contrat = salarie.as_ref().map(|s| (spectacle.as_ref(), &s.champs));
    ce_que_fixe_la_convention(ctx, code, niveau, mois, contrat)
}

/// LE PLUS BAS DES MINIMUMS QUE LA CONVENTION FIXE A UNE LIGNE NEUVE de la rubrique que regle `regle`, sur la carte `c`
/// du mois `vue` : lu comme l'aide le lit, pour ce que son salarie compte deja dans le mois et cette ligne, qui en paie
/// au moins un de plus. Une ligne neuve ne se propose pas dessous (`crate::mois::ligne_neuve`).
pub(crate) fn minimum_d_une_ligne_neuve(
    ctx: &Contexte, vue: &engagement::saisie::VueDuMois, c: &engagement::saisie::Carte, code: &CodeEmploi, regle: &droit::catalogue::RegleDeRubrique,
) -> R<Option<MontantUnitaire>> {
    let Some(f) = de_la_carte(ctx, code, c.niveau.as_ref(), vue.mois, c.salarie.as_ref(), c.spectacle.as_ref())? else { return Ok(None) };
    let lu = LuPour::Compagnie(ctx);
    let (grille, _) = f.grille(&lu)?;
    let compte = match &c.salarie {
        Some(s) => {
            let mut x = engagement::minima::compte_du_salarie(&ctx.lu.regles()?, vue, s, engagement::minima::CarteDuCompte::Ecrite(c))?;
            x.representations += socle::grandeurs::Cachets::UN;
            Some(x)
        }
        None => None,
    };
    let jour = engagement::jour_du_tarif(&[], vue.mois);
    let mut bas: Option<MontantUnitaire> = None;
    for a in f.releve.annexes_de(f.annexe.as_ref()) {
        let Some(r) = a.rubrique(regle) else { continue };
        if let Ok(Some((m, _, _))) = minimum_de_la_rubrique(&lu, grille, r, compte.as_ref(), None, Some(&jour), None)? {
            bas = [bas, Some(m)].into_iter().flatten().min();
        }
    }
    Ok(bas)
}

/// CE QUE LE SALARIE `salarie` COMPTE DANS LE MOIS `mois` POUR LA CARTE `carte` (`engagement::minima::compte_du_salarie`),
/// sur le mois tel que la carte le voit (`crate::mois::mois_vu_par`) : ses cartes validees, telles qu'elles sont validees,
/// et la carte elle-meme, telle qu'elle est ecrite, ou par son brouillon. Une carte neuve n'a rien d'ecrit ; une carte ecrite que le mois ne montre pas se refuse, comme a l'apercu.
/// Avec lui, la nature et le contrat de la carte (`engagement::minima::CarteDuCompte::nature_et_contrat`), que lit son
/// salarie tel qu'un minimum le lit (`CeQueFixeAuMetier::salarie`), ou ce qui empeche de les lire (une fin avant le
/// debut) : le compte reste, seul le salarie du minimum manque.
fn compte_de_la_carte(
    ctx: &Contexte,
    mois: Mois,
    carte: &crate::mois::CarteVisee,
    salarie: &IdSalarie,
) -> R<(CompteDuMois, R<(std::sync::Arc<droit::natures::Nature>, Option<socle::date::PeriodeOuverte>)>)> {
    // La carte compte par son brouillon, les autres telles qu'elles sont validees.
    let visee = match carte {
        crate::mois::CarteVisee::Ecrite(id) => Some(id),
        crate::mois::CarteVisee::Neuve(_) => None,
    };
    let (vue, ids) = crate::mois::mois_vu_par(ctx, mois, visee)?;
    let en_cours = match carte {
        crate::mois::CarteVisee::Neuve(n) => engagement::minima::CarteDuCompte::Neuve(*n),
        crate::mois::CarteVisee::Ecrite(id) => {
            let i = crate::mois::rang_a_l_adresse(ctx, mois, &ids, id)?;
            let carte = i.dans(&vue.engagements).ok_or_else(|| {
                socle::echec::erreur(socle::echec::Classe::DefautDuLogiciel, format!(socle::du_logiciel!("Les cartes {} ne s'alignent pas sur ses engagements."), socle::texte::de(&mois.libelle(socle::mois::Graphie::Accentuee))))
            })?;
            engagement::minima::CarteDuCompte::Ecrite(carte)
        }
    };
    let nature_et_contrat = en_cours.nature_et_contrat();
    Ok((engagement::minima::compte_du_salarie(&ctx.lu.regles()?, &vue, salarie, en_cours)?, nature_et_contrat))
}

/// `convention-du-metier` : ce que releve la convention du contrat pour une carte du mois
/// (`engagement::minima::ce_que_fixe_la_convention`, la fiche Employeur et la convention que l'avertissement lit : celle
/// du salarie et du spectacle de la carte), pour les representations du salarie dans ce mois, sur ses cartes validees et
/// la carte qu'on remplit, le brouillon d'une carte validee avec elles, comme l'apercu les compte (`compte_de_la_carte`), dits dans l'aide de chaque rubrique dont un
/// minimum en depend, en tete des annexes qui viennent d'emblee ou de celles a deplier, la ou il y en a un, et la
/// seulement. Le mois qui ne se lit pas ne ferme
/// pas l'aide : elle y dit ce qui manque (`manque`) et le plus bas des minimums, comme pour une carte sans salarie. Le tarif d'une
/// rubrique se lit au jour ou le calcul le pose pour une ligne sans jours (`engagement::jour_du_tarif`).
fn convention_du_metier(ctx: &Contexte, c: ChargeDuMetier) -> R<ConventionDuMetier> {
    let rien = || ConventionDuMetier { phrase: Phrase::fixe("La convention ne fixe rien de relevé pour ce métier."), manque: None, etiquette: None, rubriques: Vec::new() };
    let Some(code) = CodeEmploi::du_texte(&c.metier)? else { return Ok(rien()) };
    // Ce qui manque à la carte (une fiche, le métier d'un contrat de télévision) se dit et ne ferme pas l'aide ; une
    // erreur technique (un refus qui porte sa classe) remonte.
    let dit_ce_qui_manque = |e: socle::echec::Echec| match e.classe {
        None | Some(socle::echec::Classe::BaremeSansValeur) => Ok(e.phrase),
        Some(_) => Err(e),
    };
    let f = match de_la_carte(ctx, &code, c.niveau.as_ref(), c.mois, c.salarie.as_ref(), c.spectacle.as_ref()) {
        Ok(Some(f)) => f,
        Ok(None) => return Ok(rien()),
        Err(e) => return Ok(ConventionDuMetier { manque: Some(dit_ce_qui_manque(e)?), ..rien() }),
    };
    // La grille qui lie la compagnie ce mois-la ; ce qui empeche de la lire (le bareme de l'annee, ou se reconnait
    // l'organisation de la fiche) se dit de meme.
    let lu = LuPour::Compagnie(ctx);
    let (grille, par_la_grille) = match f.grille(&lu) {
        Ok(g) => g,
        Err(e) => return Ok(ConventionDuMetier { manque: Some(dit_ce_qui_manque(e)?), ..rien() }),
    };
    let du_salarie = c.salarie.as_ref().map(|s| ctx.fiche_de(s)).transpose()?;
    let (compte, manque, de_la_carte) = match &c.salarie {
        Some(s) => match compte_de_la_carte(ctx, c.mois, &c.carte, s) {
            Ok((compte, Ok(nature_et_contrat))) => (Some(compte), None, Some(nature_et_contrat)),
            // Une carte dont le contrat ne se lit pas (une fin avant le debut) : le mois se compte, et l'aide dit ce
            // qui manque pour lire son salarie.
            Ok((compte, Err(e))) => (Some(compte), Some(dit_ce_qui_manque(e)?), None),
            Err(e) => (None, Some(dit_ce_qui_manque(e)?), None),
        },
        // Une carte sans salarie : personne dont compter les representations.
        None => (None, None, None),
    };
    // Le salarie de la carte tel qu'un minimum le lit, par le chemin de l'avertissement (`SalarieDuMinimum`) : la
    // majoration de la ligne de grille qu'il reprend (son anciennete dans le poste), l'abattement de sa categorie. Sans
    // salarie, quand le mois ou le contrat ne se lit pas, ou quand la carte ne dit pas encore le jour que son contrat
    // paie dans le mois (`CeQueFixeAuMetier::salarie`), le minimum entier.
    let du_spectacle = c.spectacle.as_ref().map(|s| engagement::fiche_du_spectacle(ctx, s)).transpose()?;
    let salarie_du_minimum = match (&du_salarie, &de_la_carte) {
        (Some(s), Some((nature, contrat))) => f.salarie(s, du_spectacle.as_ref().map(|s| &s.champs), par_la_grille, nature, *contrat),
        _ => None,
    };
    // Ce que la fiche du salarie de la carte dit de ce qu'un minimum attend d'elle (l'echelon de la CCNEAC, ses cases du
    // metier, que la grille trouvee ouvre, et celles d'un permanent paye au mois) : par le salarie du minimum, comme
    // l'avertissement la lit ; sans lui, ses seules cases du metier, celles d'un permanent ne disant rien sans le contrat.
    // L'aide dit le minimum de son echelon, ou les douze quand la case est vide. Sans salarie, chacun.
    let dite = |si: &SiSalarie| match &salarie_du_minimum {
        Some(s) => s.dite(si),
        None => du_salarie.as_ref().and_then(|s| si.dite(s.metier.ouvrir(&par_la_grille), None)),
    };
    let fiche: Option<FicheLue> = du_salarie.is_some().then_some(&dite as FicheLue);
    let est;
    let salarie_lu: Option<droit::minima::SalarieLu> = match &salarie_du_minimum {
        Some(s) => {
            est = |x: droit::minima::Conditions| s.conditions(x);
            Some(&est)
        }
        None => None,
    };
    let jour = engagement::jour_du_tarif(&[], c.mois);
    // Un metier que la convention nomme sans rien lui fixer (`MetierDansLaConvention::ne_fixe_rien`) : l'aide de chaque
    // rubrique de salaire qu'une carte lui emploie (`rubriques_de_salaire`, une rubrique declaree en heures
    // ou en cachets, `droit::catalogue::Rubrique::declaree_en`) le dit, partie par partie, et rien d'autre ; ses lignes se
    // comparent aux planchers (le SMIC, le plancher des cachets de la convention).
    let sans_minimum = match f.releve.ne_fixe_rien() {
        true => rubriques_de_salaire(ctx, &code, &jour)?,
        false => Vec::new(),
    };
    let rubriques = aide_des_rubriques(&lu, &f, grille, &sans_minimum, Some(&c.rubrique), compte.as_ref(), manque, fiche, salarie_lu, &jour)?;
    Ok(ConventionDuMetier { phrase: socle::phrase!("Ce que la convention {} fixe au métier pour cette rubrique.", f.idcc), manque: None, etiquette: Some("Ce que la convention fixe".to_string()), rubriques })
}

/// CE QUE LA CONVENTION `idcc` FIXE AU METIER `metier` D'UN CONTRAT DEPOSE dans l'installation `racine`, au `jour` du
/// contrat, sans compagnie (la route `relecture-des-contrats`, sous « Avancé ») : la meme aide que la route
/// `convention-du-metier` (`aide_des_rubriques`), le releve sans fiche Employeur
/// (`engagement::minima::ce_que_fixe_la_convention_au_contrat` : toutes les annexes qui nomment le metier), la grille qui
/// lie au jour du contrat, le SMIC par-dessus ; pour les representations du contrat dans son mois (`compte`), ou ce qui
/// empeche de les compter (`manque`). Un metier que la convention nomme sans rien lui fixer : l'aide de chaque rubrique
/// de salaire du contrat (`sans_minimum`). L'argent d'abord : les rubriques dont une annexe dit un minimum, puis les
/// autres, chacune dans l'ordre du releve. Un metier que la convention ne releve pas le dit ; une grille qui ne se lit
/// pas au jour du contrat le dit (`manque`).
pub(crate) fn aide_d_un_contrat(
    catalogues: &R<std::sync::Arc<droit::catalogue::Catalogues>>,
    idcc: &Idcc,
    metier: &droit::emplois::Metier,
    jour: Jour,
    sans_minimum: &[droit::catalogue::RegleDeRubrique],
    compte: Option<&CompteDuMois>,
    manque: Option<String>,
) -> R<ConventionDuMetier> {
    let rien = || ConventionDuMetier { phrase: Phrase::fixe("La convention ne fixe rien de relevé pour ce métier."), manque: None, etiquette: None, rubriques: Vec::new() };
    let Some(f) = engagement::minima::ce_que_fixe_la_convention_au_contrat(idcc, metier, jour)? else { return Ok(rien()) };
    let lu = LuPour::Contrat { catalogues, idcc, jour };
    let (grille, _) = match f.grille(&lu) {
        Ok(g) => g,
        Err(e) if matches!(e.classe, None | Some(socle::echec::Classe::Abime | socle::echec::Classe::BaremeSansValeur)) => return Ok(ConventionDuMetier { manque: Some(e.phrase), ..rien() }),
        Err(e) => return Err(e),
    };
    let sans_minimum = match f.releve.ne_fixe_rien() {
        true => sans_minimum,
        false => &[],
    };
    let mut rubriques = aide_des_rubriques(&lu, &f, grille, sans_minimum, None, compte, manque, None, None, &jour)?;
    rubriques.sort_by_key(|r| !r.dit_un_minimum());
    Ok(ConventionDuMetier { phrase: socle::phrase!("Ce que la convention {} fixe au métier, rubrique par rubrique.", f.idcc), manque: None, etiquette: None, rubriques })
}

impl AideDeLaRubrique {
    /// Une annexe de l'aide, d'emblee ou a deplier, dit-elle un minimum ?
    fn dit_un_minimum(&self) -> bool {
        self.annexes.iter().chain(self.autres.iter().flat_map(|a| a.annexes.iter())).any(|a| a.minimum.is_some())
    }
}

/// L'AIDE DE CHAQUE RUBRIQUE QUE LA CONVENTION FIXE AU METIER (`f`, dans la grille `grille` qui lie au `jour`), et de
/// chaque rubrique de salaire `sans_minimum` d'un metier qu'elle nomme sans rien lui fixer, pour une compagnie ou un
/// contrat depose (`lu`), ou de la seule rubrique `seule` (la ligne dont on ouvre la bulle) : ce que le salarie compte dans le mois (`compte`, et ce qui empeche de le compter,
/// `manque`), ce que sa fiche dit (`fiche`) et le salarie tel qu'un minimum le lit (`salarie`) ; le SMIC du calcul a ce
/// jour par-dessus les minimums de la convention (`LuPour::smic` ; une annee dont le logiciel n'a pas le bareme ne
/// ferme pas l'aide : elle ne compare alors rien). Le seul chemin de l'aide d'une ligne (route `convention-du-metier`)
/// et de ce que la relecture d'un contrat dit sous « Avancé » (`aide_d_un_contrat`).
#[allow(clippy::too_many_arguments)]
fn aide_des_rubriques(
    lu: &LuPour,
    f: &CeQueFixeAuMetier,
    grille: &Convention,
    sans_minimum: &[droit::catalogue::RegleDeRubrique],
    seule: Option<&CodeDeRubrique>,
    compte: Option<&CompteDuMois>,
    manque: Option<String>,
    fiche: Option<FicheLue>,
    salarie_lu: Option<droit::minima::SalarieLu>,
    jour: &Jour,
) -> R<Vec<AideDeLaRubrique>> {
    let jour = *jour;
    let smic = lu.smic(&jour)?;
    // La tete de l'aide d'une rubrique dont les minimums dependent des representations du salarie dans le mois.
    let compte_dit = match (&compte, &manque) {
        (Some(x), _) => format!("Convention {} : {} dans le mois.", f.idcc, representations_dites(x.representations)),
        (None, Some(_)) => format!("Convention {} : le mois ne se compte pas, le plus bas des minimums.", f.idcc),
        (None, None) => format!("Convention {} : sans salarié sur la carte, le plus bas des minimums.", f.idcc),
    };
    let mut codes = f.releve.rubriques_de(None);
    for s in sans_minimum {
        if !codes.contains(s) {
            codes.push(s.clone());
        }
    }
    // L'aide d'une regle vaut pour chaque rubrique qui la suit : l'originale et ses copies (`Rubrique::regle`), chacune
    // sous son code, celui de sa ligne.
    let cat = lu.catalogue(&jour)?;
    let paires: Vec<(droit::catalogue::RegleDeRubrique, CodeDeRubrique)> = codes.iter().flat_map(|g| cat.iter().filter(move |r| r.regle() == *g).map(move |r| (g.clone(), r.code.clone()))).filter(|(_, de_la_ligne)| seule.is_none_or(|s| s == de_la_ligne)).collect();
    let mut rubriques = Vec::new();
    for (code, de_la_ligne) in paires {
        let mut annexes = Vec::new();
        let mut autres = Vec::new();
        // Ce que les clauses generales fixent a tout un personnel dont est le metier : une fois, au-dessus des annexes.
        let mut convention = f.releve.generales_de(&code).map(|g| regles_pour(&f.idcc, g.libelle_dans_la_convention(), &g.regles)).collect::<R<Vec<_>>>()?;
        // Le tarif d'une rubrique que seules les clauses generales reglent (une prime d'un montant fixe) : en tete de
        // ce qu'elles en disent, avec les passages qui le portent ; aucune annexe ne le dit.
        if let (Some(g), Some(premier), false) = (f.releve.generales_de(&code).next(), convention.first_mut(), f.releve.annexes.iter().any(|a| a.rubrique(&code).is_some())) {
            let ligne = match engagement::tarif_et_passages(lu, &code, &jour)? {
                Ok(Some((montant, sources))) => Some(LigneDuDetail { dit: format!("{}, {} :", g.nom, engagement::minima::LE_TARIF), minimum: Some(MontantDeLAide { convention: euros(montant), smic: None, apres: None }), lire: passages(&f.idcc, &Fondement::Texte(sources.into()))? }),
                Ok(None) => None,
                Err(e) => Some(LigneDuDetail { dit: format!("{} : {}", g.nom, e.phrase), minimum: None, lire: Vec::new() }),
            };
            premier.lignes.splice(0..0, ligne);
        }
        // Une rubrique qu'une annexe regle sans minimum ni tarif (une majoration) : une annexe qui nomme le metier sans
        // la prevoir ne la prevoit pas, et l'aide le dit, annexe par annexe ; aucun texte releve ne la fixe a ce metier
        // la (`droit::minima::Convention::releve_du_metier` y porte aussi ce que l'annexe fixe a chaque personnel dont il est).
        // Quand la convention la regle elle-meme pour ce metier (`convention`), aucune annexe ne s'en tait : l'aide ne le
        // dit pas.
        let regle_ailleurs = if convention.is_empty() { f.releve.annexes.iter().filter_map(|a| a.rubrique(&code)).find(|r| r.minima.is_empty() && !engagement::a_un_tarif_conventionnel(&r.rubrique)) } else { None };
        let ne_prevoit_pas = |annexe: &PartieDeLaConvention, nom: &str| -> R<AideDeLAnnexe> {
            Ok(AideDeLAnnexe {
                tete: titre_de(f.convention()?, annexe)?,
                minimum: None,
                dit: Some(format!("{} ne prévoit pas de « {} » pour ce métier.", qui_fixe(f.convention()?, annexe, true)?, nom)),
                smic_du: None,
                voir_plus: None,
                detail: Vec::new(),
                personnel: Vec::new(),
            })
        };
        // Un minimum d'une annexe de chaque groupe (d'emblee, a deplier) depend-il des representations du mois ?
        let (mut comptent_d_emblee, mut comptent_a_deplier) = (false, false);
        // Les autres parties sont-elles toutes des annexes (le libelle qui les deplie les nomme ainsi) ?
        let mut autres_sont_des_annexes = true;
        for a in &f.releve.annexes {
            let aide = match (a.rubrique(&code), regle_ailleurs) {
                (Some(r), _) => aide_de_l_annexe(lu, f, grille, a, r, compte, fiche, salarie_lu, &jour, smic)?,
                (None, Some(r)) => ne_prevoit_pas(&a.annexe, &r.nom)?,
                (None, None) if sans_minimum.contains(&code) => AideDeLAnnexe {
                    tete: titre_de(f.convention()?, &a.annexe)?,
                    minimum: None,
                    dit: Some(SANS_MINIMUM.to_string()),
                    smic_du: None,
                    voir_plus: None,
                    detail: Vec::new(),
                    personnel: Vec::new(),
                },
                (None, None) => continue,
            };
            let compte_les_representations = a.rubrique(&code).is_some_and(RubriqueDeLAnnexe::compte_les_representations);
            if f.annexe.as_ref().is_none_or(|x| *x == a.annexe) {
                annexes.push(aide);
                comptent_d_emblee |= compte_les_representations;
            } else {
                autres.push(aide);
                autres_sont_des_annexes &= a.annexe.annexe().is_some();
                comptent_a_deplier |= compte_les_representations;
            }
        }
        // Les representations du mois, et ce qui empeche de les compter, en tete d'un groupe d'annexes dont un minimum en
        // depend, et la seulement : le meme pour les annexes d'emblee et pour celles a deplier.
        let compte_du_groupe = |comptent: bool| if comptent { (Some(compte_dit.clone()), manque.clone()) } else { (None, None) };
        // L'annexe de la compagnie ne nomme pas ce metier : la convention ne lui fixe pas de minimum, ni la rubrique
        // qu'une autre annexe regle sans minimum. Une rubrique que seules les clauses generales reglent n'a rien a dire
        // par annexe : elles l'ont dit.
        if let (Some(x), true) = (f.annexe.as_ref(), annexes.is_empty()) {
            match (regle_ailleurs, convention.is_empty()) {
                (Some(r), _) => annexes.push(ne_prevoit_pas(x, &r.nom)?),
                (None, false) => {}
                (None, true) => annexes.push(AideDeLAnnexe { tete: titre_de(f.convention()?, x)?, minimum: None, dit: Some(SANS_MINIMUM.to_string()), smic_du: None, voir_plus: None, detail: Vec::new(), personnel: Vec::new() }),
            }
        }
        let autres = (!autres.is_empty()).then(|| {
            let (tete, manque) = compte_du_groupe(comptent_a_deplier);
            AutresAnnexes {
                libelle: match (autres.len(), autres_sont_des_annexes) {
                    (1, true) => "1 autre annexe nomme ce métier".to_string(),
                    (n, true) => format!("{} autres annexes nomment ce métier", n),
                    (1, false) => "1 autre partie de la convention nomme ce métier".to_string(),
                    (n, false) => format!("{} autres parties de la convention nomment ce métier", n),
                },
                tete,
                manque,
                annexes: autres,
            }
        });
        let (tete, manque_du_compte) = compte_du_groupe(comptent_d_emblee);
        rubriques.push(AideDeLaRubrique { rubrique: de_la_ligne, tete, manque: manque_du_compte, convention, annexes, autres });
    }
    Ok(rubriques)
}
