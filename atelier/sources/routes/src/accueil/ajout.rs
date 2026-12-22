//! AJOUTER UNE COMPAGNIE, A L'ACCUEIL (le « + ») : l'ecran « Ajouter une compagnie » (`compagnie-a-ajouter`), sa liste
//! « D'où vient-elle ? », et ce qu'elle ouvre : neuve ou d'un logiciel precedent, son nom et le geste qui la cree et
//! l'ouvre (`compagnie-ajouter`, par `accueil::ajouter_venant`) ; de son Drive, l'ecran du Drive pose dessous
//! (`drive-compagnies`, `accueil::drive`).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use compagnie::installation::{self as compagnies, IdDeCompagnie, Venue};
use socle::echec::{Classe, R};
use socle::ecran::EtatDEcran;

use super::{ajouter_venant, ChargeDeLAccueil};
use crate::catalogue::{Acte, Affiche, Ecran, Fiche, Place, Route, FORME, MANQUE, OPERATION};
use crate::declaration::{charge, dit};
use crate::ecran::{ApresLeGeste, EcranRendu, LectureDessous};
use crate::enveloppe::{en_json, Charge, Dite, Phrase, Rendu};
use crate::imprevus::GesteDeRoute;
use crate::Encart;

/// Les routes du « + », et leurs fiches.
pub const ROUTES: &[Fiche] = &[
    Fiche {
        route: Route::CompagnieAAjouter,
        geste: "Dire d'où vient la compagnie qu'on ajoute : son nom, ou son Drive.",
        charge: &ChargeAAjouter::CHARGE,
        exemple: r#"{"provenance":"neuve"}"#,
        rend: "apres (poser_l_ecran), phrase, et l'écran : la liste « D'où vient-elle ? » ; neuve ou d'un logiciel précédent, la case du nom et le geste compagnie-ajouter ; de son Drive, dessous : l'écran que rend drive-compagnies",
        refus: &[FORME, OPERATION],
        acte: Acte::Lit,
        phrase: 80,
        ecran: Ecran::Rendu(Place::AccueilAjouter),
    },
    Fiche {
        route: Route::CompagnieAjouter,
        geste: "Ajouter une compagnie : neuve, ou venant d'un logiciel précédent.",
        charge: &ChargeAjouter::CHARGE,
        exemple: r#"{"nom":"Les Tréteaux d'essai","venue":"neuve"}"#,
        rend: "apres (ouvrir), ouvrir (la compagnie, que la fenêtre ouvre), nom, chemin (le --racine de ses routes), phrase ; dans la démo en ligne : une compagnie fictive ajoutée",
        refus: &[MANQUE, OPERATION],
        acte: Acte::Ecrit,
        phrase: 120,
        ecran: Ecran::Geste(Place::AccueilAjouter),
    },
];

charge! {
    /// La charge de `compagnie-ajouter` : son nom, et d'ou elle vient.
    #[derive(Debug)]
    pub struct ChargeAjouter {
        pub nom: socle::forme::TexteDit = dit("Nom de la compagnie", "le nom de la compagnie"),
        pub venue: compagnies::Venue = dit("Venue", "d'où elle vient : venue d'un autre logiciel, elle commence par reprendre son passé"),
    }
}


/// LA COMPAGNIE QUI S'OUVRE, que rendent `compagnie-ajouter` et `compagnie-ouvrir` : son identifiant, que la fenetre
/// ouvre, son nom, et son dossier (le `--racine` de ses routes).
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CompagnieQuiSOuvre {
    pub(crate) phrase: Phrase,
    pub(crate) apres: ApresLeGeste,
    pub(crate) ouvrir: IdDeCompagnie,
    pub(crate) nom: String,
    #[serde(serialize_with = "socle::fichiers::ecrire_chemin")]
    pub chemin: PathBuf,
}

impl Dite for CompagnieQuiSOuvre {
    fn phrase(&self) -> &Phrase {
        &self.phrase
    }
}

/// Une route de ce module, sur l'installation `inst`.
pub(crate) fn route(inst: &Path, nom: Route, charge: &Charge) -> R<Rendu> {
    match nom {
        Route::CompagnieAAjouter => {
            let c: ChargeAAjouter = charge.lire()?;
            en_json(a_ajouter(inst, c.provenance)?)
        }
        Route::CompagnieAjouter => {
            let a: ChargeAjouter = charge.lire()?;
            let c = ajouter_venant(inst, &a.nom, a.venue).map_err(|e| e.reclasser(Classe::Refuse))?;
            let phrase = if c.reelle {
                socle::phrase!("{} est ajoutée.", c.nom)
            } else {
                socle::phrase!("{} est ajoutée, en compagnie fictive : rien n'en part.", c.nom)
            };
            en_json(CompagnieQuiSOuvre { phrase, apres: ApresLeGeste::Ouvrir, ouvrir: c.id, nom: c.nom, chemin: c.racine })
        }
        autre => Err(crate::enveloppe::route_inconnue(autre.nom())),
    }
}

/// D'OU VIENT LA COMPAGNIE QU'ON AJOUTE (« D'où vient-elle ? ») : creee ici, neuve ou d'un logiciel precedent (sa
/// `Venue`, que la compagnie garde), ou reprise de son Drive (`drive`), ou elle a sa venue a elle.
///
/// D'où vient une compagnie qu'on ajoute : neuve, d'un logiciel précédent, de son Drive), la liste de l'écran du « + »
/// de l'accueil, et la charge qui la porte ; l'écran du « + » (`compagnie-a-ajouter`) et ce que ses gestes peuvent
/// offrir ; la compagnie qui s'ouvre après un geste de l'accueil (ajoutée, ou reprise de son Drive), que la fenêtre
/// ouvre ; `ProvenanceChoisie` ; `AAjouter` ; `ChoixDeLaProvenance` ; `CompagnieQuiSOuvre`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Provenance {
    Neuve,
    LogicielPrecedent,
    Drive,
}

impl socle::liste::ListeFermee for Provenance {
    const TOUTES: &'static [Provenance] = &[Provenance::Neuve, Provenance::LogicielPrecedent, Provenance::Drive];

    fn code(&self) -> R<String> {
        socle::liste::code_ecrit(self)
    }

    /// Creee ici, le libelle de sa venue.
    fn libelle(&self) -> R<&'static str> {
        match self.venue() {
            Some(v) => socle::liste::ListeFermee::libelle(&v),
            None => Ok("De mon Drive"),
        }
    }
}

impl Provenance {
    /// La venue d'une compagnie creee ici ; reprise de son Drive, aucune : elle a la sienne.
    fn venue(self) -> Option<Venue> {
        match self {
            Provenance::Neuve => Some(Venue::Neuve),
            Provenance::LogicielPrecedent => Some(Venue::LogicielPrecedent),
            Provenance::Drive => None,
        }
    }
}

/// Ce que chaque provenance veut dire, dans le « i » de la liste.
/// Dans la demo en ligne, ou l'import est ferme (`compagnie::demo::import_ferme`), ni le choix d'un logiciel precedent
/// ni sa phrase.
const PROVENANCES_DITES: [(Provenance, &str); 3] = [
    (Provenance::Neuve, "Une compagnie neuve : elle commence ses paies ici ; vous la configurez, puis vous engagez vos salariés."),
    (Provenance::LogicielPrecedent, "D'un logiciel précédent : vous faisiez vos paies ailleurs ; vous mettez dans un dossier ce que votre ancien logiciel vous a laissé (bulletins, déclarations), et PuppetPaie se paramètre avec."),
    (Provenance::Drive, "De mon Drive : PuppetPaie l'a sauvegardée dans votre Drive ; elle revient sur ce poste, telle qu'elle y est."),
];

charge! {
    /// La charge de `compagnie-a-ajouter` : d'ou vient la compagnie, pas encore dit.
    #[derive(Debug)]
    struct ChargeAAjouter {
        provenance: Option<Provenance> = dit("D'où vient-elle ?", "neuve, d'un logiciel précédent, ou de son Drive ; absente : pas encore dite"),
    }
}

/// Ce que la liste « D'où vient-elle ? » montre d'abord : la provenance dite (aucune : pas encore).
#[derive(Debug, Clone, Default, Serialize)]
pub(crate) struct ProvenanceChoisie {
    #[serde(skip_serializing_if = "Option::is_none")]
    provenance: Option<Provenance>,
}

/// Ce que la liste « D'où vient-elle ? » offre.
#[derive(Debug, Clone, Serialize)]
struct ChoixDeLaProvenance {
    provenance: Vec<crate::ouverture::Choix>,
}

/// Ce que rend `compagnie-a-ajouter` : l'ecran « Ajouter une compagnie », qui se pose.
#[derive(Debug, Serialize)]
struct AAjouter {
    phrase: Phrase,
    apres: ApresLeGeste,
    #[serde(flatten)]
    ecran: EcranRendu<ChargeDeLAccueil, &'static str, ProvenanceChoisie, ChoixDeLaProvenance>,
}

impl Dite for AAjouter {
    fn phrase(&self) -> &Phrase {
        &self.phrase
    }
}

const D_OU_VIENT_ELLE: Affiche = Affiche::new("D'où vient-elle ?");
const CREER_ET_OUVRIR: Affiche = Affiche::new("Créer et ouvrir");

/// « AJOUTER UNE COMPAGNIE » (`compagnie-a-ajouter`) : la liste « D'où vient-elle ? », que
/// choisir relit ; dite neuve ou d'un logiciel precedent, son nom et le geste qui la cree et l'ouvre ; de son Drive,
/// l'ecran du Drive pose dessous (`drive-compagnies`). Dans la demo en ligne et a la fabrique, ce qu'on y ajoute est une
/// compagnie fictive (`compagnie::demo::le_plus_ajoute_une_fictive`) ; le logiciel precedent ne s'offre pas dans la demo en ligne.
fn a_ajouter(inst: &Path, provenance: Option<Provenance>) -> R<AAjouter> {
    use socle::liste::ListeFermee;
    let en_ligne = compagnie::demo::lieu_de(inst)? == compagnie::demo::LieuDuLogiciel::Navigateur;
    let offertes: Vec<Provenance> = Provenance::TOUTES.iter().copied().filter(|p| !(*p == Provenance::LogicielPrecedent && en_ligne)).collect();
    let choix = offertes.iter().map(|p| Ok(crate::ouverture::Choix::de(p.code()?, p.libelle()?))).collect::<R<Vec<_>>>()?;
    let dites = PROVENANCES_DITES.iter().filter(|(p, _)| offertes.contains(p)).map(|(_, dit)| *dit).collect::<Vec<_>>().join(" ");
    let liste = GesteDeRoute::avec_cases(Route::CompagnieAAjouter, ChargeDeLAccueil::Provenance(ProvenanceChoisie::default()), D_OU_VIENT_ELLE, Vec::new(), ProvenanceChoisie { provenance }, ChoixDeLaProvenance { provenance: choix })
        .en_liste("provenance")
        .disant_de("provenance", dites);
    let mut encarts = Vec::new();
    if compagnie::demo::le_plus_ajoute_une_fictive(inst)? {
        encarts.push(Encart::de(EtatDEcran::Information, "Logiciel en démo", "Vos vraies données s'y regardent ; rien ne part vers les organismes."));
    }
    let mut ecran = EcranRendu { encarts, gestes: vec![liste], ..EcranRendu::vide() };
    match provenance.map(|p| (p, p.venue())) {
        None => {}
        Some((_, Some(venue))) => {
            ecran.cases = vec![crate::fiches::CaseDeLaFiche::de_son_libelle("nom", "Nom de la compagnie".to_string(), crate::catalogue::Forme::Texte, None)];
            ecran.enregistrer = Some(crate::ecran::EnregistrerLEcran::a_plat(Route::CompagnieAjouter, ChargeDeLAccueil::Venue { venue }, CREER_ET_OUVRIR));
        }
        Some((_, None)) => ecran.dessous = vec![LectureDessous { route: Route::DriveCompagnies, charge: ChargeDeLAccueil::Rien(crate::SansCharge {}), en_tete: false }],
    }
    let phrase = match provenance {
        None => socle::phrase!("D'où vient la compagnie ?"),
        Some(Provenance::Drive) => socle::phrase!("Reprendre une compagnie de votre Drive."),
        Some(_) => socle::phrase!("Son nom, puis « Créer et ouvrir »."),
    };
    Ok(AAjouter { phrase, apres: ApresLeGeste::PoserLEcran, ecran })
}
