//! L'AIDE D'UNE LIGNE DE PAIE (`convention-du-metier`) : ce que la convention de la compagnie fixe au metier de la carte,
//! rubrique par rubrique, telle que la bulle « i » au bout de la ligne le montre, chaque regle une fois, au niveau ou le
//! texte la pose : d'abord ce que la convention fixe a chaque personnel dont est le metier, ou a l'ensemble de son
//! personnel (`convention`, chacun sous son libelle) ; puis, annexe par annexe, deux lignes : l'annexe et le minimum le
//! plus bas qu'elle fixe pour les representations du salarie dans le mois
//! (`droit::minima::RubriqueDeLAnnexe::minimum_pour`, le meme que l'avertissement de minimum), puis ce a quoi il
//! correspond ; « voir plus » deplie ce que l'annexe fixe au metier (`detail`), puis ce qu'elle fixe a chaque personnel
//! dont il est (`personnel`, chacun sous son libelle), chaque ligne avec chaque passage que sa source cite : un passage de
//! la convention, l'adresse de la convention ouverte a son article, le passage surligne (`convention::adresse`) ; un
//! passage d'un autre texte, recopie avec son nom, et l'article ouvert sur Legifrance quand sa source le situe (`passages`). L'annexe de la compagnie vient seule, les autres se deplient. Une lecture : elle repond
//! toujours, et un metier dont rien n'est releve, ou un code qu'aucune liste n'a (une frappe en cours), ne rend aucune
//! rubrique.

use serde::Serialize;
use socle::echec::R;
use socle::forme::TexteDit;
use socle::grandeurs::{Cachets, MontantUnitaire};
use socle::mois::Mois;
use socle::texte::{euros, virgule};

use crate::catalogue::{Acte, Ecran, Fiche, Refus, Route, FORME};
use crate::declaration::{charge, dit, legendes};
use crate::enveloppe::{en_json, Charge, Dite, Phrase, Porte, Rendu};
use droit::catalogue::CodeDeRubrique;
use droit::contexte::{Contexte, IdSalarie, IdSpectacle};
use droit::emplois::CodeEmploi;
use droit::fiche::{AnnexeConvention, CaseEntreprise, Idcc, NomDeFiche};
use droit::minima::{CompteDuMois, MetierDansLAnnexe, RubriqueDeLAnnexe};
use droit::source::Fondement;
use engagement::minima::{ce_que_fixe_la_convention, minimum_de_la_rubrique, CeQueFixeAuMetier};
use socle::date::Jour;
use socle::echec::Classe;

/// Les routes de ce module, et leurs fiches.
pub const ROUTES: &[Fiche] = &[Fiche {
    route: Route::ConventionDuMetier,
    geste: "Dire ce que la convention fixe au métier, rubrique par rubrique.",
    charge: &ChargeDuMetier::CHARGE,
    exemple: r#"{"mois":"2026-11","metier":"MAR010"}"#,
    rend: "phrase : la convention ; manque : ce qui empêche de lire la convention de la carte ; etiquette : le nom du « i » ; rubriques : pour chacune (rubrique), tete : la convention et les représentations du salarié dans le mois, quand un minimum d'une annexe montrée d'emblée en dépend, et manque : ce qui empêche de les compter (le mois ne se lit pas), l'aide dit alors le plus bas des minimums ; convention : ce que la convention fixe à tout un personnel dont est le métier, une fois, chacun son libellé (à qui) et ses lignes, chaque règle avec lire : un lien par passage que la règle cite, le premier étant la règle elle-même (libelle ; adresse : la convention ouverte au passage ; pour le passage d'un autre texte, que son libellé recopie avec son nom, l'article sur Légifrance, ou rien) ; ses annexes (tete : l'annexe et « à partir de », minimum : le plus bas, convention : le montant de la convention, smic : le SMIC horaire du jour quand il passe par-dessus, le montant de la convention se barre ; dit : ce que paie ce minimum, ou, quand il est lui-même sous le SMIC, la phrase qui le dit, et smic_du : le jour de ce SMIC ; voir_plus, detail : ce que l'annexe fixe au métier, chaque minimum, son montant de même, et chaque règle, avec lire ; personnel : ce qu'elle fixe à tout un personnel dont est le métier, chacun son libellé et ses lignes ; une rubrique que l'annexe règle sans minimum ni tarif n'a ni dit ni voir_plus, detail et personnel se lisent d'emblée), et autres : les autres annexes, à déplier (libelle ; tete et manque, comme pour celles qui viennent d'emblée, quand un minimum de l'une d'elles dépend des représentations du mois ; annexes)",
    refus: &[
        FORME,
        Refus { classe: Classe::Disque, corriger: "le fichier que la phrase dit illisible" },
        Refus { classe: Classe::FichierAbsent, corriger: "le fichier livré que la phrase dit manquant : le signaler au développeur" },
    ],
    pendant_la_demande: crate::catalogue::PendantLaDemande::Refusee,
    acte: Acte::Lit,
    phrase: 100,
    ecran: Ecran::Lecture,
}];

charge! {
    /// La charge : le mois de la carte, le code de son metier, tel que la carte l'ecrit, son salarie, dont les
    /// representations du mois font le palier, et son spectacle (une emission de television change la convention du
    /// contrat : `engagement::minima::convention_du_contrat`).
    #[derive(Debug)]
    struct ChargeDuMetier {
        mois: Mois = legendes::MOIS,
        metier: TexteDit = dit("Métier", "le code du métier (MAR010…)"),
        niveau: Option<droit::minima::CleDeGrille> = dit("Niveau dans la grille", "le niveau du métier que la carte dit (sa case « Niveau dans la grille »), quand le catalogue ne le sait pas"),
        salarie: Option<IdSalarie> = dit("Salarié", "la clé de la fiche du salarié de la carte ; ses représentations du mois font le palier"),
        spectacle: Option<IdSpectacle> = dit("Spectacle", "la clé de la fiche du spectacle de la carte ; une émission de télévision change la convention du contrat"),
        modifications: Option<Vec<crate::mois::ModificationEnCours>> = crate::mois::MODIFICATIONS_FACULTATIVES,
    }
}

/// Ce que la route rend : sa phrase (la convention, ou qu'elle ne fixe rien),
/// ce qui empeche de lire la convention de la carte, le nom du « i », et l'aide de chaque rubrique que la convention
/// prevoit pour le metier.
#[derive(Debug, Serialize)]
struct ConventionDuMetier {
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
    /// Ce qui empeche de compter les representations du salarie : le refus du mois (`crate::mois::mois_designe`), tel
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
    lire: Vec<LePassage>,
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

/// UN PASSAGE QU'UNE LIGNE CITE, tel que l'aide le montre (`passages`) : un passage de la convention, son libelle et
/// l'adresse de la page de la convention ouverte a son article, le passage surligne (`convention::adresse`) ; un passage
/// d'un autre texte (une loi que la regle reprend), que le dossier de la compagnie ne porte pas, recopie avec son nom dans
/// son libelle (`droit::source::Source::recopie`), et l'adresse de l'article sur Legifrance quand sa source la dit ; sans
/// elle, pas d'adresse. Un avis de la carte montre ainsi chacun de ses liens (`crate::mois::AvisVu`, `lus`).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub(crate) struct LePassage {
    libelle: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    adresse: Option<String>,
}

impl LePassage {
    /// Un lien que la route nomme elle-meme (le texte entier d'une convention : `engagement::LienDUnAvis::Convention`).
    pub(crate) fn lien(libelle: &str, adresse: &socle::garde_reseau::Url) -> LePassage {
        LePassage { libelle: libelle.to_string(), adresse: Some(adresse.texte().to_string()) }
    }
}

impl Dite for ConventionDuMetier {
    fn phrase(&self) -> &Phrase {
        &self.phrase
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

/// Le titre d'une annexe, tel que la fiche Entreprise le dit (`champs-base.json`, les libelles de « Annexe de la
/// convention ») : son numero et son nom court.
fn titre_de(annexe: AnnexeConvention) -> R<String> {
    let champ = declarations::champs::champ(NomDeFiche::Entreprise, CaseEntreprise::AnnexeConvention)?;
    champ.and_then(|c| c.libelles).and_then(|l| l.de(annexe.as_str()).map(str::to_string)).ok_or_else(|| socle::fichiers::absent(&format!("annexe_convention.libelles.{}", annexe)))
}

/// CHAQUE PASSAGE QUE CITE LA SOURCE `source` d'une valeur, dans son ordre, lu dans la convention `idcc` (`lus`).
fn passages(idcc: &Idcc, source: &Fondement) -> R<Vec<LePassage>> {
    let lus = lus(source.sources().into_iter().map(|s| (s, Some(idcc))))?;
    if lus.is_empty() {
        return Err(socle::fichiers::absent("source"));
    }
    Ok(lus)
}

/// LES PASSAGES CITES `cites`, dans leur ordre, chacun avec la convention qui le lit (aucune : la loi seule), tels qu'on
/// les montre, la seule redaction d'un passage cite (l'aide d'une ligne, un avis de la carte) : un passage de l'entrepot
/// de sa convention ouvre la convention a son article, le passage surligne ; un passage d'un autre texte se recopie avec
/// son nom (`droit::source::Source::recopie`), et ouvre son article sur Legifrance quand sa source le situe
/// (`LePassage`). Plusieurs passages d'une convention se distinguent par leur rang.
pub(crate) fn lus<'a>(cites: impl IntoIterator<Item = (&'a droit::source::Source, Option<&'a Idcc>)>) -> R<Vec<LePassage>> {
    let cites: Vec<_> = cites.into_iter().collect();
    // La convention dont le passage est, quand il est de son entrepot, a un article.
    fn de_la_convention<'b>(s: &droit::source::Source, idcc: Option<&'b Idcc>) -> Option<&'b Idcc> {
        idcc.filter(|i| s.fichier.code() == Some(i.to_string().as_str()) && s.article.is_some())
    }
    let combien = cites.iter().filter(|(s, i)| de_la_convention(s, *i).is_some()).count();
    let mut rang = 0;
    let mut lus = Vec::new();
    for (s, idcc) in cites {
        match de_la_convention(s, idcc) {
            Some(idcc) => {
                rang += 1;
                let article = s.article.as_deref().map(droit::dila::IdDila::lire).transpose()?;
                let passage = TexteDit::lire(&s.citation)?;
                let libelle = if combien == 1 { "lire dans la convention".to_string() } else { format!("lire dans la convention ({})", rang) };
                lus.push(LePassage { libelle, adresse: Some(crate::convention::adresse(idcc, article.as_ref(), Some(&passage))) });
            }
            None => lus.push(LePassage { libelle: s.recopie(), adresse: s.legifrance.as_ref().map(droit::dila::ArticleDeLegifrance::adresse) }),
        }
    }
    Ok(lus)
}

/// CE QUE DIT L'AIDE D'UNE RUBRIQUE A LAQUELLE LA CONVENTION NE FIXE PAS DE MINIMUM POUR LE METIER : cela, et rien
/// d'autre. Sous un plancher, l'avertissement de la ligne sonne quand meme (`engagement::minima::sous_le_smic`, le
/// plancher des cachets de la convention : `engagement::minima::avertissements`).
const SANS_MINIMUM: &str = "Il n'y a pas de minimum fixé par la convention pour ce métier.";

/// CE QUE DIT L'AIDE D'UN MINIMUM QUE LE TEXTE NOMME SANS MONTANT QUI SE LISE (`droit::minima::MinimumDeLAnnexe::montant`).
const SANS_MONTANT: &str = "le texte n'en donne pas le montant";

/// L'aide de la rubrique `r` dans l'annexe `a`, pour ce que le salarie compte dans le mois (`compte` ; sans compte, le
/// plus bas de ses minimums), au `jour` (celui du tarif d'une rubrique sans minimums :
/// `engagement::minima::minimum_de_la_rubrique` ; celui du SMIC `smic` que l'aide met par-dessus les minimums de la
/// convention, `droit::contexte::Contexte::smic_livre`).
fn aide_de_l_annexe(ctx: &Contexte, f: &CeQueFixeAuMetier, a: &MetierDansLAnnexe, r: &RubriqueDeLAnnexe, compte: Option<&CompteDuMois>, jour: &Jour, smic: Option<MontantUnitaire>) -> R<AideDeLAnnexe> {
    let (idcc, convention) = (&f.idcc, f.convention()?);
    let titre = titre_de(a.annexe)?;
    // Un minimum de la convention, et le SMIC par-dessus quand il est plus haut ; `apres`, ce qui suit le SMIC.
    let montant_dit = |montant: MontantUnitaire, apres: Option<&'static str>| -> R<MontantDeLAide> {
        let par_dessus = match smic {
            Some(s) => engagement::minima::smic_par_dessus(ctx, &r.rubrique, montant, s)?,
            None => None,
        };
        Ok(MontantDeLAide { convention: euros(montant), smic: par_dessus.map(euros), apres: par_dessus.and(apres) })
    };
    // Ce que la compagnie a pose empeche de lire le tarif : l'aide le dit, et le reste se lit.
    let (minimum, illisible) = match minimum_de_la_rubrique(ctx, convention, r, compte, Some(jour))? {
        Ok(m) => (m, None),
        Err(e) => (None, Some(e.phrase)),
    };
    let le_plus_bas = minimum.as_ref().map(|(montant, _)| montant_dit(*montant, None)).transpose()?;
    // Une rubrique que le texte regle sans minimum ni tarif (une mention, une majoration d'heures) : l'aide n'a que ses
    // regles, chacune une fois, a son niveau et a son passage, sans rien a deplier.
    let que_des_regles = r.minima.is_empty() && !engagement::a_un_tarif_conventionnel(&r.rubrique) && r.toutes_les_regles().next().is_some();
    let (tete, dit) = match (&minimum, illisible) {
        (Some((_, quoi)), _) => (format!("{} · à partir de", titre), Some(format!("{}, {}", r.nom, quoi))),
        (None, Some(phrase)) => (titre, Some(format!("{} : {}", r.nom, phrase))),
        (None, None) if que_des_regles => (titre, None),
        // Une rubrique sans minimum dont la convention ne fixe pas le tarif.
        (None, None) if r.minima.is_empty() && !engagement::a_un_tarif_conventionnel(&r.rubrique) => (titre, Some(SANS_MINIMUM.to_string())),
        (None, None) if r.minima.is_empty() => (titre, Some(format!("{} : le logiciel n'a pas le tarif de la convention à ce jour", r.nom))),
        // Des minimums, dont aucun ne vaut pour les representations du salarie dans le mois : sans compte, chacun
        // peut valoir, et le plus bas est la. Ou l'un de ceux qui peuvent valoir n'a pas de montant dans le texte : le
        // plus bas ne se sait pas, l'aide n'en annonce aucun (`RubriqueDeLAnnexe::minimum_pour`).
        (None, None) => match r.sans_montant_qui_peut_valoir(compte) {
            Some(m) => (titre, Some(format!("{} : {} : {}", r.nom, m.dit(), SANS_MONTANT))),
            None => {
                let n = compte.map(|x| x.representations);
                let dit = match n {
                    Some(n) => format!("{} : l'annexe ne fixe pas de minimum pour {} dans le mois", r.nom, representations_dites(n)),
                    None => format!("{} : l'annexe ne fixe pas de minimum", r.nom),
                };
                (titre, Some(dit))
            }
        },
    };
    let mut detail = Vec::new();
    for m in &r.minima {
        let ligne = match convention.montant_du(m)? {
            Some(x) => LigneDuDetail { dit: format!("{}, {} :", a.nom, m.dit()), minimum: Some(montant_dit(x, Some("(SMIC)"))?), lire: passages(idcc, &m.source)? },
            None => LigneDuDetail { dit: format!("{}, {} : {}", a.nom, m.dit(), SANS_MONTANT), minimum: None, lire: passages(idcc, &m.source)? },
        };
        detail.push(ligne);
    }
    // Le tarif d'une rubrique sans minimums : au premier passage de sa premiere regle, celui qui le fixe.
    let premiere = r.toutes_les_regles().next().and_then(|g| g.source.sources().into_iter().next().cloned());
    if let (true, Some((montant, quoi)), Some(s)) = (r.minima.is_empty(), &minimum, premiere) {
        detail.push(LigneDuDetail { dit: format!("{}, {} :", r.nom, quoi), minimum: Some(montant_dit(*montant, Some("(SMIC)"))?), lire: passages(idcc, &Fondement::Texte(vec![s]))? });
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

/// `convention-du-metier` : ce que releve la convention du contrat pour une carte du mois
/// (`engagement::minima::ce_que_fixe_la_convention`, la fiche Entreprise et la convention que l'avertissement lit : celle
/// du salarie et du spectacle de la carte), pour les representations du salarie dans ce mois, toutes ses cartes
/// comprises, ses modifications en cours avec elles, comme l'apercu les compte
/// (`crate::mois::mois_designe`, `engagement::minima::compte_du_salarie`), dits dans l'aide de chaque rubrique dont un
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
        None => Ok(e.phrase),
        Some(_) => Err(e),
    };
    let f = match de_la_carte(ctx, &code, c.niveau.as_ref(), c.mois, c.salarie.as_ref(), c.spectacle.as_ref()) {
        Ok(Some(f)) => f,
        Ok(None) => return Ok(rien()),
        Err(e) => return Ok(ConventionDuMetier { manque: Some(dit_ce_qui_manque(e)?), ..rien() }),
    };
    let (compte, manque) = match &c.salarie {
        Some(s) => match crate::mois::mois_designe(ctx, c.mois, c.modifications.into_iter().flatten()) {
            Ok((vue, _)) => (Some(engagement::minima::compte_du_salarie(&vue, s)?), None),
            Err(e) => (None, Some(dit_ce_qui_manque(e)?)),
        },
        // Une carte sans salarie : personne dont compter les representations.
        None => (None, None),
    };
    let jour = engagement::jour_du_tarif(&[], c.mois);
    // Le SMIC du calcul (`Contexte::smic_livre`) ; une annee dont le logiciel n'a pas le bareme ne ferme pas l'aide :
    // elle ne compare alors rien.
    let smic = ctx.smic_livre(&jour)?.ok().flatten();
    // La tete de l'aide d'une rubrique dont les minimums dependent des representations du salarie dans le mois.
    let compte_dit = match (&compte, &manque) {
        (Some(x), _) => format!("Convention {} : {} dans le mois.", f.idcc, representations_dites(x.representations)),
        (None, Some(_)) => format!("Convention {} : le mois ne se compte pas, le plus bas des minimums.", f.idcc),
        (None, None) => format!("Convention {} : sans salarié sur la carte, le plus bas des minimums.", f.idcc),
    };
    let mut rubriques = Vec::new();
    for code in f.releve.rubriques_de(None) {
        let mut annexes = Vec::new();
        let mut autres = Vec::new();
        // Ce que les clauses generales fixent a tout un personnel dont est le metier : une fois, au-dessus des annexes.
        let convention = f.releve.generales_de(&code).map(|g| regles_pour(&f.idcc, g.libelle_dans_la_convention(), &g.regles)).collect::<R<Vec<_>>>()?;
        // Une rubrique qu'une annexe regle sans minimum ni tarif (une majoration) : une annexe qui nomme le metier sans
        // la prevoir ne la prevoit pas, et l'aide le dit, annexe par annexe ; aucun texte releve ne la fixe a ce metier
        // la (`droit::minima::Convention::releve_du_metier` y porte aussi ce que l'annexe fixe a chaque personnel dont il est).
        // Quand la convention la regle elle-meme pour ce metier (`convention`), aucune annexe ne s'en tait : l'aide ne le
        // dit pas.
        let regle_ailleurs = if convention.is_empty() { f.releve.annexes.iter().filter_map(|a| a.rubrique(&code)).find(|r| r.minima.is_empty() && !engagement::a_un_tarif_conventionnel(&r.rubrique)) } else { None };
        let ne_prevoit_pas = |annexe: AnnexeConvention, nom: &str| -> R<AideDeLAnnexe> {
            Ok(AideDeLAnnexe {
                tete: titre_de(annexe)?,
                minimum: None,
                dit: Some(format!("L'annexe ne prévoit pas de « {} » pour ce métier.", nom)),
                smic_du: None,
                voir_plus: None,
                detail: Vec::new(),
                personnel: Vec::new(),
            })
        };
        // Un minimum d'une annexe de chaque groupe (d'emblee, a deplier) depend-il des representations du mois ?
        let (mut comptent_d_emblee, mut comptent_a_deplier) = (false, false);
        for a in &f.releve.annexes {
            let aide = match (a.rubrique(&code), regle_ailleurs) {
                (Some(r), _) => aide_de_l_annexe(ctx, &f, a, r, compte.as_ref(), &jour, smic)?,
                (None, Some(r)) => ne_prevoit_pas(a.annexe, &r.nom)?,
                (None, None) => continue,
            };
            let compte_les_representations = a.rubrique(&code).is_some_and(RubriqueDeLAnnexe::compte_les_representations);
            if f.annexe.is_none_or(|x| x == a.annexe) {
                annexes.push(aide);
                comptent_d_emblee |= compte_les_representations;
            } else {
                autres.push(aide);
                comptent_a_deplier |= compte_les_representations;
            }
        }
        // Les representations du mois, et ce qui empeche de les compter, en tete d'un groupe d'annexes dont un minimum en
        // depend, et la seulement : le meme pour les annexes d'emblee et pour celles a deplier.
        let compte_du_groupe = |comptent: bool| if comptent { (Some(compte_dit.clone()), manque.clone()) } else { (None, None) };
        // L'annexe de la compagnie ne nomme pas ce metier : la convention ne lui fixe pas de minimum, ni la rubrique
        // qu'une autre annexe regle sans minimum. Une rubrique que seules les clauses generales reglent n'a rien a dire
        // par annexe : elles l'ont dit.
        if let (Some(x), true) = (f.annexe, annexes.is_empty()) {
            match (regle_ailleurs, convention.is_empty()) {
                (Some(r), _) => annexes.push(ne_prevoit_pas(x, &r.nom)?),
                (None, false) => {}
                (None, true) => annexes.push(AideDeLAnnexe { tete: titre_de(x)?, minimum: None, dit: Some(SANS_MINIMUM.to_string()), smic_du: None, voir_plus: None, detail: Vec::new(), personnel: Vec::new() }),
            }
        }
        let autres = (!autres.is_empty()).then(|| {
            let (tete, manque) = compte_du_groupe(comptent_a_deplier);
            AutresAnnexes {
                libelle: if autres.len() == 1 { "1 autre annexe nomme ce métier".to_string() } else { format!("{} autres annexes nomment ce métier", autres.len()) },
                tete,
                manque,
                annexes: autres,
            }
        });
        let (tete, manque_du_compte) = compte_du_groupe(comptent_d_emblee);
        rubriques.push(AideDeLaRubrique { rubrique: code, tete, manque: manque_du_compte, convention, annexes, autres });
    }
    Ok(ConventionDuMetier { phrase: socle::phrase!("Ce que la convention {} fixe au métier, rubrique par rubrique.", f.idcc), manque: None, etiquette: Some("Ce que la convention fixe".to_string()), rubriques })
}
