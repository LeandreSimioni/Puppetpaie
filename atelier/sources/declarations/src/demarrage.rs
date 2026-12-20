//! POUR DEMARRER : ce qu'une compagnie neuve peut remplir d'avance, d'un coup.
//!
//! Une compagnie neuve ne decouvre pas ce qui lui manque un refus apres l'autre (le taux AT/MP, l'effectif, la medecine
//! du travail, le compte Urssaf...) : tout se dit d'un coup, ce que chaque case servira, OU elle vit, et ou la compagnie
//! TROUVE la valeur (l'aide du champ, `champs-base.json`). Une case y est exigee pour un geste ou utile pour un geste ; le refus reste a l'acte.
//!
//! Les regles ne sont pas recopiees : le bareme de l'annee se demande au contexte (`Contexte::bareme` : le taux AT/MP,
//! l'effectif, la premiere embauche), ce que chaque acte exige des fiches a `champs-base.json` (`exige_par`), que l'acte
//! lit aussi (`champs::refus_des_manques`) : un champ qu'on y marque sans qu'un acte le lise serait un faux manque.

use droit::fiche::Lue as _;
use serde::Serialize;

use droit::contexte::Contexte;
use droit::fiche::{CaseARemplir, CaseDeFiche, CaseEntreprise, ChampsEntreprise, NomDeFiche, OuRemplir};
use crate::dsn_lue::PieceQuiLaPorte;
use socle::date::Jour;
use socle::echec::{de_cote, Classe, R};

/// Le titre d'un spectacle que l'import n'a pas ecrit.
const TITRE_A_COMPLETER: &str = "A COMPLETER";

/// LA CASE A REMPLIR D'UNE LIGNE, telle que la page la lit : l'endroit de sa fiche en mots (`ou`, son lien), la cle du
/// sous-onglet qui l'ouvre (`onglet`), la racine de la case (`champ`), et la cle du salarie ou du spectacle dont la
/// fiche s'ouvre.
pub fn remplir_ecrite<S: serde::Serializer>(c: &CaseARemplir, s: S) -> Result<S::Ok, S::Error> {
    #[derive(Serialize)]
    struct Ecrite<'a> {
        ou: String,
        onglet: &'static str,
        champ: Option<CaseDeFiche>,
        #[serde(skip_serializing_if = "Option::is_none")]
        salarie: Option<&'a droit::contexte::IdSalarie>,
        #[serde(skip_serializing_if = "Option::is_none")]
        spectacle: Option<&'a droit::contexte::IdSpectacle>,
    }
    let (salarie, spectacle) = match &c.ou {
        OuRemplir::Salarie { cle, .. } => (Some(cle), None),
        OuRemplir::Spectacle { cle, .. } => (None, Some(cle)),
        _ => (None, None),
    };
    Ecrite { ou: c.ou.endroit(), onglet: c.ou.onglet(), champ: c.case, salarie, spectacle }.serialize(s)
}

/// UNE LIGNE DE « POUR DEMARRER » : la case a remplir (`remplir` : ou elle vit, et la racine de son chemin, aucune pour ce
/// qui ne se remplit pas dans une fiche ; `case`, son chemin dans la fiche, que l'ecran dessine), ou la
/// compagnie trouve la valeur (`trouver`). Elle dit ce qu'elle bloque (`bloque`), ou, quand rien ne se refuse sans elle,
/// ce qu'elle sert (`utile`) et ce qui se passe sinon (`sinon`). Celle d'un salarie ou d'un spectacle dit aussi qui
/// (`qui`), sous le nom duquel elle se range ; une structure dit ses cases (`cases`) ; une valeur que le moteur propose
/// se dit (`propose`). `route` y ajoute sa phrase entiere (`phrase`) et ce qu'elle sert (`pour`).
#[derive(Debug, Clone, Serialize)]
pub struct Manque {
    pub cle: String,
    pub libelle: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bloque: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub utile: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sinon: Option<String>,
    #[serde(flatten, serialize_with = "remplir_ecrite")]
    pub remplir: CaseARemplir,
    pub case: Option<crate::champs::CheminDeFiche>,
    pub trouver: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cases: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub qui: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub propose: Option<ValeurProposee>,
    /// CE QUE SA CASE MONTRE D'ABORD, quand ce n'est ni ce que la fiche ecrit ni une proposition (`propose`, qu'« Enregistrer »
    /// valide) : la ligne du taux AT/MP d'une annee d'avant s'ouvre a sa date d'effet, ses autres parties vides
    /// (`manques`) ; rien ne part tant qu'on n'y touche pas. `pour-demarrer` en fait la valeur de la case
    /// (`routes::rappels::ManqueVu`).
    #[serde(skip)]
    pub depart: Option<droit::fiche::ValeurDeCase>,
    /// LES ANNEES DONT LA LIGNE DEMANDE L'EFFECTIF (`manques`) : chacune se dit par la route `effectif`, que
    /// `pour-demarrer` rend en case, pre-remplie de ce que les paies reprises en donnent, et que son « Enregistrer »
    /// joue (`effectifs`, `routes::rappels::ManqueVu`).
    #[serde(skip)]
    pub annees_d_effectif: Vec<socle::mois::Annee>,
    /// L'EFFECTIF QUE LES PAIES REPRISES DONNENT de ces annees (`engagement::effectif_repris`), un par annee, que `route`
    /// calcule une fois pour toutes les lignes ; `pour-demarrer` en fait les cases de la ligne.
    #[serde(skip)]
    pub effectifs: Vec<engagement::effectif_repris::EffectifRepris>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub phrase: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pour: Option<String>,
    /// La piece qui la porterait (une DSN deposee, que l'import reprend, ou aucune : elle se saisit), jugee par `manques`
    /// pour une case d'une fiche. Elle ne se dit que dans ce qu'une DSN pourrait donner (`route`, `ParUneDsn`) : ailleurs
    /// elle ne s'ecrit pas.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub piece: Option<PieceQuiLaPorte>,
}

/// UNE VALEUR QUE LE MOTEUR PROPOSE pour la case d'une ligne, que la compagnie valide ou corrige : elle s'ecrit comme la
/// case la tient, la page en remplit la case (un texte ; un jour en AAAA-MM-JJ), et se dit dans la phrase de la ligne
/// (`dite` : un jour en JJ/MM/AAAA). Une valeur que `trouver` dit deja avec ce qui la fonde (`DejaDite` : le code d'une
/// case `choix`, que `trouver` nomme par son libelle ; le titre que les bulletins de l'ancien logiciel portent) ne se
/// redit pas : elle se dit une fois.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum ValeurProposee {
    Texte(String),
    Jour(Jour),
    DejaDite(String),
}

impl ValeurProposee {
    /// Ce que la phrase en dit ; `None` : une valeur que `trouver` dit deja.
    fn dite(&self) -> Option<String> {
        match self {
            ValeurProposee::Texte(t) => Some(t.clone()),
            ValeurProposee::Jour(j) => Some(j.jj_mm_aaaa()),
            ValeurProposee::DejaDite(_) => None,
        }
    }
}

impl Manque {
    /// Une ligne qui bloque `bloque`, sur la case `remplir` (sans case : ce qui ne se remplit pas dans une fiche) ; aucune
    /// piece ne la porte, sauf a le dire (`portee_par`).
    fn bloquante(cle: &str, libelle: String, bloque: &str, remplir: CaseARemplir, trouver: String) -> Manque {
        Manque {
            cle: cle.to_string(),
            libelle,
            bloque: Some(bloque.to_string()),
            utile: None,
            sinon: None,
            case: remplir.case.map(crate::champs::CheminDeFiche::de),
            remplir,
            trouver,
            cases: None,
            qui: None,
            propose: None,
            depart: None,
            annees_d_effectif: Vec::new(),
            effectifs: Vec::new(),
            phrase: None,
            pour: None,
            piece: None,
        }
    }

    /// Une ligne utile a `utile`, sans laquelle `sinon` ; aucune piece ne la porte, sauf a le dire (`portee_par`).
    pub fn utile(cle: String, libelle: String, utile: String, sinon: &str, remplir: CaseARemplir, trouver: String) -> Manque {
        Manque { bloque: None, utile: Some(utile), sinon: Some(sinon.to_string()), ..Manque::bloquante(&cle, libelle, "", remplir, trouver) }
    }

    /// La fiche dont la ligne demande une case, quand c'en est une (le salarie ou le spectacle qu'elle nomme, ou
    /// l'employeur) ; aucune pour une page de la Configuration.
    pub fn fiche(&self) -> Option<droit::fiche::FicheNommee> {
        self.remplir.ou.fiche()
    }

    /// L'ENDROIT DE LA LIGNE EN MOTS, tel que sa phrase et la suite d'un refus le disent : celui de sa case
    /// (`OuRemplir::endroit`), qui nomme la fiche d'un salarie ou d'un spectacle ; une ligne d'une page qui dit qui
    /// (`qui`) ne vise que son contrat (la nature d'un contrat repris, `natures_par_une_dsn`) et le redit.
    pub fn endroit(&self) -> String {
        match (self.fiche(), &self.qui) {
            (None, Some(qui)) => format!("{}, le contrat de {}", self.remplir.ou.endroit(), qui),
            _ => self.remplir.ou.endroit(),
        }
    }

    /// La meme ligne, que `piece` porte.
    fn portee_par(self, piece: PieceQuiLaPorte) -> Manque {
        Manque { piece: Some(piece), ..self }
    }
}

/// CE QUE L'IMPORT A REPRIS, pour ranger ce qui manque (`route`) : rien (la compagnie n'a rien importe), des pieces sans
/// aucune DSN, ou une DSN au moins. C'est sans DSN que ce qu'une DSN porterait se dit a part : l'ajouter au dossier et
/// relancer l'import pourrait le remplir ; avec une DSN reprise, ce qui manque encore se saisit. Sans DSN, l'import dit
/// aussi les annees dont il a repris une paie (`annees` : une DSN de ces annees-la peut exister, et declarer leur taux
/// AT/MP) et les salaries dont un contrat repris attend sa nature (`natures_a_dire`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CeQueLImportARepris {
    Rien,
    SansDsn { annees: std::collections::BTreeSet<socle::mois::Annee>, natures_a_dire: Vec<droit::contexte::IdSalarie> },
    AvecDsn,
}

/// LA PHRASE DE CE QU'UNE DSN POURRAIT DONNER, quand l'import n'en a repris aucune.
const AJOUTEZ_UNE_DSN: &str =
    "Il nous manque encore quelques informations : une DSN déposée pourrait les donner. Ajoutez-en une au dossier de l'import, puis relancez l'import.";

/// CE QU'UNE DSN POURRAIT DONNER, quand l'import n'en a repris aucune : la phrase, et chaque ligne qu'elle remplirait.
#[derive(Debug, Clone, Serialize)]
pub struct ParUneDsn {
    pub phrase: String,
    pub manques: Vec<Manque>,
}

/// CE QUE LE MOTEUR A POSE DE LUI-MEME (`poses`), ou ce qui se dit en information a la place d'une ligne : son libelle,
/// d'ou il vient (`texte`), ou il se change.
#[derive(Debug, Clone, Serialize)]
pub struct Pose {
    pub cle: String,
    pub libelle: String,
    pub texte: String,
    #[serde(flatten, serialize_with = "remplir_ecrite")]
    pub remplir: CaseARemplir,
}

/// `pour-demarrer` : sa phrase, chaque ligne et chaque pose en phrase entiere (`phrases`), son titre et sa note, les
/// lignes a saisir (`manques`), ce qu'une DSN pourrait donner (`dsn`, `route`), et ce que le moteur a pose (`poses`).
#[derive(Debug, Clone, Serialize)]
pub struct PourDemarrer {
    pub phrase: String,
    pub phrases: Vec<String>,
    pub titre: String,
    pub note: String,
    pub manques: Vec<Manque>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dsn: Option<ParUneDsn>,
    pub poses: Vec<Pose>,
}

/// Le champ `cle` de la fiche Employeur (`champs-base.json`), que cette table doit porter.
fn champ_entreprise(cle: impl Into<CaseDeFiche>) -> R<crate::champs::Champ> {
    let cle = cle.into();
    crate::champs::champ(NomDeFiche::Entreprise, cle)?.ok_or_else(|| socle::echec::livree(&crate::champs::BASE, &format!("entreprise.{}", cle)))
}

/// Le libelle et l'aide du champ `cle` de la fiche Employeur (`champs-base.json`).
fn champ(cle: impl Into<CaseDeFiche>) -> R<(String, String)> {
    let c = champ_entreprise(cle)?;
    Ok((c.libelle, c.aide))
}

/// Une ligne qui bloque, sur une case de la fiche Employeur ; une structure dit ses cases (leur nom, leur forme, leurs
/// valeurs), d'apres la table qui les decrit.
fn manque_de_la_case(cle: impl Into<CaseDeFiche>, libelle: String, bloque: &str, trouver: String) -> R<Manque> {
    let nom: CaseDeFiche = cle.into();
    let piece = PieceQuiLaPorte::de_la_case(NomDeFiche::Entreprise, &crate::champs::CheminDeFiche::de(nom));
    let mut l = Manque::bloquante(nom.nom(), libelle, bloque, CaseARemplir::de_l_entreprise(nom), trouver).portee_par(piece);
    l.cases = match champ_entreprise(nom)?.champs.as_deref() {
        Some(cases) => Some(crate::champs::cases_dites(cases)?),
        None => None,
    };
    Ok(l)
}

/// LA LICENCE D'ENTREPRENEUR DE SPECTACLES est-elle exigee de la compagnie `ent` ? « Est entrepreneur de spectacles
/// vivants toute personne qui exerce une activite d'exploitation de lieux de spectacles, de production ou de diffusion de
/// spectacles » (L7122-2) ; il exerce « sous reserve de [...] declarer son activite », declaration qui « donne lieu a la
/// delivrance d'un recepisse [...] valant licence » (L7122-3) ; celui dont ce n'est pas l'activite principale declare ses
/// artistes et techniciens par le guichet unique, pas en DSN (L7122-22, L7122-23 ; `atelier/reference/sources/
/// code-du-travail/articles-20261023.md`, « L'entrepreneur de spectacles vivants et sa declaration »). La norme DSN
/// l'ecrit dans chaque contrat (S21.G00.40.049, `norme-dsn/texte-2027/bloc-S21.G00.40.txt` l. 1418-1426).
///
/// Deux faits la rendent exigee, lus ici pour « Pour demarrer » et pour la DSN :
/// - la convention dont c'est le champ (3090, 1285 ; et la compagnie qui n'a pas dit la sienne) : `exige_si` du champ
///   `licence_spectacle` (`champs-base.json`) ;
/// - dans une convention ou la case se montre (`si` : 1790, 3252), la compagnie engage pour un spectacle
///   (`spectacle` : un spectacle configure pour « Pour demarrer », un contrat de spectacle pour la DSN). Un lieu en 1790
///   sans spectacle n'a rien a dire ; l'audiovisuel ne voit pas la case.
pub fn licence_exigee(ent: &ChampsEntreprise, spectacle: bool) -> R<bool> {
    let c = champ_entreprise(CaseEntreprise::LicenceSpectacle)?;
    Ok(c.exige(ent) || (spectacle && crate::champs::condition_remplie(c.si.as_ref(), ent)))
}

/// La compagnie emploie-t-elle des intermittents ? Un spectacle actif le dit : un CDDU se rattache a un spectacle.
fn a_des_spectacles(ctx: &Contexte) -> bool {
    ctx.spectacles.values().any(|s| !s.archivee())
}

/// CE QUI MANQUE A LA FICHE D'UN SALARIE OU D'UN SPECTACLE (`champs::manquants`) : la liste que « Pour demarrer » dit
/// d'elle, et la seule que sa pastille lit (`routes::ouverture`). Elle ne dit « complet » que si aucun acte ne la
/// refusera ensuite.
///
/// LE METIER SE CHOISIT A CHAQUE ENGAGEMENT, par l'employeur (Leandre, 22/11/2026 : « le métier, c'est choisi à
/// l'engagement ») : celui de la fiche d'un salarie n'est que le metier habituel, propose sur une carte neuve
/// (`engagement::proposees`). La fiche ne reclame donc pas les cases que le metier decide
/// (`emplois::ChampsDuMetier::CASES`) ; la DSN les exige de la fiche que la paie lit, le metier de l'engagement
/// par-dessus (`dsn::exiges`, `emplois::emploi_de`).
///
/// Un spectacle ne se rattache qu'a un contrat d'usage qui declare son numero d'objet (S21.G00.40.050 : « n'est
/// autorisée que si la Nature du contrat est 02 ou 10 », et un CDD ordinaire ne se rattache a aucun spectacle :
/// `contrats-base.json`) : ce que sa fiche exige se demande des qu'elle est active, avant le premier engagement.
pub fn manquants_de_la_fiche(f: crate::champs::FicheAJuger<'_>) -> R<Vec<crate::champs::Manquant>> {
    let du_metier = |m: &crate::champs::Manquant| droit::emplois::ChampsDuMetier::CASES.iter().any(|k| droit::fiche::CaseDeFiche::from(*k) == m.cle.champ);
    Ok(match f {
        crate::champs::FicheAJuger::Salarie(s) => crate::champs::manquants(s)?.into_iter().filter(|m| !du_metier(m)).collect(),
        f => f.manquants()?,
    })
}

/// Une suspension saisie (un imprevu du bloc 65) dont le motif n'est pas remunere, d'un salarie dont un engagement est
/// paye au mois : la cle de cet engagement (seul son calcul lit la sante d'une suspension,
/// `calcul::sante_de_la_suspension`).
fn une_suspension_non_remuneree(ctx: &Contexte) -> R<Option<droit::natures::AuMois>> {
    use engagement::imprevus::Suspend;
    let Some(imprevus) = de_cote(engagement::imprevus::tous(&ctx.racine))? else { return Ok(None) };
    for imp in imprevus {
        let Some(code) = imp.suspension().map(|s| s.motif) else { continue };
        if !engagement::imprevus::proprietes_du_motif(code, &imp.salarie().to_string())?.remunere {
            if let Some(cle) = de_cote(engagement::permanents::cle_du_salarie(ctx, imp.salarie()))?.flatten() {
                return Ok(Some(cle));
            }
        }
    }
    Ok(None)
}

/// La ligne d'une case vide qu'un acte exige ou qu'un geste sert (`champs::manquants`), ou elle vit, et la piece qui la
/// porterait (`piece`, jugee sur la case declaree) ; celle d'un salarie ou d'un spectacle dit qui (son nom) et porte sa
/// cle dans la sienne.
fn ligne(m: crate::champs::Manquant, piece: PieceQuiLaPorte, ou: OuRemplir) -> Manque {
    let racine = m.ecran.champ;
    let (bloque, utile, sinon) = match m.sert {
        crate::champs::Sert::Exigee(actes) => (crate::champs::actes_en_clair(&actes), None, None),
        crate::champs::Sert::Utile { gestes, sinon } => (None, crate::champs::actes_en_clair(&gestes), sinon),
    };
    let (cle, qui) = match &ou {
        OuRemplir::Salarie { cle, nom } => (format!("{}.{}", m.ecran, cle), Some(nom.clone())),
        OuRemplir::Spectacle { cle, nom } => (format!("{}.{}", m.ecran, cle), Some(nom.clone())),
        OuRemplir::Entreprise
        | OuRemplir::Metiers
        | OuRemplir::Organismes
        | OuRemplir::ModelesContrat
        | OuRemplir::Rubriques
        | OuRemplir::Identite
        | OuRemplir::Coffre
        | OuRemplir::Import
        | OuRemplir::PlanComptable => (m.ecran.to_string(), None),
    };
    Manque {
        cle,
        libelle: m.libelle,
        bloque,
        utile,
        sinon,
        remplir: CaseARemplir { ou, case: Some(racine), dans: None },
        case: Some(m.ecran),
        trouver: m.aide,
        cases: m.cases,
        qui,
        propose: None,
        depart: None,
        annees_d_effectif: Vec::new(),
        effectifs: Vec::new(),
        phrase: None,
        pour: None,
        piece: Some(piece),
    }
}

/// LA PIECE QUI PORTE LA CASE `cle` DE LA FICHE `f` (`PieceQuiLaPorte::de_la_case`). L'import ne complete une case que
/// vide (`routes::importation::completer`) : une case d'une structure deja entamee (une de ses cases dite, `dite`) ne
/// recoit rien d'une DSN, elle se saisit ; de meme un champ declare dont la forme lisible (`Manquant::ecran`) est deja
/// dite : il se derive d'elle a l'ecriture, l'import ne le complete pas (`completer::champs_a_completer`).
fn piece_de<F: droit::fiche::FicheSaisie>(f: &F, m: &crate::champs::Manquant) -> PieceQuiLaPorte {
    let entamee = m.cle.dans.is_some() && f.dite(m.cle.champ);
    let derivee = m.ecran.champ != m.cle.champ && f.dite(m.ecran.champ);
    if entamee || derivee {
        PieceQuiLaPorte::Aucune
    } else {
        PieceQuiLaPorte::de_la_case(F::NOM, &m.cle)
    }
}

/// Ce que l'effectif sert, et ce qu'on fait sans lui (Léandre, 20/12/2026 : « Je voulais que l'on suppose de base moins de
/// 11 », « Pour justement éviter de bloquer »).
const EFFECTIF_UTILE: &str = "l'effectif de toute paie (seuils de 11 et 50 salariés)";
const EFFECTIF_SINON: &str = "la compagnie compte moins de 11 salariés";

/// Tout ce qui manque a la compagnie pour ses premiers actes. Vide : rien ne manque. Une ligne dit ce qu'elle bloque
/// (`bloque`), ou, quand rien ne se refuse sans elle, ce qu'elle sert (`utile`) et ce qui se passe sinon (`sinon`).
pub fn manques(ctx: &Contexte) -> R<Vec<Manque>> {
    let ent = &ctx.entreprise;
    let mut out: Vec<Manque> = Vec::new();
    let intermittents = a_des_spectacles(ctx);
    // CE QUE LES ACTES EXIGENT DES FICHES (`exige_par` de `champs-base.json`, que chaque acte lit aussi :
    // `champs::refus_des_manques`) : l'entreprise, puis chaque salarie actif ; ce qui ne bloque rien dit ce qui se passe
    // sans lui (`sinon`).
    for m in crate::champs::manquants(ent)? {
        if m.cle.seul() == Some(documents::conges_spectacles::CLE_ADHERENT.into()) && !intermittents {
            continue;
        }
        let piece = piece_de(ent, &m);
        out.push(ligne(m, piece, OuRemplir::Entreprise));
    }
    for (cle, s) in ctx.salaries.iter().filter(|(_, s)| !s.archivee()) {
        let nom = match s.nomme() {
            Some(n) => n,
            None => cle.to_string(),
        };
        // L'import rattache un salarie a sa DSN par son NIR (`routes::import`, « Les salaries, par NIR ») : une fiche
        // sans NIR ne recoit rien d'une DSN, ce qui lui manque se saisit.
        let rattache = s.nir.dite().is_some();
        for m in manquants_de_la_fiche(crate::champs::FicheAJuger::Salarie(&s.champs))? {
            let piece = if rattache { piece_de(&s.champs, &m) } else { PieceQuiLaPorte::Aucune };
            out.push(ligne(m, piece, OuRemplir::Salarie { cle: cle.clone(), nom: nom.clone() }));
        }
    }
    for (cle, sp) in ctx.spectacles.iter().filter(|(_, s)| !s.archivee()) {
        let titre = match sp.titre.remplie() {
            Some(t) => t.to_string(),
            None => cle.to_string(),
        };
        for m in manquants_de_la_fiche(crate::champs::FicheAJuger::Spectacle(sp))? {
            let piece = piece_de(sp, &m);
            out.push(ligne(m, piece, OuRemplir::Spectacle { cle: cle.clone(), nom: titre.clone() }));
        }
    }
    // LE TITRE D'UN SPECTACLE QUE L'IMPORT N'A PAS ECRIT (« A COMPLETER » sur une fiche active : le contrat et le bulletin
    // l'imprimeraient tel quel) : la case se demande, avec le titre que les bulletins de l'ancien logiciel portent
    // (la note `titre_propose` de sa fiche), a valider ou a corriger, et le numero d'objet auquel il correspond.
    for (cle, sp) in ctx.spectacles.iter().filter(|(_, s)| !s.archivee()) {
        let lu = |t: Option<&str>| t.map(|t| t.trim().to_string()).filter(|t| !t.is_empty());
        if !lu(sp.titre.remplie()).is_none_or(|t| t.eq_ignore_ascii_case(TITRE_A_COMPLETER)) {
            continue;
        }
        let objet = match lu(sp.numero_objet.remplie()) {
            Some(o) => o,
            None => cle.to_string(),
        };
        let propose = lu(sp.titre_propose.as_deref());
        let trouver = match &propose {
            Some(t) => {
                let ou_lu: String = lu(sp.titre_lu_dans.as_deref()).iter().map(|d| format!(" dans la case « {} »", d)).collect();
                format!("Proposé : « {} », lu{} des bulletins de l'ancien logiciel pour le numéro d'objet {}. Validez-le ou corrigez-le.", t, ou_lu, objet)
            }
            None => format!("Aucune pièce reprise ne porte le titre du numéro d'objet {} : celui que vous avez déclaré à France Travail.", objet),
        };
        let mut l = Manque::utile(
            format!("titre.{}", cle),
            "Titre".into(),
            "les contrats et les bulletins".into(),
            "ils impriment « A COMPLETER »",
            CaseARemplir::du_spectacle(cle, &format!("numéro d'objet {}", objet), droit::fiche::CaseSpectacle::Titre),
            trouver,
        );
        l.qui = Some(format!("Numéro d'objet {}", objet));
        // Le titre propose se dit dans `trouver`, avec la case et le numero d'objet d'ou il vient : une fois.
        l.propose = propose.map(ValeurProposee::DejaDite);
        out.push(l);
    }
    // La licence d'entrepreneur de spectacles : la DSN l'ecrit dans chaque contrat (S21.G00.40.049) et refuse sans elle
    // QUAND ELLE EST EXIGEE de la compagnie (`exige_si` de `champs-base.json`, lu par `dsn::licence_du_contrat` aussi) :
    // en 1790 et en 3252 la case se montre sans etre exigee, dans l'audiovisuel elle ne se montre pas.
    // Elle peut etre datee (une par periode) : le contexte la resout au jour.
    if ctx.licence(&ctx.aujourdhui).is_none_or(|l| l.trim().is_empty()) && licence_exigee(ent, intermittents)? {
        let (libelle, aide) = champ(CaseEntreprise::LicenceSpectacle)?;
        out.push(manque_de_la_case(CaseEntreprise::LicenceSpectacle, libelle, "la DSN", aide)?);
    }
    // L'EFFECTIF, puis le reste du bareme de l'annee : le contexte refuse lui-meme, avec la phrase qui dit ou trouver ce
    // qui manque. L'effectif a part : le bareme s'arrete au premier refus (le taux AT/MP), et tout doit sortir d'un coup.
    // La date de la premiere embauche n'est demandee que quand l'effectif ne se connait pas autrement : un seuil d'effectif
    // n'est franchi qu'apres « cinq années civiles consécutives » (CSS, art. L. 130-1, II,
    // `atelier/reference/sources/code-de-la-securite-sociale/articles-20261011.md` l. 296), et des taux de chaque paie en
    // dependent (onze et cinquante salaries). Elle ne bloque rien : un effectif inconnu compte sous le seuil
    // (`EffectifsParAnnee::atteint`) ; la dire fait franchir le seuil quand il l'est.
    // Une compagnie plus ancienne dit l'effectif de chaque annee qui manque (`EffectifsParAnnee::a_dire`), tel que l'Urssaf l'a
    // calcule (L. 130-1, I) : celle qui arrive d'un autre logiciel n'a pas ses comptes rendus de nature 118.
    let effectif = ctx.effectif()?;
    let jour = jour_de_la_premiere_paie(ctx, &effectif);
    let an = jour.annee();
    let avant = an.precedente()?;
    // Chaque ligne qui demande l'effectif dit ses annees (`annees_d_effectif`) : chacune a sa case, que la route
    // `effectif` ecrit, et ce que les paies reprises en donnent s'y propose (`route`). Ce que l'Urssaf a renvoye et ce que la
    // compagnie a dit ne se demandent pas : ils ne se proposent pas.
    if !effectif.a_dire(an).is_empty() && effectif.premiere_embauche.is_none() {
        let (libelle, _) = champ(CaseEntreprise::PremiereEmbauche)?;
        let annees = effectif.a_dire(an).iter().map(socle::mois::Annee::to_string).collect::<Vec<_>>().join(", ");
        let mut l = manque_de_la_case(CaseEntreprise::PremiereEmbauche, libelle, "", format!("L'effectif de {} n'est pas connu.", annees))?;
        (l.bloque, l.utile, l.sinon) = (None, Some(EFFECTIF_UTILE.to_string()), Some(EFFECTIF_SINON.to_string()));
        l.annees_d_effectif = effectif.a_dire(an);
        out.push(l);
    } else if let Some(manquent) = annees_d_avant_a_dire(&effectif, an) {
        let annees = manquent.iter().map(socle::mois::Annee::to_string).collect::<Vec<_>>().join(", ");
        let mut l = Manque::utile(
            "effectif".to_string(),
            format!("L'effectif de {}", annees),
            EFFECTIF_UTILE.to_string(),
            EFFECTIF_SINON,
            CaseARemplir::page(OuRemplir::Entreprise),
            "Ces années sont d'avant PuppetPaie : leur effectif se dit tel que l'Urssaf l'a calculé (l'effectif annuel moyen de l'année, sur le compte rendu « Effectifs » de nature 118 reçu au début de l'année suivante). Le compte rendu 118 de l'Urssaf le remplace à son arrivée.".to_string(),
        );
        l.annees_d_effectif = manquent;
        out.push(l);
    }
    // LE CSE, la ou la convention en fait dependre une contribution (`par_representation` : le FNAS de la CCNEAC,
    // article III.3.1) et seulement quand l'effectif de la paie compte au moins onze salaries : en dessous, la question
    // ne se pose pas (III.3.1.b, `droit::bareme::representation_du_personnel`). Il ne se lit qu'avec la cle de l'effectif
    // (`droit::contexte::EffectifsParAnnee::cse`). Un bareme qui ne se lit pas se dit plus bas, ce qui lui manque.
    let bareme = ctx.bareme(&jour);
    let cle = droit::fiche::CasePieceEntreprise::RepresentationPersonnel;
    // C'est l'effectif de la paie (celui de l'annee d'avant, L. 130-1, I) qui decide (III.3.1.a et b) : inconnu, c'est
    // lui que la contribution demande, pas le CSE.
    match bareme {
        Ok(b) if par_representation(&b) => {
            let cse = effectif.cse(an);
            let dit = cse.as_ref().is_some_and(|k| ent.cse.ouvrir(k).representation_personnel.est_dite());
            match effectif.valeur(an) {
                Some(e) if e >= socle::grandeurs::Effectif::personnes(11) && cse.is_some() && !dit => {
                    let (libelle, aide) = champ(cle)?;
                    out.push(manque_de_la_case(cle, libelle, "la contribution au FNAS de chaque paie", aide)?);
                }
                // Sans la cle, l'effectif d'une des cinq annees d'avant manque : `a_dire` l'a demande plus haut.
                Some(_) => {}
                None => {
                    let mut l = Manque::bloquante(
                        "effectif",
                        format!("L'effectif de {}", avant),
                        "la contribution au FNAS de chaque paie",
                        CaseARemplir::page(OuRemplir::Entreprise),
                        format!("La CCNEAC fixe la contribution au FNAS par l'effectif (article III.3.1) : celui de {} tel que l'Urssaf l'a calculé (compte rendu « Effectifs » de nature 118).", avant),
                    );
                    l.annees_d_effectif = vec![avant];
                    out.push(l);
                }
            }
        }
        Ok(_) => {}
        // L'effectif qui manque est demande plus haut.
        Err(e) => match e.classe {
            Some(Classe::TauxAtmpAbsent) => out.push(manque_de_la_case(CaseEntreprise::TauxAtmp, format!("Le taux AT/MP {}", an), "toute paie", e.phrase)?),
            Some(Classe::EffectifAbsent) => {}
            _ => out.push(Manque::bloquante("bareme", format!("Le barème {}", an), "toute paie", CaseARemplir::page(OuRemplir::Entreprise), e.phrase)),
        },
    }
    // LE TAUX AT/MP DES ANNEES D'AVANT dont une paie reprise ne se compare pas sans lui (son bulletin ne l'imprime pas :
    // `engagement::ecarts::annees_du_taux_atmp_a_dire`). La fiche Employeur le porte, une ligne par annee, datee de
    // l'effet de sa notification (`droit::bareme::taux_atmp_de_l_annee`). Rien ne se refuse sans lui : la paie reprise
    // ne se compare pas, et se compare quand il est dit.
    let annees_atmp = engagement::ecarts::annees_du_taux_atmp_a_dire(ctx, an)?;
    if !annees_atmp.is_empty() {
        let dites = annees_atmp.iter().map(socle::mois::Annee::to_string).collect::<Vec<_>>().join(", ");
        let l = manque_de_la_case(
            CaseEntreprise::TauxAtmp,
            format!("Le taux AT/MP de {}", dites),
            "",
            format!("Des paies reprises de {} n'impriment pas leur taux AT/MP. Celui de chaque année est sur la notification de la CARSAT de cette année-là (compte AT/MP sur net-entreprises) : inscrivez-le avec la date d'effet de la notification.", dites),
        )?;
        // LA CASE S'OUVRE A LA DATE D'EFFET DE LA PREMIERE ANNEE DEMANDEE : le taux d'une annee est la ligne dont la date
        // d'effet est dans cette annee (`droit::bareme::taux_atmp_de_l_annee`), et celle d'une annee passee se lit a son
        // dernier jour (`Contexte::taux_atmp_de`) ; le 1er janvier la fait valoir toute l'annee. L'annee dite, la ligne
        // demande la suivante.
        let depart = annees_atmp.iter().next().map(|a| droit::fiche::TauxAtmp { depuis: Some(a.premier_jour()), ..droit::fiche::TauxAtmp::default() });
        out.push(Manque {
            cle: format!("taux_atmp.{}", dites),
            depart: depart.as_ref().and_then(droit::fiche::ValeurDeCase::de),
            bloque: None,
            utile: Some("comparer ces paies reprises à ce que PuppetPaie calcule".to_string()),
            sinon: Some("elles ne se comparent pas".to_string()),
            ..l
        });
    }
    // La sante d'un permanent suspendu sans indemnisation tout un mois : hors de la 3090, aucun texte ne la dit, et le mois
    // refuse tant que la fiche ne repond pas (`calcul::sante_de_la_suspension`). Elle ne se demande que si une suspension
    // non remuneree est saisie : un champ n'apparait que parce qu'un fait l'exige.
    let dite = |cle: &droit::natures::AuMois| ent.permanent.ouvrir(cle).sante_suspension_non_indemnisee.est_dite();
    if ent.idcc.dite() != Some(&droit::fiche::IDCC_3090) && une_suspension_non_remuneree(ctx)?.is_some_and(|cle| !dite(&cle)) {
        let cle = droit::bareme::SANTE_SUSPENSION;
        let (libelle, aide) = champ(cle)?;
        out.push(manque_de_la_case(cle, libelle, "le mois d'un permanent suspendu sans indemnisation tout le mois", aide)?);
    }
    // LA TVA ET LA TAXE SUR LES SALAIRES : chaque DSN mensuelle declare la base de chaque salarie au taux normal quand la
    // compagnie la doit (S21.G00.79 de type 91), celle de decembre si elle la doit (bloc S21.G00.44) ; sans reponse, la DSN
    // d'un mois qui a des paies ne se fait pas (`taxe_sur_les_salaires::regime_taxe_sur_les_salaires`).
    if let documents::taxe_sur_les_salaires::Decision::ADire(m) = documents::taxe_sur_les_salaires::regime_taxe_sur_les_salaires(ent, None).decision {
        let cle = documents::taxe_sur_les_salaires::CHAMP_TAXE_SUR_LES_SALAIRES;
        let (libelle, _) = champ(cle)?;
        out.push(manque_de_la_case(cle, libelle, "la DSN du mois", m)?);
    }
    // LES CONTRATS DES PERMANENTS : c'est tout ce que la compagnie a a saisir des organismes (le reste, les textes le
    // donnent : `droit::organismes`). Sans eux, le mois d'un permanent se refuse (`dsn::affiliations`).
    // Le mois que « Pour demarrer » prepare : celui du jour.
    let mois = ctx.aujourdhui.mois_civil();
    let permanents = de_cote(engagement::permanents::Permanents::de(ctx, &socle::date::Periode::du_mois(mois)))?;
    if permanents.is_some_and(|p| p.ouverts()) && mur::organismes(ctx)?.par_nature.permanent.references.is_empty() {
        out.push(Manque::bloquante(
            "organismes_permanents",
            "Les contrats de prévoyance et de santé des permanents".into(),
            "le mois d'un salarié au mois",
            CaseARemplir::page(OuRemplir::Organismes),
            "La compagnie emploie des salariés au mois : leurs contrats de prévoyance et de santé se disent avec ceux des intermittents. La référence du contrat se lit sur le certificat d'adhésion de l'assureur.".into(),
        // Aucune piece : la DSN dit la reference d'une adhesion, pas ce qu'elle couvre (S21.G00.15) ; l'import ne la
        // pose sur un contrat que par inference, quand elle est seule ou que son libelle nomme son role
        // (`routes::importation::parametrage::poser_organismes`).
        ));
    }
    // LES CONGES PAYES ACQUIS AVANT PUPPETPAIE : un permanent dont le contrat commence avant le premier mois ou PuppetPaie
    // le paie a acquis des jours ailleurs (L3141-3 du code du travail, `atelier/reference/sources/code-du-travail/
    // articles-20260919.md`) ; un solde ne se devine pas (regle 1). Sa fiche les dit (`conges_reprise`, que
    // `engagement::conges::reprise_conges` lit). Rien ne se refuse sans eux : la ligne dit ce qui se passe sinon (`sinon`),
    // et non ce qu'elle bloque. C'est ici seulement que la question se pose, contrat repris d'un import compris.
    for (salarie, nom, depuis) in conges_a_reprendre(ctx)? {
        out.push(conges_a_dire(&salarie, &nom, depuis));
    }
    out.extend(abattements_a_dire(ctx)?);
    Ok(out)
}

/// L'ABATTEMENT QUE LES BULLETINS DE L'ANCIEN LOGICIEL IMPRIMENT (`importe::PaieVersee::abattement`) : la deduction
/// forfaitaire specifique est un choix de la compagnie, salarie par salarie, que la fiche porte par la profession
/// (Léandre, 23/11/2026 : « on fait l'abattement qu'on veut » ; arrete du 4 septembre 2025, art. 9, I). L'import n'en
/// ecrit rien ; ce que les bulletins faisaient se garde, propose (Léandre, 24/11/2026 : « on garde au max les choix
/// qu'avait faits la compagnie avant »). Tant que la compagnie n'exerce pas l'option (fiche Employeur), une ligne la
/// demande, qui dit le fait : la profession d'un salarie ne s'ouvre pas sans elle (`si_entreprise` de
/// `champs-base.json`). Le fondement de l'option (accord collectif, du CSE, de chaque salarie) ne s'imprime sur aucun
/// bulletin : il ne se propose pas ; vide, aucune paie n'est abattue. L'option posee, la ligne de chaque salarie dont la
/// fiche ne dit pas la profession, et dont un bulletin repris imprime un abattement non nul, la propose (le plus
/// recent), a valider ou a corriger. La profession dont le taux de l'annee de ce bulletin est celui-la
/// (`DfsDuBareme::professions_au_taux`, art. 9, II et III) se propose quand elle est seule ; un taux que plusieurs
/// professions partagent ne choisit rien, et la phrase les nomme. L'accord du salarie ne s'imprime pas non plus. Rien ne
/// se refuse sans elles.
fn abattements_a_dire(ctx: &Contexte) -> R<Vec<Manque>> {
    // Un engagement repris qui ne se lit pas ne propose rien ; les autres proposent le leur.
    let Some(stock) = de_cote(engagement::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues))? else { return Ok(Vec::new()) };
    let Some(objets) = de_cote(stock.objets())? else { return Ok(Vec::new()) };
    let mut importes = Vec::new();
    for o in objets {
        if let Some(i) = engagement::importe::Importe::de(o) {
            importes.push(i);
        }
    }
    // Le dernier abattement non nul qu'un bulletin repris imprime, pour chaque salarie actif.
    let imprimes: Vec<_> = ctx
        .salaries
        .iter()
        .filter(|(_, s)| !s.archivee())
        .filter_map(|(cle, s)| {
            importes
                .iter()
                .filter(|i| i.objet().carte().salarie.as_ref() == Some(cle))
                .flat_map(|i| i.paies().iter())
                .filter_map(|(m, p)| p.abattement.filter(|t| *t > socle::grandeurs::Taux::ZERO).map(|t| (*m, t)))
                .max_by_key(|(m, _)| *m)
                .map(|(m, t)| (cle, s, m, t))
        })
        .collect();
    if imprimes.is_empty() {
        return Ok(Vec::new());
    }
    if ctx.entreprise.deduction_forfaitaire_option.code().is_none() {
        let cle = CaseEntreprise::DeductionForfaitaireOption;
        let (libelle, _) = champ(cle)?;
        let noms: Vec<String> = imprimes.iter().map(|(c, s, _, _)| match s.nomme() {
            Some(n) => n.to_string(),
            None => c.to_string(),
        }).collect();
        let l = Manque::utile(
            CaseDeFiche::from(cle).nom().to_string(),
            libelle,
            "l'abattement des paies, tel que l'ancien logiciel le faisait".into(),
            "les paies se calculent sans abattement",
            CaseARemplir::de_l_entreprise(cle),
            format!(
                "Vos bulletins importés appliquent la déduction forfaitaire spécifique ({}) : dites si la compagnie l'applique, et sur quel accord ; les bulletins ne le disent pas. Laissée vide, aucune paie n'est abattue.",
                noms.join(", ")
            ),
        );
        return Ok(vec![l]);
    }
    let mut out = Vec::new();
    for (cle, s, mois, taux) in imprimes.into_iter().filter(|(_, s, _, _)| !s.deduction_forfaitaire.est_dite()) {
        let nom = match s.nomme() {
            Some(n) => n,
            None => cle.to_string(),
        };
        let an = mois.annee();
        let debut = format!("Un bulletin de l'ancien logiciel ({}) imprime un abattement de {} %", mois.libelle(socle::mois::Graphie::Accentuee), socle::texte::virgule(taux));
        // La surcouche de la compagnie qui ne se lit pas ne ferme pas la liste : la ligne qui la lirait ne se pose pas (le
        // calcul de chaque paie la dit). Le socle livre qui ne se lit pas est une panne du logiciel : elle remonte.
        if de_cote(ctx.surcouche_de(an))?.is_none() {
            continue;
        }
        let professions = match ctx.socle_au(&mois.premier_jour())? {
            Ok(pile) => pile.deduction_forfaitaire.as_ref().map(|d| d.professions_au_taux(taux).into_iter().map(|(p, f)| (p, f.libelle.to_lowercase())).collect::<Vec<_>>()),
            Err(_) => None,
        };
        let (propose, trouver) = match professions.as_deref() {
            None => (None, format!("{} ; le logiciel n'a pas la déduction forfaitaire spécifique de {} : dites la profession du salarié, si la compagnie l'abat.", debut, an)),
            Some([]) => (None, format!("{} : aucune profession n'a ce taux en {} ; dites la sienne, si la compagnie l'abat.", debut, an)),
            Some([(p, libelle)]) => (Some(ValeurProposee::DejaDite(p.to_string())), format!("{} : en {}, c'est le taux de la profession « {} ». Validez-la ou corrigez-la.", debut, an, libelle)),
            Some(plusieurs) => (
                None,
                format!(
                    "{} : en {}, c'est le taux de plusieurs professions ({}) ; choisissez la sienne.",
                    debut,
                    an,
                    plusieurs.iter().map(|(_, l)| l.as_str()).collect::<Vec<_>>().join(", ")
                ),
            ),
        };
        let mut l = Manque::utile(
            format!("deduction_forfaitaire.{}", cle),
            "Déduction forfaitaire spécifique".into(),
            "l'abattement de ses paies, tel que l'ancien logiciel le faisait".into(),
            "ses paies se calculent sans abattement",
            CaseARemplir::du_salarie(&cle, &nom, droit::fiche::CaseSalarie::DeductionForfaitaire),
            trouver,
        );
        l.qui = Some(nom.to_string());
        l.propose = propose;
        out.push(l);
    }
    Ok(out)
}

/// Les annees d'avant PuppetPaie dont l'effectif manque (`EffectifsParAnnee::a_dire`) quand la premiere embauche est dite, et
/// qu'elle ne remplace donc pas ; aucune sinon.
fn annees_d_avant_a_dire(effectif: &droit::contexte::EffectifsParAnnee, an: socle::mois::Annee) -> Option<Vec<socle::mois::Annee>> {
    let manquent = effectif.a_dire(an);
    (!manquent.is_empty() && effectif.premiere_embauche.is_some()).then_some(manquent)
}

/// LE JOUR DONT « POUR DEMARRER » LIT LE BAREME : celui de la premiere paie qui viendra. Une compagnie dont la premiere
/// embauche est dans une annee qui n'a pas commence ne paie rien avant elle : c'est le bareme de cette annee-la, son taux
/// AT/MP compris, que sa premiere paie demandera, pas celui du jour ou elle regarde.
fn jour_de_la_premiere_paie(ctx: &Contexte, effectif: &droit::contexte::EffectifsParAnnee) -> Jour {
    match effectif.premiere_embauche {
        Some(a) if a > ctx.aujourdhui.annee() => a.premier_jour(),
        _ => ctx.aujourdhui,
    }
}

/// Le bareme fait-il dependre une contribution de la representation du personnel (`par_representation` : le FNAS de la
/// CCNEAC, article III.3.1) ?
fn par_representation(b: &droit::forme_bareme::Pile) -> bool {
    b.contributions_conventionnelles.iter().flatten().any(|c| c.par_representation.as_ref().is_some_and(|p| !p.is_empty()))
}

/// L'EFFECTIF QUE « POUR DEMARRER » DEMANDE (sa ligne `effectif`, `manques`) : celui des annees d'avant PuppetPaie qui
/// manquent (`annees_d_avant_a_dire`), ou celui de l'annee d'avant que la contribution au FNAS lit quand il n'est pas
/// connu.
pub fn effectif_a_dire(ctx: &Contexte) -> R<bool> {
    let effectif = ctx.effectif()?;
    let jour = jour_de_la_premiere_paie(ctx, &effectif);
    let an = jour.annee();
    if annees_d_avant_a_dire(&effectif, an).is_some() {
        return Ok(true);
    }
    Ok(match ctx.bareme(&jour) {
        Ok(b) => par_representation(&b) && effectif.valeur(an).is_none(),
        // Un bareme qui ne se lit pas a sa propre ligne (`bareme`, `manques`) : ce n'est pas l'effectif qu'elle demande.
        Err(_) => false,
    })
}

/// LA LIGNE QUI DEMANDE LES CONGES ACQUIS AVANT PUPPETPAIE d'un salarie au mois (`salarie`, `nom` tel que l'ecran le dit),
/// paye ici depuis `depuis` : la case `conges_reprise` de sa fiche, ou elle mene. « Pour démarrer » la dit, et la carte
/// d'un contrat commence avant le logiciel la montre avant sa validation (`routes::mois`).
pub fn conges_a_dire(salarie: &droit::contexte::IdSalarie, nom: &str, depuis: Jour) -> Manque {
    let le = depuis.jj_mm_aaaa();
    let mut l = Manque::utile(
        format!("conges_reprise.{}", salarie),
        format!("Ses congés payés acquis avant le {}", le),
        "le compteur de ses congés payés".into(),
        "il part de zéro",
        CaseARemplir::du_salarie(salarie, nom, droit::fiche::CasePieceSalarie::CongesReprise),
        format!("Son contrat a commencé avant que PuppetPaie le paie : recopiez de son dernier bulletin de votre ancien logiciel les jours acquis et pris, avec le {} pour date de reprise.", le),
    );
    l.qui = Some(nom.to_string());
    l
}

/// La reprise des conges de ce salarie est-elle deja dite sur sa fiche (`conges_reprise.date`) ?
pub fn conges_repris(ctx: &Contexte, au_mois: &droit::natures::AuMois, salarie: &droit::contexte::IdSalarie) -> bool {
    ctx.salaries.get(salarie).and_then(|f| f.permanent.ouvrir(au_mois).conges_reprise.dite()).is_some_and(|c| c.date.est_dite())
}

/// Les permanents dont un contrat commence avant le premier mois ou PuppetPaie le paie, et dont la fiche ne dit pas les
/// conges a la reprise (`conges_reprise.date`) : `(salarie, nom, premier jour paye ici)`. Le premier mois paye ici est
/// celui du fichier de l'engagement ; un contrat repris d'un ancien logiciel qui continue ici y est des le premier mois
/// neuf (`engagement::importe`), valide ou non. Un intermittent n'en est pas (ses conges sont ceux des Conges
/// Spectacles) ; un contrat ne d'ici n'a rien d'avant.
fn conges_a_reprendre(ctx: &Contexte) -> R<Vec<(droit::contexte::IdSalarie, String, Jour)>> {
    // (cle des cases d'un salarie au mois, salarie, debut du contrat, premier jour paye ici)
    let mut contrats: Vec<(droit::natures::AuMois, droit::contexte::IdSalarie, Jour, Jour)> = Vec::new();
    let mut vus: Vec<droit::contexte::IdSalarie> = Vec::new();
    // Les engagements valides et actifs, chacun dans le mois de son fichier (`engagement::stock::Stock::objets`) : un
    // brouillon n'engage rien, un contrat repris qui continue ici si.
    let Some(stock) = de_cote(engagement::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues))? else { return Ok(Vec::new()) };
    let Some(objets) = de_cote(stock.objets())? else { return Ok(Vec::new()) };
    for o in objets {
        if !(o.est_valide() || o.est_importe()) || o.est_non_actif() || o.importe_seul() {
            continue;
        }
        let e = o.carte();
        let Some(salarie) = e.salarie.clone() else { continue };
        let (Some(debut), Some(nature)) = (e.debut, e.nature) else { continue };
        let Some(au) = nature.proprietes()?.au_mois().filter(|_| !vus.contains(&salarie)) else {
            continue;
        };
        vus.push(salarie.clone());
        if stock.commence_avant_le_logiciel(debut, o.premier_mois()) {
            contrats.push((au, salarie, debut, o.premier_mois().premier_jour()));
        }
    }
    let mut out = Vec::new();
    for (au, salarie, debut, premier) in contrats {
        if debut >= premier || conges_repris(ctx, &au, &salarie) {
            continue;
        }
        let nom = match ctx.salaries.get(&salarie).map(|f| documents::tableaux_export::qui_souple(f)).filter(|n| !n.is_empty()) {
            Some(n) => n,
            None => salarie.to_string(),
        };
        out.push((salarie, nom, premier));
    }
    Ok(out)
}

/// CE QUE LE MOTEUR A INSCRIT DE LUI-MEME, et qui se dit avec ce qui manque : le taux AT/MP de l'annee, quand il vient de
/// la notification de la CARSAT recue avec les retours (`routes::atmp::recue`, avec sa date) ou du taux collectif
/// de l'arrete pour un risque « TC » (`routes::atmp::inscrire_l_arrete`), d'apres sa `provenance`. Le libelle est celui de
/// l'arrete de l'annee (`droit::bareme::risques_atmp`, `atelier/reference/sources/tarification-atmp/`).
pub fn poses(ctx: &Contexte) -> R<Vec<Pose>> {
    let an = jour_de_la_premiere_paie(ctx, &ctx.effectif()?).annee();
    // Sans taux AT/MP de l'annee, le moteur n'en a pose aucun : son manque a sa ligne (`manques`, le bareme de l'annee),
    // et ne ferme pas la liste. Le socle livre qui ne se lit pas remonte.
    let t = match ctx.taux_atmp_de(an) {
        None => return Ok(Vec::new()),
        Some(Err(e)) if e.classe == Some(Classe::TauxAtmpAbsent) => return Ok(Vec::new()),
        Some(t) => t?,
    };
    Ok(pose_atmp(an, t)?.into_iter().collect())
}

/// Le taux AT/MP `t` de l'annee `an`, s'il est pose par le moteur (sa `provenance`).
fn pose_atmp(an: socle::mois::Annee, t: droit::fiche::TauxAtmp) -> R<Option<Pose>> {
    let d_ou = match (&t.notification, t.provenance) {
        (Some(n), Some(droit::fiche::ProvenanceAtmp::Notification)) => format!(
            "Ceux de la notification de la CARSAT du {}, en vigueur depuis le {} : le logiciel les a lus dans les retours de la DSN.",
            // Sans jour de calcul, celui de la notification.
            match &n.calcul {
                Some(c) => c,
                None => n.le.exigee("taux_atmp.notification.le")?,
            }
            .jj_mm_aaaa(),
            n.effet.exigee("taux_atmp.notification.effet")?.jj_mm_aaaa()
        ),
        (_, Some(droit::fiche::ProvenanceAtmp::Arrete)) => format!(
            "Le taux collectif de l'arrêté de {} pour ce risque « TC », le même pour toutes les compagnies qui y sont classées (code de la sécurité sociale, art. D. 242-6-14) : le logiciel l'a inscrit. Si votre notification AT/MP (compte AT/MP sur net-entreprises) en dit un autre, inscrivez-le.",
            t.depuis.exigee("taux_atmp.depuis")?.annee()
        ),
        // Un taux que la compagnie a inscrit elle-meme : le moteur n'a rien pose.
        _ => return Ok(None),
    };
    let risque = match &t.code_risque {
        Some(code) => droit::contexte::socle_livre_au(&an.premier_jour())?.ok().and_then(|s| droit::bareme::risques_de(&s).into_iter().find(|r| r.code == *code)),
        None => None,
    };
    let nom = match (&risque, &t.code_risque) {
        (Some(droit::bareme::RisqueAtmp { code_arrete: Some(c), .. }), _) => c.a_l_arrete(),
        (Some(r), _) => r.code.to_string(),
        (None, code) => code.exigee("taux_atmp.code_risque")?.to_string(),
    };
    let taux: String = t.valeur.iter().map(|v| format!(", taux {}", socle::texte::pourcent(*v))).collect();
    let de: String = risque.iter().map(|r| format!("« {} » ", r.libelle)).collect();
    Ok(Some(Pose {
        cle: "taux_atmp".into(),
        libelle: format!("Accidents du travail : code risque {}{} en {}", nom, taux, an),
        texte: format!("{}{}", de, d_ou),
        remplir: CaseARemplir::de_l_entreprise(CaseEntreprise::TauxAtmp),
    }))
}

/// LA NATURE D'UN CONTRAT DE PERMANENT REPRIS, A DIRE (`routes::importation::nature`) : un bulletin ne dit pas si c'est un
/// CDI ou un CDD ; la DSN deposee la declare (S21.G00.40.007), et l'import qui la reprend la dit de lui-meme
/// (`nature::dire_depuis_les_dsn`), pour le salarie qu'elle atteint : celui dont la fiche a un NIR. Ces lignes ne se
/// disent que dans ce qu'une DSN pourrait donner (`route`) ; la nature reste a dire a sa place, et un salarie sans NIR
/// n'y est pas.
fn natures_par_une_dsn(ctx: &Contexte, salaries: &[droit::contexte::IdSalarie]) -> Vec<Manque> {
    let mut out = Vec::new();
    for cle in salaries {
        let Some(s) = ctx.salaries.get(cle).filter(|s| !s.archivee() && s.nir.dite().is_some()) else { continue };
        let nom = match s.nomme() {
            Some(n) => n,
            None => cle.to_string(),
        };
        let mut l = Manque::bloquante(
            &format!("nature.{}", cle),
            "Nature du contrat (CDI ou CDD)".into(),
            "la DSN et les documents de fin de contrat",
            CaseARemplir::page(OuRemplir::Import),
            "Un bulletin ne dit pas si le contrat est un CDI ou un CDD ; la DSN déposée le déclare.".into(),
        )
        .portee_par(PieceQuiLaPorte::Dsn);
        l.qui = Some(nom);
        out.push(l);
    }
    out
}

/// `pour-demarrer`. `proposes` : les propositions qui ne se tirent pas des fiches (les acces aux organismes, que le
/// moteur lit dans le coffre), a la suite ; `pose` : ce qui se dit en information a leur place, apres ce que le moteur a
/// pose. Une case est EXIGEE POUR un geste (sans elle, il ne se fait pas : `bloque`) ou UTILE POUR un geste (sans elle,
/// il se fait autrement : `utile`, `sinon`) ; chaque ligne le dit (`pour`), et sa phrase entiere dit aussi ou elle vit
/// et de qui (`phrase`). Le refus reste a l'acte (`champs::refus_des_manques`).
///
/// CE QU'UNE DSN DONNERAIT SE DIT A PART (`dsn`) quand l'import a repris des pieces sans aucune DSN (`repris`) : chaque
/// ligne qu'une DSN deposee porte (`Manque::piece`) y passe, sous la phrase qui dit de l'ajouter au dossier et de
/// relancer l'import ; `manques` ne garde que ce qui se saisit. Sans import, avec une DSN reprise, ou quand ce que l'import
/// a repris ne se lit pas (`repris` vide), tout se saisit.
/// Le titre compte toutes les cases exigees, ou qu'elles soient rangees. `_rien_n_attend` : aucune valeur des fiches
/// n'attend d'etre saisie de nouveau ; sans elle, une case illisible s'y lirait vide et se dirait a remplir.
pub fn route(ctx: &Contexte, proposes: Vec<Manque>, pose: Option<Pose>, repris: Option<CeQueLImportARepris>, _rien_n_attend: droit::contexte::RienNAttend) -> R<PourDemarrer> {
    let mut lignes = manques(ctx)?;
    lignes.extend(proposes);
    if let Some(CeQueLImportARepris::SansDsn { annees, natures_a_dire }) = &repris {
        // Le taux AT/MP de l'annee : une DSN ne declare que celui de sa propre annee (`routes::importation::parametrage::
        // poser_atmp`). Il ne se range sous la DSN que si une DSN de cette annee peut exister : l'import en a repris
        // une paie. Une compagnie qui change de logiciel en janvier n'a que des DSN de l'annee d'avant.
        let an = ctx.aujourdhui.annee();
        let atmp = Some(CaseDeFiche::from(CaseEntreprise::TauxAtmp));
        for l in lignes.iter_mut().filter(|l| l.remplir.ou == OuRemplir::Entreprise && l.remplir.case == atmp &&!annees.contains(&an)) {
            l.piece = Some(PieceQuiLaPorte::Aucune);
        }
        lignes.extend(natures_par_une_dsn(ctx, natures_a_dire));
    }
    // L'EFFECTIF QUE LES PAIES REPRISES DONNENT (`engagement::effectif_repris`), calcule une fois pour les annees que les
    // lignes demandent, et rendu a chacune pour les siennes ; avec lui, la date de la premiere embauche que les pieces
    // reprises disent, proposee dans sa case (la compagnie la valide ou la corrige : rien ne s'ecrit sans son geste).
    let mut demandees: Vec<socle::mois::Annee> = lignes.iter().flat_map(|l| l.annees_d_effectif.iter().copied()).collect();
    demandees.sort();
    demandees.dedup();
    let premiere_embauche = Some(CaseDeFiche::from(CaseEntreprise::PremiereEmbauche));
    // D'ou vient la date proposee pour la premiere embauche : la ligne de sa case le dit, a la page comme en ligne de commande.
    let mut d_ou_l_embauche: Option<String> = None;
    // Des paies reprises qui ne se lisent pas ne proposent rien : la ligne demande l'effectif sans proposition.
    let des_paies_reprises = match demandees.is_empty() {
        true => None,
        false => de_cote(engagement::effectif_repris::effectifs_repris(ctx, &demandees))?,
    };
    if let Some((repris, embauche)) = des_paies_reprises {
        d_ou_l_embauche = embauche.as_ref().map(|e| e.d_ou.clone());
        for l in lignes.iter_mut() {
            l.effectifs = repris.iter().filter(|e| l.annees_d_effectif.contains(&e.annee)).cloned().collect();
            if l.remplir.ou == OuRemplir::Entreprise && l.remplir.case == premiere_embauche {
                l.propose = embauche.as_ref().map(|e| ValeurProposee::Jour(e.jour));
                // Sans date de premiere embauche et sans aucune paie reprise de ces annees, la date suffit : l'effectif
                // ne se demande que pour les annees depuis l'embauche, que la ligne de l'effectif dira une fois la date
                // ecrite.
                if !l.effectifs.iter().any(|e| e.paies_reprises) {
                    l.effectifs.clear();
                }
            }
        }
    }
    for l in lignes.iter_mut() {
        let pour = match (&l.bloque, &l.utile, &l.sinon) {
            (Some(b), _, _) => format!("case exigée pour {}", b),
            (None, Some(u), Some(s)) => format!("utile pour {} ; sinon, {}", u, s),
            _ => return Err(socle::refus!("La ligne « {} » de « Pour démarrer » ne dit ni ce qu'elle bloque ni ce qu'elle sert : le signaler au développeur.", l.libelle)),
        };
        // Une valeur que le moteur propose (`propose`) se dit dans la phrase : la ligne de commande la lit comme l'ecran.
        let de_l_embauche = match (&l.propose, &d_ou_l_embauche) {
            (Some(p), Some(d)) if l.remplir.ou == OuRemplir::Entreprise && l.remplir.case == premiere_embauche =>p.dite().map(|p| format!(" Proposé : « {} », {}. Validez-la ou corrigez-la.", p, d)),
            _ => None,
        };
        let propose: String = match &de_l_embauche {
            Some(p) => p.clone(),
            None => l.propose.iter().filter_map(ValeurProposee::dite).map(|p| format!(" Proposé : « {} ».", p)).collect(),
        };
        // L'effectif que les paies reprises donnent, annee par annee, ou ce qui manque pour le calculer ; ce que la
        // compagnie valide avec ces valeurs (`EffectifRepris::reserves`, le meme d'une annee a l'autre) se dit une fois.
        let effectifs: String = l.effectifs.iter().map(|e| format!(" {}", e.phrase)).collect();
        let mut reserves: Vec<&'static str> = Vec::new();
        for r in l.effectifs.iter().flat_map(|e| e.reserves.iter().copied()) {
            if !reserves.contains(&r) {
                reserves.push(r);
            }
        }
        let reserves: String = reserves.iter().map(|r| format!(" {}", r)).collect();
        l.phrase = Some(format!("{} › {} : {}.{}{}{}", l.endroit(), l.libelle, pour, propose, effectifs, reserves));
        let mut c = pour.chars();
        let initiale: String = c.next().into_iter().flat_map(char::to_uppercase).collect();
        // La page montre `pour` sous la ligne : la provenance de la date proposee et ce que valident les effectifs
        // proposes s'y lisent.
        l.pour = Some(match de_l_embauche {
            Some(d) => format!("{}{}.{}{}", initiale, c.as_str(), d, reserves),
            None => format!("{}{}.{}", initiale, c.as_str(), reserves),
        });
    }
    let (par_une_dsn, mut lignes): (Vec<Manque>, Vec<Manque>) = match repris {
        Some(CeQueLImportARepris::SansDsn { .. }) => lignes.into_iter().partition(|l| l.piece == Some(PieceQuiLaPorte::Dsn)),
        Some(CeQueLImportARepris::Rien | CeQueLImportARepris::AvecDsn) | None => (Vec::new(), lignes),
    };
    // La piece ne se dit que dans ce qu'une DSN pourrait donner.
    for l in lignes.iter_mut() {
        l.piece = None;
    }
    let dsn = (!par_une_dsn.is_empty()).then(|| ParUneDsn { phrase: AJOUTEZ_UNE_DSN.to_string(), manques: par_une_dsn });
    let n = lignes.iter().chain(dsn.iter().flat_map(|d| &d.manques)).filter(|l| l.bloque.is_some()).count();
    let (titre, note) = match (n, lignes.is_empty()) {
        (0, true) if dsn.is_some() => ("Pour démarrer : une DSN pourrait donner ce qui manque".to_string(), ""),
        (0, true) => ("Pour démarrer : rien à remplir".to_string(), ""),
        (0, false) => ("Pour démarrer : tout ce qui est exigé est rempli".to_string(), "Ce qui suit est utile : sans ces cases, les gestes se font autrement."),
        (n, _) => (
            format!("Pour démarrer : {} à remplir d'avance", if n == 1 { "une case exigée".to_string() } else { format!("{} cases exigées", n) }),
            "Une case exigée bloque son geste tant qu'elle est vide ; ce qui est rempli d'avance ne se demandera plus au moment de l'acte.",
        ),
    };
    let phrase = if note.is_empty() { format!("{}.", titre) } else { format!("{}. {}", titre, note) };
    let phrase = match &dsn {
        Some(d) => format!("{} {}", phrase, d.phrase),
        None => phrase,
    };
    let titre = if lignes.is_empty() && dsn.is_none() { String::new() } else { titre };
    let mut poses = poses(ctx)?;
    poses.extend(pose);
    // Chaque ligne en phrase entiere, puis ce qu'une DSN donnerait, puis ce que le moteur a pose de lui-meme : ce que la
    // ligne de commande lit.
    let mut phrases: Vec<String> = lignes.iter().flat_map(|l| l.phrase.clone()).collect();
    if let Some(d) = &dsn {
        phrases.push(d.phrase.clone());
        phrases.extend(d.manques.iter().flat_map(|l| l.phrase.clone()));
    }
    phrases.extend(poses.iter().map(|p| format!("{} : {}", p.libelle, p.texte)));
    Ok(PourDemarrer { phrase, phrases, titre, note: note.to_string(), manques: lignes, dsn, poses })
}

/// Ce qui suit le refus d'un acte quand la compagnie n'a pas fini de demarrer : toute la liste, d'un coup, sans ce que
/// le refus `deja_dit` dit deja (un manque que le refus nomme, ou dont il donne l'explication, ne se redit pas).
pub fn a_la_suite(ctx: &Contexte, deja_dit: &str) -> R<Option<String>> {
    // Les cases d'un meme endroit, pour un meme geste, se disent ensemble : l'endroit ne se redit pas a chaque case.
    let mut groupes: Vec<(String, String, Vec<String>)> = Vec::new();
    for (x, b) in manques(ctx)?
        .iter()
        .filter_map(|x| x.bloque.as_ref().map(|b| (x, b)))
        .filter(|(x, _)| {
            let t = x.trouver.trim();
            t.is_empty() || !deja_dit.contains(t)
        })
        .filter(|(x, _)| !(deja_dit.contains(&x.libelle) && x.qui.as_deref().is_none_or(|q| deja_dit.contains(q))))
    {
        let (pour, ou) = (b.to_string(), x.endroit());
        match groupes.iter_mut().find(|(p, o, _)| *p == pour && *o == ou) {
            Some((_, _, cases)) => cases.push(format!("« {} »", x.libelle)),
            None => groupes.push((pour, ou, vec![format!("« {} »", x.libelle)])),
        }
    }
    if groupes.is_empty() {
        return Ok(None);
    }
    let lignes: Vec<String> = groupes.iter().map(|(pour, ou, cases)| format!("{} pour {}, dans {}", cases.join(", "), pour, ou)).collect();
    Ok(Some(format!(" Il manque aussi {}.", lignes.join(" ; "))))
}
