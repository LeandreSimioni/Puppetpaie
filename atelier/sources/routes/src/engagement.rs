//! Les routes de l'engagement, celles de la carte : la valider, la modifier, la retirer. Chacune rend la phrase que
//! l'on lit ; un refus dit quoi corriger et n'ecrit rien.

use serde::{Deserialize, Serialize};

use droit::contexte::Contexte;
use engagement::stock::{AdresseDeLaCarte, Objet};
use socle::echec::{erreur, Classe, Echec, R};
use socle::mois::Mois;

use crate::catalogue::{Acte, Forme, Fiche, Refus as RefusDit, CASE_EXIGEE, FORME};
use crate::declaration::{charge, dit, legendes, ChampDuType, ChargeDuType, Legende, ParSaForme, ValeurDeLaCharge};
use crate::catalogue::Route;
use crate::catalogue::{Ecran, Place};
use crate::etapes::{action, Action, ChargeMois};
use crate::enveloppe::{en_json, Charge, Dite, Phrase, Porte, Rendu};

/// Dans une charge, l'adresse d'une carte se dit d'un objet (`{engagement, mois, sorte}`).
impl ValeurDeLaCharge<ParSaForme> for AdresseDeLaCarte {
    const FORME: Forme = Forme::Objet;
}

pub(crate) const ADRESSE: Legende = dit("Carte", "l'adresse de la carte, telle que le moteur l'a rendue : {engagement, mois, sorte}");
/// Les changements des cases du brouillon d'une carte, dans l'ordre.
pub(crate) const CHANGEMENTS: Legende = dit(
    "Cases qui changent",
    "[{case, valeur}, …] : au moins un, appliqués dans l'ordre, tout ou rien (un refus nomme sa case et rien n'est écrit) ; valeur null vide la case.
      1. LES CASES DE LA CARTE, celles de sa nature (`natures` de cette fiche : chacune obligatoire ou facultative à la validation, et les motifs d'un CDD ; une case qu'elle n'a pas se refuse) : salarie (la clé de sa fiche), spectacle, debut, fin, motif_recours (un CDD), lignes (ci-dessous), et celles que la carte ouvre, à leur place (`carte.cases` de sa paie dans la route apercu ; leur sens : `aides` de la route trousse-des-cartes), dont celles de la fin, celles que son contrat écrit appelle, et numero (le numéro déjà déclaré en DSN d'un contrat commencé avant PuppetPaie). {\"case\": \"nature\", \"valeur\": \"cdi\"} change sa nature : les cases des deux natures gardent ce qu'elles disent, les autres naissent vides. metier : un code de métier (\"MAR010\"), parmi les choix de la route liste, {\"liste\": {\"metiers\": {\"feminin\": false}}} (true pour une salariée), celle que nomme `carte.choix.metier.liste` de sa paie dans la route apercu. Le préavis : {type, debut, fin}, ses parties `parties.preavis` de la route trousse-des-cartes, son type parmi `choix.preavis` de la même route.
      2. UN GESTE SUR UNE LIGNE, le plus simple : {\"case\": \"ligne\", \"valeur\": {\"geste\": …}}, sur les lignes telles qu'elles sont, chacune par son rang, 0 pour la première (`carte.lignes[].ligne` de sa paie dans la route apercu) ; les autres lignes ne changent pas. La route rend ceux de chaque carte (`gestes_des_lignes`, et `retirer` de chaque jour). Les gestes :
         ajouter (une ligne neuve, de rubrique si elle est dite, sinon de celle que la carte propose, avec ce qu'une ligne neuve prend : le taux du dernier cachet, ou de la dernière heure, du mois ou du dossier) : {\"geste\": \"ajouter\", \"rubrique\": \"cachet\"} ;
         jours {ligne, jours} (tous ses jours, tels que son calendrier les coche ; sa quantité les suit : un cachet par jour coché, un jour retiré emporte sa part) : {\"geste\": \"jours\", \"ligne\": 0, \"jours\": [\"2026-11-20\", \"2026-11-21\"]} ;
         ajouter_un_jour {ligne, jour} (un jour coché de plus) : {\"geste\": \"ajouter_un_jour\", \"ligne\": 0, \"jour\": \"2026-11-21\"} ; retirer_un_jour {ligne, jour} ;
         quantite {ligne, quantite} (comme tapée dans sa case) : {\"geste\": \"quantite\", \"ligne\": 0, \"quantite\": {\"cachets\": 3}} ;
         taux {ligne, taux} (le taux qu'elle prend, celui que rend ajuster) : {\"geste\": \"taux\", \"ligne\": 0, \"taux\": 180} ;
         rubrique {ligne, rubrique} (la ligne devient une ligne neuve de cette rubrique, sans rien garder de ce qu'elle disait, ses jours compris) ; retirer {ligne} ; deplacer {ligne, vers} (son rang compté sans elle) ; poser {ligne, rang} (une ligne donnée comme dans lignes, au rang dit, sinon au bout).
      3. TOUTES LES LIGNES D'UN COUP, la case lignes : [{rubrique, et exactement les clés que sa rubrique demande, `rubriques[].cles[].cle` de la route formes-des-rubriques, null pour une case vide}] ; une ligne lue et renvoyée telle quelle ne change pas. Les clés : quantite (dans l'unité de sa rubrique, {\"cachets\": 2} : la clé `rubriques[].quantite` de la route formes-des-rubriques), taux, heures (par unité : 4 pour des services de 4 h), lieu, dates et planning (facultatifs : absents ou null, ils sont vides) ; base et taux_majoration (un pourcentage) ; montant, genre ; territoire (un repas, une nuitée, une double résidence ; facultatif) ; pays (une journée à l'étranger, parmi `rubriques[].choix.pays` de la route formes-des-rubriques) ; affectation (facultative : un repas, une nuitée, une double résidence, une journée à l'étranger) ; cases (facultatives : une ligne de frais qui les a, parmi celles que `cases` de sa paie offre ; un repas coche les siennes jour par jour, dans les cases de ses jours, et ne les dit sur la ligne que sans jour : elles valent alors pour chacun des jours qu'il prendra).
         dates : tous ses jours. Un jour du mois s'écrit seul (\"2026-11-20\"), ou {jour, quantite, heures, lieu, cases, facture}, chacun facultatif : sa quantité dans l'unité de la ligne, ses heures par unité (une ligne qui les dit jour par jour), son lieu, les cases qu'il coche, par leur code, celles que le Détail de sa ligne rend pour ce jour (amplitude d'une ligne d'heures, restaurant d'un repas), et la facture d'un frais qui la prend, par unité (\"72\"). Le moteur range au planning les jours des mois suivants : ils ne portent aucune quantité, ni de cachets ni d'heures (celle qu'on leur donne se refuse : « elle se dit dans la carte de son mois »), sauf quand la quantité de la ligne a été tapée : elle se répartit sur ses seuls jours du mois, et celle d'un jour d'un mois suivant tombe ; leurs heures par unité ne s'écrivent pas, et la réponse dit celles-là.
      4. CE QUE LE MOTEUR FAIT DES QUANTITÉS d'une ligne qui se compte jour par jour (la réponse dit chaque jour) : quand aucun jour ne dit sa quantité, celle de la ligne se répartit sur ses jours du mois, le reste sur les premiers (10 heures sur 3 jours : 4, 3, 3) ; quand des jours disent la leur et que sa quantité est absente ou leur somme, sa quantité est cette somme, un jour qui n'en dit pas restant vide (5, 3, 2 avec 10 restent 5, 3, 2) ; quand sa quantité en diffère, elle a été tapée et se répartit sur tous ses jours (5, 3, 2 avec 12 : 4, 4, 4). En cachets, en journées, en services, et en nuitées, en doubles résidences, en jours d'installation ou en journées à l'étranger, la quantité que personne ne dit est d'une par jour coché, et un jour qui n'en dit pas en prend une (16 jours cochés sans quantité : 16 cachets) ; un repas se tape (un jour en compte un ou deux).",
);
pub(crate) const SAISIE_INCOMPLETE: RefusDit = RefusDit { classe: Classe::SaisieIncomplete, corriger: "le fait que la phrase nomme, sur la carte ou la fiche du salarié" };
const OPERATION: RefusDit = RefusDit {
    classe: Classe::Refuse,
    corriger: "ce que la phrase dit : un mois importé ou clos, une carte que le mois n'a pas ou plus (le geste `a_part.relire` relit le mois), une carte d'avant la mise à jour (rouvrir la compagnie), un contrat au mois déjà engagé (sa carte le modifie), une saisie hors de ses bornes",
};

/// Ou ces routes se voient a l'ecran : chacune un geste de la carte, que la ligne de son engagement rend
/// (`GestesDeLaCarte`, route `etat-par-engagement`) ; ce qu'elle fait confirmer, sa reponse le rend
/// (`ConfirmerLeGeste`).
const ECRAN: Ecran = Ecran::Geste(Place::Paie);

/// Les routes de ce module, et leurs fiches. Toutes ecrivent.
pub const ROUTES: &[Fiche] = &[
    Fiche {
        route: Route::ValiderEngagement,
        geste: "Valider l'engagement d'une carte, tel qu'il est écrit : calculer ses paies.",
        charge: &ChargeValider::CHARGE,
        exemple: r#"{"mois":"2026-11","engagement":{"engagement":{"annee":2026,"rang":6},"mois":"2026-11","sorte":"engagement"}}"#,
        rend: "engagement (l'adresse de la carte), phrase ; un engagement déjà validé le reste, rien n'est écrit ; carte : la carte telle que le geste l'a laissée, comme etat-par-engagement la rend (sorte ecrite : engagement, gestes, etats ou refus)",
        refus: &[SAISIE_INCOMPLETE, OPERATION, CASE_EXIGEE, FORME],
        acte: Acte::Ecrit,
        phrase: 320,
        ecran: ECRAN,
    },
    Fiche {
        route: Route::ModifierEngagement,
        geste: "Écrire le brouillon d'une carte validée à la place de son engagement, revalidé.",
        charge: &CHARGE_MODIFIER,
        exemple: r#"{"mois":"2026-11","engagement":{"engagement":{"annee":2026,"rang":6},"mois":"2026-11","sorte":"engagement"},"confirme":false,"jour":null}"#,
        rend: "rien n'a changé (aucun brouillon, ou le même que l'écrit) : change faux, le brouillon s'efface ; ce qui est parti le demande : avertissement (la boîte à confirmer : titre, encarts, chaque engagement touché et ce que le changement entraîne, jour quand un terme vaut d'un autre jour : ce qu'il en dit, sa case, libelle, propose et sa cle, non, oui, et la cle à renvoyer vraie, confirme), rien n'est écrit ; écrit : change, phrase (un terme vaut à partir du mois de la carte) ; fait ou non, mois et engagement : l'écran qui le montre (celui où ses dates l'ont fait passer) et son adresse dans cet écran ; carte : la carte telle que le geste l'a laissée, comme etat-par-engagement la rend (sorte ecrite : engagement, gestes, etats ou refus)",
        refus: &[
            SAISIE_INCOMPLETE,
            OPERATION,
            CASE_EXIGEE,
            RefusDit { classe: Classe::ModificationNonDeclarable, corriger: "rien : la norme ne permet plus de déclarer ce changement ; la phrase dit pourquoi" },
            FORME,
        ],
        acte: Acte::Ecrit,
        phrase: 320,
        ecran: ECRAN,
    },
    Fiche {
        route: Route::AnnulerModification,
        geste: "Effacer le brouillon d'une carte validée, qui reste telle qu'elle est validée.",
        charge: &ChargeAnnuler::CHARGE,
        exemple: r#"{"mois":"2026-11","engagement":{"engagement":{"annee":2026,"rang":6},"mois":"2026-11","sorte":"engagement"}}"#,
        rend: "phrase ; mois et engagement : la carte, telle qu'elle est validée ; sans brouillon, rien ne change ; carte : la carte telle que le geste l'a laissée, comme etat-par-engagement la rend (sorte ecrite : engagement, gestes, etats ou refus)",
        refus: &[OPERATION, FORME],
        acte: Acte::Ecrit,
        phrase: 120,
        ecran: Ecran::Geste(Place::Paie),
    },
    Fiche {
        route: Route::RetirerEngagement,
        geste: "Retirer l'engagement d'une carte, ou le rendre non actif si un envoi est parti.",
        charge: &ChargeRetirer::CHARGE,
        exemple: r#"{"mois":"2026-11","engagement":{"engagement":{"annee":2026,"rang":6},"mois":"2026-11","sorte":"engagement"},"confirme":true}"#,
        rend: "phrase : retiré, ou non actif et ce que cela rend à faire ; un envoi est parti : avertissement (la boîte à confirmer : titre, encarts, ce qui est parti, non, oui, et la cle à renvoyer vraie, confirme), rien n'est écrit ; carte : la carte telle que le geste l'a laissée, comme etat-par-engagement la rend (sorte retiree ; avertie, sorte ecrite)",
        refus: &[OPERATION, FORME],
        acte: Acte::Ecrit,
        phrase: 200,
        ecran: ECRAN,
    },
];

/// Une route de ce module, branchee sur l'enveloppe.
pub fn route(porte: &Porte, charge: &Charge) -> R<Rendu> {
    use crate::etapes::{CarteRendue, QuelleCarte};
    let ctx = porte.ctx;
    let compagnie = &engagement::variables::variables_de_la_compagnie(&ctx.lu);
    // Chaque geste d'une carte rend la carte telle qu'il l'a laissee (`AvecLaCarte`) : ses gestes se tirent de ce que le
    // geste a lu de sa carte pour agir (son engagement, ou son versement de rappels), et de ce qu'il a fait ; avertie,
    // tels qu'ils etaient.
    let ecrite = |mois: Mois, id: &AdresseDeLaCarte, gestes: GestesDeLaCarte| CarteRendue::de(ctx, mois, QuelleCarte::Ecrite { id, gestes, compagnie, route: porte.route });
    match porte.route {
        Route::ValiderEngagement => {
            let c: ChargeValider = charge.lire()?;
            let (mois, id) = (c.mois, c.engagement.clone());
            let rendu = valider_engagement(ctx, c)?;
            en_json(AvecLaCarte { carte: ecrite(mois, &id, rendu.gestes.clone()), rendu })
        }
        Route::ModifierEngagement => {
            let (c, jour) = charge.lire_avec_le_jour("jour", |c: &ChargeModifier| c.mois)?;
            let (mois, id) = (c.mois, c.engagement.clone());
            let (rendu, gestes) = modifier_engagement(ctx, (c, jour))?;
            // Faite (ecrite, ou rien n'avait change), la carte est celle de l'ecran ou ses dates l'ont mise ; avertie,
            // rien n'est ecrit.
            let carte = match &rendu {
                Modification::Faite { mois, engagement, .. } => ecrite(*mois, engagement, gestes),
                Modification::Avertie { .. } => ecrite(mois, &id, gestes),
            };
            en_json(AvecLaCarte { carte, rendu })
        }
        Route::AnnulerModification => {
            let c: ChargeAnnuler = charge.lire()?;
            let rendu = annuler_modification(ctx, c)?;
            en_json(AvecLaCarte { carte: ecrite(rendu.mois, &rendu.engagement, rendu.gestes.clone()), rendu })
        }
        Route::RetirerEngagement => {
            let c: ChargeRetirer = charge.lire()?;
            let (mois, id) = (c.mois, c.engagement.clone());
            let (rendu, reste) = retirer_engagement(ctx, c)?;
            // Avertie, rien n'est ecrit, la carte reste ; sinon retiree, ou non active : l'ecran ne la montre plus.
            let carte = match reste {
                Some(gestes) => ecrite(mois, &id, gestes),
                None => CarteRendue::de(ctx, mois, QuelleCarte::Retiree),
            };
            en_json(AvecLaCarte { carte, rendu })
        }
        autre => Err(crate::enveloppe::route_inconnue(autre.nom())),
    }
}

/// CE QUE REND UN GESTE D'UNE CARTE : ce qu'il rend (`rendu`), et la carte telle qu'il l'a laissee
/// (`etapes::CarteRendue`), la seule forme d'une carte rendue.
#[derive(Debug, Serialize)]
struct AvecLaCarte<T> {
    #[serde(flatten)]
    rendu: T,
    carte: crate::etapes::CarteRendue,
}

impl<T: Dite> Dite for AvecLaCarte<T> {
    fn phrase(&self) -> Option<&Phrase> {
        self.rendu.phrase()
    }
}

impl Dite for Validation {
    fn phrase(&self) -> Option<&Phrase> {
        Some(&self.phrase)
    }
}

impl Dite for Modification {
    fn phrase(&self) -> Option<&Phrase> {
        match self {
            Modification::Faite { phrase, .. } | Modification::Avertie { phrase, .. } => Some(phrase),
        }
    }
}

impl Dite for Retrait {
    fn phrase(&self) -> Option<&Phrase> {
        Some(&self.phrase)
    }
}

/// La charge de « Modifier l'engagement » : le mois de la carte, son adresse ; l'avertissement lu (`confirme`). Ce qui
/// s'ecrit est le brouillon de sa carte (`engagement::stock::Ecrit::brouillon`), que `enregistrer-saisie` a ecrit. Le
/// jour du mois d'ou vaut un terme change (`jour`, `null` : le 1er) se lit a cote, dans le mois de la carte
/// (`Charge::lire_avec_le_jour`).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ChargeModifier {
    mois: Mois,
    engagement: AdresseDeLaCarte,
    confirme: bool,
}

// Sa charge, champ par champ : `jour` se lit hors de la structure (`Charge::lire_avec_le_jour`), ce que `charge!` ne dit pas.
const CHARGE_MODIFIER: ChargeDuType = ChargeDuType {
    champs: &[
        ChampDuType::du_type::<_, Mois>("mois", legendes::MOIS),
        ChampDuType::du_type::<_, AdresseDeLaCarte>("engagement", ADRESSE),
        ChampDuType::du_type::<_, bool>("confirme", dit("Avertissement lu", "vrai : l'avertissement rendu a été lu et accepté")),
        ChampDuType::du_type::<_, Option<u32>>("jour", dit("Jour d'effet", "le jour du mois (un nombre, de 1 à 31) où un terme changé prend effet, quand ce n'est pas le 1er")),
    ],
};

charge! {
    /// La charge de « Annuler » sur une carte validee qu'on modifie : le mois de la carte, son adresse.
    #[derive(Debug, Clone, Serialize)]
    pub(crate) struct ChargeAnnuler {
        mois: Mois = legendes::MOIS,
        engagement: AdresseDeLaCarte = ADRESSE,
    }
}

charge! {
    /// La charge de « Retirer cet engagement » : le mois de la carte, son adresse, l'avertissement lu (`confirme`).
    #[derive(Debug, Clone, Serialize)]
    pub(crate) struct ChargeRetirer {
        mois: Mois = legendes::MOIS,
        engagement: AdresseDeLaCarte = ADRESSE,
        confirme: bool = dit("Avertissement lu", "faux d'abord ; vrai : l'avertissement rendu a été lu, et l'engagement devient non actif"),
    }
}

/// LES GESTES DE LA CARTE D'UN ENGAGEMENT, tels que la ligne de l'engagement les rend (`etat-par-engagement`) : en
/// brouillon, le valider ou le retirer ; valide, ouvert pour etre modifie, le retirer et, des qu'une case a change
/// (son brouillon), effacer ce brouillon (`annuler`) ou l'ecrire (`modifier`). L'ouvrir et la reduire ne sont pas des
/// gestes : rien ne s'ecrit, la page la referme d'un clic a cote. Un engagement valide n'a pas de geste qui le valide.
/// Valide, il a aussi la porte des imprevus (`imprevu`, son mot) : un arret, une absence, la fin avant terme quand
/// l'apercu dit qu'elle a un sens (`contrat.rupture`) ; ce que la porte ouvre, la route `imprevus` le rend (`porte`).
/// Une carte en saisie (brouillon ou neuve) ne l'a pas : son engagement n'a encore ni DPAE ni contrat (Leandre,
/// 01/12/2026), et ses jours se changent sur la carte.
/// Une carte neuve, que rien n'a encore ecrite (`nouvelle_carte` de la route `saisie`), n'a qu'un geste, « Retirer cet
/// engagement » : il relit le mois, qui ne la montre pas, et rien ne s'ecrit (`annuler`).
#[derive(Debug, Clone, Serialize)]
#[serde(untagged)]
pub(crate) enum GestesDeLaCarte {
    /// `valider` n'y est que si rien ne manque a la carte pour se calculer (`avec_ce_qui_manque`) : la route ne propose
    /// pas un geste qu'elle refuserait.
    Brouillon {
        retirer: Action,
        #[serde(skip_serializing_if = "Option::is_none")]
        valider: Option<Action>,
    },
    /// Un stage n'a pas la porte des imprevus (son absence se dit dans ses heures de presence) ; la carte de son dernier
    /// mois a le geste qui ecrit son attestation (`attestation`, la route `fin-contrat-documents`).
    Valide {
        retirer: Action,
        #[serde(skip_serializing_if = "Option::is_none")]
        imprevu: Option<PorteDeLaCarte>,
        #[serde(skip_serializing_if = "Option::is_none")]
        attestation: Option<Action>,
        #[serde(flatten)]
        modifie: Option<GestesDuValideModifie>,
    },
    /// Un versement de rappels d'un contrat fini valide (`engagement::etats::CarteDeVersement`) : les gestes d'un
    /// engagement valide, sans la porte des imprevus (le contrat est fini).
    Versement {
        retirer: Action,
        #[serde(flatten)]
        modifie: Option<GestesDuValideModifie>,
    },
    Neuve { annuler: Action },
}

/// LA PORTE DES IMPREVUS D'UNE CARTE VALIDEE, « Imprévu… » : son mot, et ce que la boite qu'elle ouvre (un choix de
/// `porte` de la route `imprevus` : `arret-obligations`, `suspension-saisie`) recoit d'elle.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct PorteDeLaCarte {
    libelle: &'static str,
    charge: ChargeDeLaPorte,
}

/// CE QUE LA BOITE D'UN IMPREVU RECOIT DE LA CARTE D'OU ELLE S'OUVRE : son salarie, et le numero de son contrat, qui est
/// le contrat que l'imprevu touche quand plusieurs couvrent son jour (`imprevus::contrat_de_la_saisie`). Une carte
/// validee porte toujours son numero (`engagement::numeros::a_la_validation`) : la porte va au contrat de sa carte, et
/// a lui seul.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct ChargeDeLaPorte {
    pub(crate) salarie: Option<droit::contexte::IdSalarie>,
    pub(crate) carte_numero: Option<engagement::numeros::NumeroContrat>,
}

impl ChargeDeLaPorte {
    /// Ce que la boite d'un imprevu recoit de la carte validee `c` : son salarie et le numero de son contrat.
    pub(crate) fn de(c: &engagement::saisie::Carte) -> ChargeDeLaPorte {
        ChargeDeLaPorte { salarie: c.salarie.clone(), carte_numero: c.numero.clone() }
    }
}

/// Ce qu'une carte validee ouverte offre quand elle a, ce mois-ci, un brouillon par-dessus elle
/// (`engagement::stock::CarteEnBrouillon`) : l'effacer ou l'ecrire. Sans lui, rien de plus que le retrait.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct GestesDuValideModifie {
    annuler: Action,
    modifier: Action,
}

impl GestesDeLaCarte {
    /// Les gestes d'une carte neuve de l'ecran de `mois`, jamais ecrite : la retirer de l'ecran, rien ne s'ecrit.
    pub(crate) fn neuve(mois: Mois) -> GestesDeLaCarte {
        GestesDeLaCarte::Neuve { annuler: action(Route::Saisie, ChargeMois { mois }, None, "Retirer cet engagement".into()) }
    }

    /// Les gestes de la carte d'adresse `engagement` de l'ecran de `mois`, en saisie (`validee` absente) ou validee :
    /// `validee` est alors sa carte ecrite, avec ou sans brouillon de ce mois par-dessus elle (`modifiee`).
    pub(crate) fn de(mois: Mois, engagement: &AdresseDeLaCarte, validee: Option<&engagement::saisie::Carte>, modifiee: bool) -> GestesDeLaCarte {
        let retirer = action(Route::RetirerEngagement, ChargeRetirer { mois, engagement: engagement.clone(), confirme: false }, None, "Retirer cet engagement".into());
        let Some(carte) = validee else {
            let valider = action(Route::ValiderEngagement, ChargeValider { mois, engagement: engagement.clone() }, None, "Valider l'engagement".into()).principale();
            return GestesDeLaCarte::Brouillon { retirer, valider: Some(valider) };
        };
        let modifie = modifiee.then(|| GestesDuValideModifie {
            annuler: action(Route::AnnulerModification, ChargeAnnuler { mois, engagement: engagement.clone() }, None, "Annuler".into()).secondaire(),
            modifier: action(Route::ModifierEngagement, ChargeModifier { mois, engagement: engagement.clone(), confirme: false }, None, "Modifier l'engagement".into()).principale(),
        });
        let stage = carte.nature == Some(droit::natures::NatureDeContrat::Stage);
        let imprevu = (!stage).then(|| PorteDeLaCarte { libelle: crate::imprevus::PORTE_DIT, charge: ChargeDeLaPorte::de(carte) });
        let attestation = match (&carte.salarie, carte.fin) {
            (Some(s), Some(fin)) if stage && fin.mois_civil() == mois => {
                let charge = crate::imprevus::ChargeFinContratDocuments::de(mois, s.clone(), carte.numero.clone());
                Some(action(Route::FinContratDocuments, charge, None, "Attestation de stage".into()))
            }
            _ => None,
        };
        GestesDeLaCarte::Valide { retirer, imprevu, attestation, modifie }
    }

    /// Les gestes de la carte du versement de rappels d'adresse `engagement` de l'ecran de `mois` : ceux d'un engagement
    /// en saisie, ou valide sans la porte des imprevus.
    pub(crate) fn du_versement(mois: Mois, engagement: &AdresseDeLaCarte, validee: Option<&engagement::saisie::Carte>, modifiee: bool) -> GestesDeLaCarte {
        match GestesDeLaCarte::de(mois, engagement, validee, modifiee) {
            GestesDeLaCarte::Valide { retirer, modifie, .. } => GestesDeLaCarte::Versement { retirer, modifie },
            g => g,
        }
    }

    /// Les gestes de la carte d'adresse `id` de l'ecran de `mois` que porte l'engagement `o`, tel qu'il est ecrit :
    /// valide ou non, et le brouillon de ce mois par-dessus lui.
    pub(crate) fn de_l_engagement(mois: Mois, id: &AdresseDeLaCarte, o: &Objet) -> GestesDeLaCarte {
        GestesDeLaCarte::de(mois, id, o.est_valide().then(|| o.carte()), o.brut.brouillon.as_ref().is_some_and(|b| b.mois == mois))
    }

    /// Ces gestes, pour une carte a qui il manque encore une case pour se calculer (`manque`, ce que son apercu dit a
    /// completer) : en saisie, elle n'a pas « Valider l'engagement », que `valider-engagement` refuserait.
    pub(crate) fn avec_ce_qui_manque(self, manque: bool) -> GestesDeLaCarte {
        match self {
            GestesDeLaCarte::Brouillon { retirer, valider } => GestesDeLaCarte::Brouillon { retirer, valider: valider.filter(|_| !manque) },
            g => g,
        }
    }

    /// La carte qui porte ces gestes est-elle validee ? Ce que la carte rendue dit (`validee`), et que la page lit.
    pub(crate) fn validee(&self) -> bool {
        matches!(self, GestesDeLaCarte::Valide { .. } | GestesDeLaCarte::Versement { .. })
    }

    /// Sont-ils ceux d'une carte fermee, validee et sans brouillon du mois ? Ils viennent alors quand on l'ouvre.
    pub(crate) fn d_une_fermee(&self) -> bool {
        matches!(self, GestesDeLaCarte::Valide { modifie: None, .. } | GestesDeLaCarte::Versement { modifie: None, .. })
    }
}

/// Ce que rend « Valider l'engagement » : l'adresse de la carte ecrite, et la phrase ; et les gestes de la carte
/// validee, que la route rend avec elle (`AvecLaCarte`).
#[derive(Debug, Serialize)]
pub(crate) struct Validation {
    pub(crate) engagement: AdresseDeLaCarte,
    pub(crate) phrase: Phrase,
    #[serde(skip)]
    pub(crate) gestes: GestesDeLaCarte,
}

/// Ce que rend « Modifier l'engagement » : fait (`change` dit si quelque chose s'est ecrit), ou l'avertissement a
/// confirmer, rien d'ecrit.
#[derive(Debug, Serialize)]
#[serde(untagged)]
enum Modification {
    /// `mois` : l'ecran qui montre l'engagement, celui de la carte ou celui ou ses dates l'ont fait passer
    /// (`engagement::stock::ecran_qui_le_montre`) ; `engagement` : son adresse dans cet ecran.
    Faite { change: bool, mois: Mois, engagement: AdresseDeLaCarte, phrase: Phrase },
    Avertie { avertissement: Avertissement, phrase: Phrase, phrases: Vec<String> },
}

/// L'avertissement d'une modification ou d'un retrait : la boite a confirmer (`ConfirmerLeGeste`).
///
/// Avertissement d'un retrait d'engagement dont un envoi est parti : `retirer-engagement` : ce qui est parti, et la
/// boîte qui le montre : son titre, garder l'engagement, ou le rendre non actif.
type Avertissement = crate::ecran::ConfirmerLeGeste;

/// L'AVERTISSEMENT D'UNE MODIFICATION : chaque engagement touche (`engagements`), un encart chacun, ce que le changement
/// entraine pour lui ; quand un terme change vaut d'un autre jour que le 1er (`depuis`), sa case ; « Modifier
/// l'engagement » renvoie avec `confirme`.
fn avertir(engagements: Vec<Touche>, depuis: Option<socle::date::Jour>) -> Avertissement {
    Avertissement {
        titre: "Modifier l'engagement".into(),
        encarts: engagements.into_iter().map(|t| crate::Encart::de(socle::ecran::EtatDEcran::AFaire, t.qui, t.consequences.join(" ; "))).collect(),
        jour: depuis.map(|j| crate::ecran::JourDEffet { dit: vaut_a_partir_du(&j), libelle: "le".into(), propose: j.quantieme_ecrit(), cle: "jour".into() }),
        non: "Annuler".into(),
        oui: "Modifier l'engagement".into(),
        cle: crate::declaration::cle!(ChargeModifier, confirme).into(),
        mot_de_passe: None,
        non_refait: false,
    }
}

/// Un engagement que la modification touche : nomme (`qui`), une ligne par consequence.
#[derive(Debug, Serialize)]
struct Touche {
    qui: String,
    consequences: Vec<String>,
}

/// Ce que rend « Retirer cet engagement » : la phrase ; un envoi parti, l'avertissement a confirmer.
#[derive(Debug, Serialize)]
struct Retrait {
    phrase: Phrase,
    #[serde(skip_serializing_if = "Option::is_none")]
    avertissement: Option<Avertissement>,
}

// ------------------------------------------------------------------ outils

#[track_caller]
pub(super) fn refus(m: impl Into<String>) -> Echec {
    erreur(Classe::Refuse, m)
}

/// L'ENGAGEMENT QU'UNE CARTE MONTRE : celui de son adresse, que le moteur lui a rendue (`engagement::stock::a_l_adresse`),
/// lu seul. Refus, pour elle seule : une adresse qui ne designe plus rien a l'ecran de `mois`.
fn a_l_adresse(ctx: &Contexte, mois: Mois, a: &AdresseDeLaCarte) -> R<Objet> {
    engagement::stock::a_l_adresse(ctx, mois, a).map_err(|e| e.reclasser(Classe::Refuse))
}

/// LE VERSEMENT DE RAPPELS QU'UNE CARTE MONTRE, lu a son adresse (`engagement::etats::versement_a_l_adresse`) ; `None` :
/// la carte est celle d'un engagement.
fn versement_a_l_adresse(ctx: &Contexte, mois: Mois, a: &AdresseDeLaCarte) -> R<Option<engagement::etats::CarteDeVersement>> {
    engagement::etats::versement_a_l_adresse(ctx, mois, a).map_err(|e| e.reclasser(Classe::Refuse))
}


// ------------------------------------------------------------------ valider-engagement


charge! {
    /// La charge de « Valider l'engagement » : le mois de la carte, et son adresse (son brouillon est ecrit, case par
    /// case, par `enregistrer-saisie`).
    #[derive(Debug, Clone, Serialize)]
    pub(crate) struct ChargeValider {
        pub(crate) mois: Mois = legendes::MOIS,
        pub(crate) engagement: AdresseDeLaCarte = ADRESSE,
    }
}

/// « VALIDER L'ENGAGEMENT » : le brouillon ecrit de la carte (`engagement`, son adresse) se valide : il se lit en carte
/// valide (`engagement::carte::CarteValide::depuis`, dans le calcul) et ecrit ses paies, une par mois qu'il couvre
/// (`engagement::etats::valider`). Le tout se fait dans un brouillon de fichiers (`engagement::stock::Brouillon`) : il
/// lui manque un fait, la validation refuse en disant lequel, et rien n'est ecrit. Valider ne se defait pas : un
/// engagement valide se modifie (`modifier-engagement`) ou se retire.
pub(crate) fn valider_engagement(ctx: &Contexte, carte: ChargeValider) -> R<Validation> {
    crate::mois::avant_d_ecrire(ctx, carte.mois)?;
    valider_la_carte(ctx, &engagement::variables::variables_de_la_compagnie(&ctx.lu), carte)
}

/// `valider-engagement`, les refus du mois passes (`crate::mois::avant_d_ecrire`) : l'horloge de la compagnie fictive
/// valide les engagements d'un mois apres un seul passage de ces refus, avec la porte de son pas.
pub(crate) fn valider_la_carte(ctx: &Contexte, compagnie: &engagement::variables::VariablesDeLaCompagnie, carte: ChargeValider) -> R<Validation> {
    let ChargeValider { mois, engagement: id } = carte;
    let brouillon = engagement::stock::Brouillon::ouvrir(&ctx.racine);
    // LE VERSEMENT DE RAPPELS D'UN CONTRAT FINI se valide par son chemin (`engagement::etats::valider_le_versement`).
    if let Some(v) = versement_a_l_adresse(ctx, mois, &id)? {
        engagement::etats::valider_le_versement(ctx, compagnie, &v.salarie, &v.numero, mois).map_err(|m| m.reclasser(Classe::Refuse))?;
        brouillon.ecrire()?;
        // Valide ; deja valide, rien n'a change, son brouillon compris.
        let modifiee = v.versement.valide.is_some() && v.versement.brouillon.as_ref().is_some_and(|b| b.mois == mois);
        let gestes = GestesDeLaCarte::du_versement(mois, &id, Some(&v.carte), modifiee);
        return Ok(Validation { engagement: id, phrase: Phrase::fixe("Engagement validé."), gestes });
    }
    // Ce qui se valide est le brouillon ecrit, lu en sa forme (`engagement::carte::Brouillon`).
    crate::mois::brouillon_ecrit(ctx, mois, &id)?;
    let o = a_l_adresse(ctx, mois, &id)?;
    // VALIDER CE QUI L'EST DEJA ne change rien et n'est pas une faute : rien ne s'ecrit (AGENTS, « Enregistrer sans rien
    // changer n'est jamais une faute »).
    if o.est_valide() {
        let gestes = GestesDeLaCarte::de_l_engagement(mois, &id, &o);
        return Ok(Validation { engagement: id, phrase: Phrase::fixe("Engagement validé."), gestes });
    }
    let departs = envois::journal::lu(&ctx.racine).map(|j| j.departs)?;
    // Le calcul de la validation lit le mois de la carte (ses autres paies comptent dans la sienne) : ce qui lui manque
    // se dit sur sa carte (`manque_de`, `refus_du_calcul_de`, a son rang dans le mois).
    let stock = engagement::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?;
    let data = stock.vue_du_mois(mois)
        ?
        .ok_or_else(|| engagement::stock::hors_de_ce_mois(mois, &engagement::etats::qui_de(ctx, &o)))?;
    let i = engagement::etats::rang_dans(ctx, &o, mois)?;
    if let Some(manque) = crate::mois::manque_de(ctx, compagnie, &data, i) {
        return Err(manque);
    }
    // Le meme engagement deja valide se dit aussi quand on valide, ou l'avis de la carte disparait avec elle.
    let deja = i.dans(&data.engagements).and_then(|e| engagement::deja_engage(&data, e, &engagement::etats::qui_de(ctx, &o)));
    let v = engagement::etats::valider(ctx, compagnie, mois, o, &departs).map_err(|m| crate::mois::refus_du_calcul_de(ctx, compagnie, &data, i, m))?;
    // L'ANCIENNETE SE DECIDE DANS LE BROUILLON, avant que rien ne s'ecrive : un refus n'ecrit ni l'engagement ni la fiche.
    let anciennete = match i.dans(&data.engagements).and_then(|e| e.salarie.as_ref().map(|cle| (cle, e.debut_lu()))) {
        Some((cle, debut)) => crate::fiches::anciennete_a_l_embauche(ctx, cle, debut)?,
        None => None,
    };
    brouillon.ecrire()?;
    let dit = std::iter::once("Engagement validé.".to_string()).chain(deja).collect::<Vec<_>>().join(" ");
    let phrase = avec_l_anciennete(ctx, socle::phrase!("{}", dit), anciennete)?;
    // Validee a l'instant : sans brouillon par-dessus elle.
    let gestes = GestesDeLaCarte::de(mois, &id, Some(v.objet().carte()), false);
    Ok(Validation { engagement: id, phrase, gestes })
}

/// L'ANCIENNETE DECIDEE (`crate::fiches::anciennete_a_l_embauche`) S'ECRIT SUR LA FICHE, l'engagement ecrit : la reponse
/// est celle du geste qui a ecrit, et une fiche qui refuse l'ecriture le dit dans sa phrase (seul le disque remonte).
fn avec_l_anciennete(ctx: &Contexte, phrase: Phrase, anciennete: Option<crate::fiches::AncienneteAPoser>) -> R<Phrase> {
    match anciennete.map(|a| a.poser(ctx)).transpose() {
        Ok(_) => Ok(phrase),
        Err(e) if e.vient_du_disque() => Err(e),
        Err(e) => Ok(socle::phrase!("{} L'ancienneté ne s'écrit pas sur la fiche du salarié : {}", phrase, e.phrase)),
    }
}

// ------------------------------------------------------------------ modifier-engagement

/// « MODIFIER L'ENGAGEMENT » : un engagement valide ecrit a sa place la carte modifiee de `mois`, que `enregistrer-saisie`
/// a posee par-dessus lui (`engagement::stock::CarteEnBrouillon`), puis il se revalide, d'un geste. La carte se designe par son adresse (`engagement`, que le moteur lui a rendue) ; elle modifie
/// son engagement, et lui seul. LE MOIS DE LA CARTE
/// EST LE « A PARTIR DE » : un terme du contrat qu'elle change (le salaire, la duree du travail, l'emploi...) vaut de ce
/// mois jusqu'au changement suivant (`engagement::stock::poser_la_saisie`), du 1er, ou du `jour` dit.
///
/// - Rien n'a change : rien ne s'ecrit, la reponse le dit (`change` faux).
/// - Quelque chose a change, et rien de ce qui est parti ne le demande : la modification s'ecrit, l'engagement reste valide.
/// - Ce qui est parti le demande : la reponse porte l'avertissement, et rien n'est ecrit ; la page le montre et renvoie
///   la demande avec `confirme` (et `jour`, quand le changement ne vaut pas du 1er). `avertissement` : `engagements`,
///   l'engagement touche nomme (`qui`) avec une ligne par ce que le changement entraine pour un envoi parti sur la
///   version d'avant (`consequences`, `engagement::etats::a_refaire`) : un avenant a faire signer, une DPAE a deposer
///   pour une embauche avancee, un bulletin rectificatif, la DSN qui se corrige ; et, pour un contrat au mois dont un
///   terme change dans un mois d'apres son premier, `jour` : la phrase qui dit d'ou il vaut (`a_partir_de`).
///
/// Refus, et rien n'est ecrit : un engagement qui n'est pas valide (il se saisit sur sa carte), importe, d'un mois tenu
/// avant PuppetPaie, d'un exercice clos ; un jour qui n'est pas un jour du contrat dans ce mois ; un changement que la
/// norme ne permet plus de declarer (`crate::regularisation::refus_non_declarable`) ; une saisie qui ne se calcule pas.
///
/// Rend aussi les gestes de la carte apres lui : faite (ecrite, ou rien n'avait change), elle est validee sans
/// brouillon, sur l'ecran ou ses dates l'ont mise ; avertie, rien n'est ecrit et son brouillon reste.
fn modifier_engagement(ctx: &Contexte, (charge, jour): (ChargeModifier, Option<socle::date::Jour>)) -> R<(Modification, GestesDeLaCarte)> {
    let (mois, id) = (charge.mois, charge.engagement.clone());
    let compagnie = &engagement::variables::variables_de_la_compagnie(&ctx.lu);
    crate::mois::avant_d_ecrire(ctx, mois)?;
    match versement_a_l_adresse(ctx, mois, &id)? {
        Some(v) => {
            let carte = v.carte.clone();
            let m = modifier_le_versement(ctx, compagnie, mois, id.clone(), v, charge.confirme)?;
            let gestes = match &m {
                Modification::Faite { mois, engagement, .. } => GestesDeLaCarte::du_versement(*mois, engagement, Some(&carte), false),
                Modification::Avertie { .. } => GestesDeLaCarte::du_versement(mois, &id, Some(&carte), true),
            };
            Ok((m, gestes))
        }
        None => modifier_l_engagement(ctx, compagnie, (charge, jour)),
    }
}

/// `modifier-engagement` sur la carte d'un engagement (`modifier_engagement`), les refus du mois passes ; et les gestes
/// de sa carte apres lui.
fn modifier_l_engagement(ctx: &Contexte, compagnie: &engagement::variables::VariablesDeLaCompagnie, (charge, jour): (ChargeModifier, Option<socle::date::Jour>)) -> R<(Modification, GestesDeLaCarte)> {
    let ChargeModifier { mois, engagement: id, confirme } = charge;
    let o = a_l_adresse(ctx, mois, &id)?;
    if !o.est_valide() {
        return Err(refus(format!(
            "{} : cet engagement n'est pas validé ; il se saisit sur sa carte, puis « Valider l'engagement ». Rien n'est écrit.",
            engagement::etats::qui_de(ctx, &o)
        )));
    }
    let rien = |id: AdresseDeLaCarte| {
        let gestes = GestesDeLaCarte::de(mois, &id, Some(o.carte()), false);
        (Modification::Faite { change: false, mois, engagement: id, phrase: Phrase::fixe("Rien n'a changé : rien n'est écrit.") }, gestes)
    };
    // CE QUI S'ECRIT EST LE BROUILLON DE SA CARTE DE CE MOIS (`engagement::stock::Ecrit::brouillon`) : sans lui, rien n'a
    // change. Une carte a refaire (`engagement::stock::ARefaire`), ou dont une paie ne se lit plus, se valide aussi telle
    // qu'elle se montre.
    let carte = match o.brut.brouillon.as_ref().filter(|b| b.mois == mois) {
        Some(b) => Some(b.carte.clone()),
        None if o.brut.a_refaire.as_ref().is_some_and(|a| a.validee) || engagement::etats::une_page_ne_se_lit_plus(ctx, &o)? => o.vue(mois, &ctx.lu.catalogues)?,
        None => None,
    };
    let Some(carte) = carte else { return Ok(rien(id)) };
    let change_de_salarie = carte.salarie != o.carte().salarie;
    if change_de_salarie {
        pas_celui_d_un_autre(ctx, &o, carte.salarie.as_ref())?;
    }
    // LA MODIFICATION SE FAIT DANS UN BROUILLON DE FICHIERS (`engagement::stock::Brouillon`) : calculee en memoire, elle ne
    // s'ecrit sur le disque que quand elle est faite ; un avertissement a confirmer, un refus : rien n'est ecrit.
    // Ce que versaient ses paies : baissees ou passees a un autre mois, la carte validee demande si c'est deja parti.
    // La paie d'un autre salarie n'est pas la sienne : il ne la rendra pas.
    let versaient = if change_de_salarie { Vec::new() } else { engagement::trop_percu::nets_valides(ctx, &o, mois)? };
    let pas_verse = o.brut.brouillon.as_ref().filter(|b| b.pas_verse).map(|b| b.mois);
    let fichiers = engagement::stock::Brouillon::ouvrir(&ctx.racine);
    let (depuis, ecran, devenu, fichier) = match modifier_puis_revalider(ctx, compagnie, mois, &o, &carte, confirme, jour)? {
        Issue::Ecrite { depuis, ecran, devenu, fichier } => (depuis, ecran, devenu, fichier),
        // Un brouillon que la revalidation trouve sans changement s'efface, seul.
        Issue::Rien => {
            drop(fichiers);
            engagement::stock::poser_le_brouillon(ctx, mois, &id, None)?;
            return Ok(rien(id));
        }
        Issue::Avertir(a) => {
            let phrases = avertissement_en_phrases(&a);
            let gestes = GestesDeLaCarte::de(mois, &id, Some(o.carte()), true);
            return Ok((Modification::Avertie { avertissement: a, phrase: Phrase::fixe("Ce qui est parti le demande : rien n'est écrit sans confirme."), phrases }, gestes));
        }
    };
    let phrase = match (devenu.brut.a_refaire.as_ref(), depuis) {
        (Some(a), _) => socle::phrase!("Engagement enregistré. Il reste : {}", a.dit()),
        (None, Some(j)) => socle::phrase!("Engagement modifié. {}", vaut_a_partir_du(&j)),
        (None, None) => Phrase::fixe("Engagement modifié."),
    };
    // L'ANCIENNETE SE DECIDE DANS LE BROUILLON, avant que rien ne s'ecrive : un refus n'ecrit ni l'engagement ni la fiche.
    let anciennete = match &devenu.carte().salarie {
        Some(cle) => crate::fiches::anciennete_a_l_embauche(ctx, cle, devenu.carte().debut_lu())?,
        None => None,
    };
    let journal = envois::journal::lu(&ctx.racine)?;
    fichiers.ecrire()?;
    // L'engagement est ecrit : un mois dont on ne sait pas lire ou il se corrige pose la question, il ne refuse plus rien.
    let ailleurs = |m| Ok(socle::echec::de_cote(declarations::produire_regularisations::se_corrige_ailleurs(ctx, &journal.departs, m))? == Some(true));
    engagement::trop_percu::garder_les_baisses(ctx, &id.engagement, &versaient, ecran, pas_verse, &ailleurs)?;
    let phrase = avec_l_anciennete(ctx, phrase, anciennete)?;
    // Son numero ne change pas : seul l'ecran qui le montre peut changer.
    let id = AdresseDeLaCarte { mois: ecran, ..id };
    // Le mois de la carte et celui qui recoit l'engagement, s'il change de fichier, sortent de la demo.
    for m in [mois, fichier] {
        crate::accueil::suppression::sortir_de_la_demo(&ctx.racine, m).map_err(|m| m.reclasser(Classe::Disque))?;
    }
    let gestes = GestesDeLaCarte::de(ecran, &id, Some(devenu.carte()), false);
    Ok((Modification::Faite { change: true, mois: ecran, engagement: id, phrase }, gestes))
}

/// UN ENGAGEMENT DONT QUELQUE CHOSE EST PARTI AU NOM DE SON SALARIE ne passe pas a un autre : la DPAE, le contrat signe et
/// la DSN nomment celui-la, sous ce numero (`envois::journal`), et l'autre a besoin des siens. Le refus dit comment
/// faire. Un contrat seulement imprime, pas signe, se jette : rien ne le retient.
fn pas_celui_d_un_autre(ctx: &Contexte, o: &engagement::stock::Objet, autre: Option<&droit::contexte::IdSalarie>) -> R<()> {
    let carte = o.carte();
    let (Some(salarie), Some(numero)) = (carte.salarie.as_ref(), carte.numero.as_ref()) else { return Ok(()) };
    let departs = envois::journal::lu(&ctx.racine)?.departs;
    let declare = departs.de(salarie, numero).iter().any(|d| d.envoi != engagement::departs::Envoi::Contrat);
    let signe = departs.papiers(salarie, numero).iter().any(|p| p.signe.is_some() || p.par_courriel);
    if !declare && !signe {
        return Ok(());
    }
    let pour = match autre {
        Some(s) => ctx.nomme(s),
        None => "l'autre salarié".to_string(),
    };
    Err(refus(format!(
        "Cet engagement est celui de {0} : sa DPAE, son contrat ou sa DSN sont déjà partis à son nom. Rien n'est écrit. Annulez la modification, retirez l'engagement de {0} s'il n'a pas lieu, puis ajoutez un engagement pour {1}.",
        ctx.nomme(salarie),
        pour
    )))
}

/// Ce que rend « Annuler » : la carte (l'ecran de `mois`, son adresse), telle qu'elle est validee, et la phrase ; et
/// ses gestes, sans brouillon, que la route rend avec elle (`AvecLaCarte`).
#[derive(Debug, Serialize)]
struct Annulation {
    mois: Mois,
    engagement: AdresseDeLaCarte,
    phrase: Phrase,
    #[serde(skip)]
    gestes: GestesDeLaCarte,
}

impl Dite for Annulation {
    fn phrase(&self) -> Option<&Phrase> {
        Some(&self.phrase)
    }
}

/// « ANNULER » SUR UNE CARTE VALIDEE QU'ON MODIFIE : son brouillon s'efface (`crate::mois::effacer_le_brouillon`), la
/// carte validee reste telle qu'elle est ; sans brouillon, rien ne change. Refus : une carte en saisie.
fn annuler_modification(ctx: &Contexte, c: ChargeAnnuler) -> R<Annulation> {
    let ChargeAnnuler { mois, engagement } = c;
    let (efface, gestes) = crate::mois::effacer_le_brouillon(ctx, mois, &engagement)?;
    let phrase = Phrase::fixe(if efface { "Modification annulée : la carte reste telle qu'elle est validée." } else { crate::enveloppe::RIEN_N_A_CHANGE });
    Ok(Annulation { mois, engagement, phrase, gestes })
}

/// « MODIFIER L'ENGAGEMENT » SUR LA CARTE D'UN VERSEMENT DE RAPPELS D'UN CONTRAT FINI (`v`, d'adresse `id`) : sa carte
/// modifiee de ce mois (`Versement::brouillon`, posee par `enregistrer-saisie`) prend sa place, puis le versement repasse en saisie, s'ecrit et
/// se revalide, d'un geste, dans un brouillon de fichiers. Comme une paie, ce qu'une DSN en a emporte reste declare
/// (`engagement::etats::modifier_le_versement`) et la correction suit le chemin de toute correction : un versement deja
/// declare avertit d'abord, avec ce qui arrive a la DSN de son mois (`la_dsn_qui_change`). Refus, rien d'ecrit : un
/// versement en saisie (il se valide), une carte qui ne verse plus seulement des rappels de ce contrat, un calcul qui
/// refuse.
fn modifier_le_versement(ctx: &Contexte, compagnie: &engagement::variables::VariablesDeLaCompagnie, mois: Mois, id: AdresseDeLaCarte, v: engagement::etats::CarteDeVersement, confirme: bool) -> R<Modification> {
    let qui = crate::mois::qui_de_la_carte(ctx, &v.carte);
    if v.versement.valide.is_none() {
        return Err(refus(format!("{} : cet engagement n'est pas validé ; il se saisit sur sa carte, puis « Valider l'engagement ». Rien n'est écrit.", qui)));
    }
    let rien = |id: AdresseDeLaCarte| Modification::Faite { change: false, mois, engagement: id, phrase: Phrase::fixe("Rien n'a changé : rien n'est écrit.") };
    // Ce qui s'ecrit est le brouillon de sa carte (`engagement::rappel::Versement::brouillon`) ; sans lui, rien n'a change.
    let Some(carte) = v.versement.brouillon.as_ref().filter(|b| b.mois == mois) else { return Ok(rien(id)) };
    let apres = engagement::etats::avec_les_contrats_vises(ctx, mois, &carte.carte, None)?;
    // Le versement n'ecrit que ses lignes et sa date de paiement (`ecrire_le_versement`) : rien d'autre ne le change.
    if apres.lignes() == v.carte.lignes() && apres.date_paiement == v.carte.date_paiement {
        engagement::etats::poser_le_brouillon_du_versement(ctx, &v.salarie, &v.numero, mois, None)?;
        return Ok(rien(id));
    }
    if engagement::etats::versement_de_la_carte(ctx, mois, &apres)?.as_ref() != Some(&v.numero) {
        return Err(refus(format!(
            "{} : la carte ne porte que des rappels de salaire du contrat n° {} ; un autre engagement se saisit sur une carte neuve. Rien n'est écrit.",
            qui, v.numero
        )));
    }
    let departs = envois::journal::lu(&ctx.racine).map(|j| j.departs)?;
    if !confirme && engagement::etats::versement_declare(ctx, &v.salarie, &v.numero, mois, &departs)? {
        let mut m = crate::etapes::Moteur::nouveau(ctx, compagnie);
        let touche = Touche { qui, consequences: vec![la_dsn_qui_change(&mut m, ctx, mois)?] };
        let a = avertir(vec![touche], None);
        let phrases = avertissement_en_phrases(&a);
        return Ok(Modification::Avertie { avertissement: a, phrase: Phrase::fixe("Ce qui est parti le demande : rien n'est écrit sans confirme."), phrases });
    }
    let brouillon = engagement::stock::Brouillon::ouvrir(&ctx.racine);
    engagement::etats::modifier_le_versement(ctx, &v.salarie, &v.numero, mois, &departs)?;
    engagement::etats::ecrire_le_versement(ctx, &v.salarie, &v.numero, mois, apres.lignes().to_vec(), apres.date_paiement).map_err(|e| e.reclasser(Classe::Refuse))?;
    engagement::etats::valider_le_versement(ctx, compagnie, &v.salarie, &v.numero, mois).map_err(|e| e.reclasser(Classe::Refuse))?;
    brouillon.ecrire()?;
    Ok(Modification::Faite { change: true, mois, engagement: id, phrase: Phrase::fixe("Engagement modifié.") })
}

/// Ce que la modification a donne.
enum Issue {
    /// Rien n'a change.
    Rien,
    /// Ce qui est parti le demande : l'avertissement, a confirmer.
    Avertir(Avertissement),
    /// Ecrite : l'engagement revalide (`devenu`) ; le jour d'ou vaut un terme qu'elle change dans un mois d'apres le
    /// premier (`depuis`) ; l'ecran qui le montre (`engagement::stock::poser_la_saisie`) ; le mois du fichier qui le
    /// porte (`fichier`).
    Ecrite { depuis: Option<socle::date::Jour>, ecran: Mois, devenu: Objet, fichier: Mois },
}

/// « Ce qui change vaut à partir du 01/09/2026… » : un terme change du jour `j` au changement suivant ; un montant d'un
/// seul mois est un fait du mois.
fn vaut_a_partir_du(j: &socle::date::Jour) -> String {
    format!(
        "Ce qui change vaut à partir du {}, jusqu'au prochain changement ; un montant d'un seul mois se dit en prime.",
        j.jj_mm_aaaa()
    )
}

/// LE JOUR D'OU VAUT UN TERME que la carte de `mois` change dans un contrat paye au mois, `o` avant et `devenu` apres : le
/// dernier changement date de ce mois, s'il n'etait pas deja ecrit. `None` : la carte ne change aucun terme a ce mois
/// (le premier mois du contrat dit ses termes de son debut).
fn a_partir_de(o: &engagement::stock::Objet, devenu: &engagement::stock::Objet, mois: Mois) -> R<Option<socle::date::Jour>> {
    if !devenu.mensuel()? {
        return Ok(None);
    }
    let du_mois = |x: &engagement::stock::Objet| -> Vec<engagement::stock::Avenant> {
        x.avenants().iter().filter(|a| a.depuis.mois_civil() == mois).cloned().collect()
    };
    let apres = du_mois(devenu);
    Ok((apres != du_mois(o)).then(|| apres.iter().map(|a| a.depuis).max()).flatten())
}

/// La modification elle-meme, dans le brouillon de fichiers ouvert : l'engagement `o`, montre a l'ecran de `lu`, se
/// rouvre, prend `carte`, le brouillon de sa carte de ce mois, et se revalide. Ce qu'elle rend dit si elle s'ecrit
/// (`Issue::Ecrite`).
#[allow(clippy::too_many_arguments)]
fn modifier_puis_revalider(ctx: &Contexte, compagnie: &engagement::variables::VariablesDeLaCompagnie, lu: Mois, o: &Objet, carte: &engagement::saisie::Carte, confirme: bool, jour: Option<socle::date::Jour>) -> R<Issue> {
    let stock = engagement::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?;
    // L'engagement vit au mois que ses dates disent (`engagement::stock::Stock::ou_vit`) : le mois qui le recoit passe les refus
    // du mois de la carte avant que rien ne s'ecrive (`refuser_au_mois_qui_le_recoit`) ; il se relit et se revalide sur
    // l'ecran qui le montre, celui de la carte ou celui ou ses dates l'ont fait passer. Il passe dans le fichier d'un
    // autre mois quand ses dates ont change de mois, ou qu'un moteur d'avant l'avait laisse dans le fichier de son ancien
    // mois (`engagement::stock::PlaceEcrite`).
    let vers = stock.ou_vit(o, lu, carte);
    if vers != o.place.fichier {
        crate::mois::refuser_au_mois_qui_le_recoit(ctx, lu, Some(o.place.fichier), vers)?;
    }
    // Rouvert, il s'ecrit a sa place (`engagement::stock::ecrire_a_sa_place`), puis prend la carte.
    let rouvert = engagement::etats::modifier(ctx, o.clone())?;
    let (ecran, devenu) = engagement::stock::poser_la_saisie(ctx, lu, rouvert.objet, carte, jour).map_err(|e| e.reclasser(Classe::Refuse))?;
    let passe = devenu.place.fichier != o.place.fichier;
    if !passe && !engagement::etats::a_revalider_rouvert(ctx, &devenu)? {
        return Ok(Issue::Rien);
    }
    let departs = envois::journal::lu(&ctx.racine).map(|j| j.departs)?;
    let depuis = a_partir_de(o, &devenu, lu)?;
    let mut m = crate::etapes::Moteur::nouveau(ctx, compagnie);
    if let Some(texte) = crate::regularisation::refus_non_declarable(&mut m, ctx, o, &devenu, &departs)? {
        return Err(erreur(Classe::ModificationNonDeclarable, texte));
    }
    let k = engagement::etats::rang_dans(ctx, &devenu, ecran)?;
    // UNE CARTE A REFAIRE NE SE DIT COMPLETE, A SON PREMIER MOIS, QUE SI ELLE SE LIT : ses paies peuvent attendre une autre carte du salarie, ce
    // qui lui manque se dit a elle, tout de suite.
    if devenu.brut.a_refaire.is_some() && ecran == devenu.premier_mois() {
        if let Some(seule) = devenu.vue(ecran, &ctx.lu.catalogues)? {
            let elle = engagement::saisie::VueDuMois { engagements: vec![seule], ..engagement::saisie::VueDuMois::vide(ecran) };
            engagement::lue_sans_paie(ctx, compagnie, &elle).map_err(|e| e.reformuler(|p| format!("{} : {}", engagement::etats::qui_de(ctx, &devenu), p)))?;
        }
    }
    // Celles du meme salarie qui n'attendaient que cette carte pour se recalculer.
    let suivent = match devenu.brut.a_refaire {
        Some(_) => engagement::etats::autres_a_refaire(ctx, &devenu, true)?,
        None => Vec::new(),
    };
    let v = engagement::etats::valider(ctx, compagnie, ecran, devenu.clone(), &departs).map_err(|m| {
        match engagement::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues).and_then(|s| s.vue_du_mois(ecran)) {
            Ok(Some(data)) => crate::mois::refus_du_calcul_de(ctx, compagnie, &data, k, m),
            Ok(None) => m,
            Err(lu) => lu,
        }
    })?;
    // L'AVERTISSEMENT : l'engagement touche, nomme (`qui`), une ligne par ce que le changement entraine pour lui, et le
    // jour d'ou vaut un terme change, qui se dit quand ce n'est pas le 1er.
    let mut lignes = ce_que_le_changement_entraine(ctx, compagnie, &v, &departs)?;
    lignes.extend(match &o.brut.a_refaire {
        Some(a) => a.a_confirmer(v.objet(), ecran)?,
        None => None,
    });
    let mut touches = vec![Touche { qui: engagement::etats::qui_de(ctx, v.objet()), consequences: lignes }];
    if v.objet().brut.a_refaire.is_none() {
        for x in engagement::etats::valides_maintenant(ctx, &suivent)? {
            touches.push(Touche { qui: engagement::etats::qui_de(ctx, x.objet()), consequences: ce_que_le_changement_entraine(ctx, compagnie, &x, &departs)? });
        }
    }
    touches.retain(|t| !t.consequences.is_empty());
    if !confirme && !touches.is_empty() {
        return Ok(Issue::Avertir(avertir(touches, depuis)));
    }
    let fichier = devenu.fichier;
    Ok(Issue::Ecrite { depuis, ecran, devenu: v.objet().clone(), fichier })
}

/// L'avertissement d'une modification en phrases : ce que le changement entraine pour chaque engagement touche, puis
/// d'ou vaut un terme change (`jour`).
fn avertissement_en_phrases(a: &Avertissement) -> Vec<String> {
    let mut lignes: Vec<String> = a.encarts.iter().map(crate::Encart::en_ligne).collect();
    if let Some(j) = &a.jour {
        lignes.push(format!("{} (jour : un autre jour du mois)", j.dit));
    }
    lignes
}

/// Ce qu'un contrat signe que le changement modifie entraine.
const UN_AVENANT: &str = "un avenant à faire signer";

/// Ce qu'un contrat parti pas signe que le changement modifie entraine : il se refait (`ARefaire::Contrat`).
const LE_CONTRAT_A_REFAIRE: &str = "le contrat à refaire signer : le nouveau annule et remplace celui qui est parti";

/// CE QUE LE CHANGEMENT ENTRAINE, une ligne par consequence, pour l'engagement revalide `v` : chaque envoi parti sur une
/// version qui n'est plus la sienne (`engagement::etats::a_refaire`). Une embauche reportee ne refait pas la DPAE
/// (`crate::regularisation::dpae_d_une_date_changee`).
pub(crate) fn ce_que_le_changement_entraine(ctx: &Contexte, compagnie: &engagement::variables::VariablesDeLaCompagnie, v: &engagement::etats::Valide, departs: &engagement::departs::Departs) -> R<Vec<String>> {
    use engagement::etats::ARefaire;
    let presente = v
        .objet()
        .brut
        .valide
        .as_ref()
        .and_then(|x| x.saisie.as_ref())
        .and_then(|s| s.carte.debut_lu())
        .ok_or_else(|| erreur(Classe::DefautDuLogiciel, socle::du_logiciel!("L'engagement revalidé n'a pas sa saisie.")))?;

    let mut m = crate::etapes::Moteur::nouveau(ctx, compagnie);
    let mut out = Vec::new();
    for a in engagement::etats::a_refaire(ctx, compagnie, v, departs)? {
        match a {
            ARefaire::Avenant { .. } => out.push(UN_AVENANT.to_string()),
            ARefaire::Contrat { .. } => out.push(LE_CONTRAT_A_REFAIRE.to_string()),
            ARefaire::Dpae { debut_declare, .. } => {
                let avant = debut_declare.ok_or_else(|| erreur(Classe::DefautDuLogiciel, socle::du_logiciel!("La DPAE partie n'a pas sa date d'embauche.")))?;
                let (rien_a_refaire, phrase) = crate::regularisation::dpae_d_une_date_changee(avant, presente)?;
                if !rien_a_refaire {
                    out.push(phrase);
                }
            }
            ARefaire::Bulletin { mois, .. } => out.push(un_bulletin_rectificatif(mois)),
            ARefaire::Dsn { mois, .. } => {
                let sort = crate::regularisation::modification_de_l_engagement(&mut m, ctx, mois)?;
                // Une DSN qui ne se remplace plus ne se corrige que de ce que la suivante porte : un prelevement a la source
                // ou un libelle d'emploi qui change seul n'y est pas, et rien ne s'annonce.
                let se_corrige = matches!(sort, Some(crate::regularisation::DsnDeposee::Corrigee { .. }));
                if !se_corrige || engagement::etats::correction_est_due(ctx, v, departs, mois, None)? {
                    out.push(la_dsn_en_phrase(mois, sort));
                }
            }
        }
    }
    Ok(out)
}

/// « un bulletin rectificatif de janvier 2026 » : la paie partie de `mois` se refait.
fn un_bulletin_rectificatif(mois: Mois) -> String {
    format!("un bulletin rectificatif {}", crate::regularisation::de_mois_en_clair(mois))
}

/// Ce qui arrive a la DSN deposee de `mois` quand sa paie change, comme toute modification d'un mois declare
/// (`crate::regularisation::modification_de_l_engagement`), en phrase.
fn la_dsn_qui_change(m: &mut crate::etapes::Moteur, ctx: &Contexte, mois: Mois) -> R<String> {
    Ok(la_dsn_en_phrase(mois, crate::regularisation::modification_de_l_engagement(m, ctx, mois)?))
}

/// `sort` : un annule-et-remplace jusqu'a la limite, ensuite la correction dans la DSN qui porte
/// (`compagnie::etat_dsn::dsn_qui_porte`).
fn la_dsn_en_phrase(mois: Mois, sort: Option<crate::regularisation::DsnDeposee>) -> String {
    use crate::regularisation::{de_mois_en_clair, DsnDeposee};
    let de = de_mois_en_clair(mois);
    match sort {
        Some(DsnDeposee::Corrigee { porteur }) => {
            format!("la correction dans la DSN {} (celle {}, déposée, ne se remplace plus)", de_mois_en_clair(porteur), de)
        }
        Some(DsnDeposee::Remplacee { limite }) => {
            format!("un annule-et-remplace de la DSN {}, admis jusqu'au {} {}", de, limite.jj_mm_aaaa(), socle::paris::HeureDuJour::MINUIT.dite())
        }
        None => format!("la DSN {} à corriger", de),
    }
}

// ------------------------------------------------------------------ retirer-engagement

/// « Retirer cet engagement » : la carte se designe par son adresse (`engagement`, que le moteur lui a rendue) ; seul
/// l'engagement qu'elle nomme se lit.
/// Tant que rien n'est parti de lui, l'engagement se supprime, meme valide, et rend son numero
/// (`engagement::etats::supprimer`). Des qu'un envoi est parti, la route avertit sans rien ecrire (`avertissement` : ce
/// qui est parti) ; renvoyee avec `confirme`, l'engagement devient non actif (`engagement::etats::desactiver`) et la
/// phrase dit ce que cela rend a faire (la DSN d'un mois a corriger). Rien ne part de lui-meme.
///
/// Rend aussi les gestes de la carte quand elle reste a l'ecran (avertie, rien n'est ecrit), tels qu'ils etaient ;
/// aucun quand elle n'y est plus (retiree, ou non active).
fn retirer_engagement(ctx: &Contexte, charge: ChargeRetirer) -> R<(Retrait, Option<GestesDeLaCarte>)> {
    let mois = charge.mois;
    crate::mois::avant_d_ecrire(ctx, mois)?;
    // Le versement de rappels d'un contrat fini s'efface tant que rien ne l'a valide ni declare
    // (`engagement::etats::retirer_le_versement`) ; sinon il se modifie, son montant a zero.
    if let Some(v) = versement_a_l_adresse(ctx, mois, &charge.engagement)? {
        let brouillon = engagement::stock::Brouillon::ouvrir(&ctx.racine);
        engagement::etats::retirer_le_versement(ctx, &v.salarie, &v.numero, mois).map_err(|m| m.reclasser(Classe::Refuse))?;
        brouillon.ecrire()?;
        return Ok((Retrait { phrase: Phrase::fixe("Engagement retiré."), avertissement: None }, None));
    }
    let o = a_l_adresse(ctx, mois, &charge.engagement)?;
    let departs = envois::journal::lu(&ctx.racine).map(|j| j.departs)?;
    if !charge.confirme {
        let parti = !engagement::etats::ce_qui_est_parti(&o, &departs).is_empty();
        return match engagement::etats::supprimer(ctx, &o, &departs) {
            Ok(()) => Ok((Retrait { phrase: Phrase::fixe("Engagement retiré."), avertissement: None }, None)),
            Err(m) if parti => Ok((
                Retrait {
                    phrase: socle::phrase!("{}", m.phrase),
                    avertissement: Some(Avertissement {
                        titre: "Retirer cet engagement ?".into(),
                        encarts: vec![crate::Encart::de(socle::ecran::EtatDEcran::AFaire, "", m.phrase)],
                        jour: None,
                        non: "Garder l'engagement".into(),
                        oui: "Le rendre non actif".into(),
                        cle: crate::declaration::cle!(ChargeRetirer, confirme).into(),
                        mot_de_passe: None,
                        non_refait: false,
                    }),
                },
                Some(GestesDeLaCarte::de_l_engagement(mois, &charge.engagement, &o)),
            )),
            Err(m) => Err(m),
        };
    }
    let n = engagement::etats::desactiver(ctx, o, &departs)?;
    let a_faire = a_faire_en_phrases(&n.a_refaire(&departs));
    let mut dit = vec!["Engagement non actif.".to_string()];
    if !a_faire.is_empty() {
        dit.push(format!("À faire : {}.", a_faire.join(", ")));
    }
    // La DPAE partie reste a l'Urssaf : une autre DPAE n'en annule aucune (`NonActif::a_refaire` dit le texte).
    if n.dpae_partie(&departs) {
        dit.push("Sa DPAE reste à l'Urssaf : le logiciel ne peut pas l'annuler.".to_string());
    }
    Ok((Retrait { phrase: socle::phrase!("{}", dit.join(" ")), avertissement: None }, None))
}

/// Ce qu'un engagement non actif rend a faire, en phrases pour l'ecran.
pub(crate) fn a_faire_en_phrases(a: &[engagement::etats::ARefaire]) -> Vec<String> {
    use engagement::etats::ARefaire;
    a.iter()
        .filter_map(|x| match x {
            ARefaire::Dsn { mois, .. } => Some(format!("DSN {} à corriger", socle::texte::de(&mois.libelle(socle::mois::Graphie::Accentuee)))),
            _ => None,
        })
        .collect()
}
