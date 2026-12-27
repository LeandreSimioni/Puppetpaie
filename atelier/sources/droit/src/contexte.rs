//! Les donnees de la compagnie, lues une fois a une date : les fiches (entreprise, etablissements, salaries,
//! spectacles), l'effectif, et le bareme de l'annee empile (le socle livre, la convention, la surcouche de la
//! compagnie) puis lu a la date.
//!
//! Les fiches et le bareme se lisent par leurs formes (`fiche`, `forme_bareme`). Un refus est une `String`.

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex, OnceLock};
use std::path::PathBuf;

use indexmap::IndexMap;

use crate::code_cotisation::CleDeCotisationDsn;
use crate::fiche::{ChampsEntreprise, Idcc, Lue, ChampsSpectacle, Datee, Etablissement, FicheEntrepriseDatee, FicheSalarie, FicheSalarieDatee, FicheSpectacleDatee, Salaries, Spectacle, Spectacles, TauxAtmp};
use crate::forme_bareme::{CotisationDsn, CotisationModifiee, CoucheConvention, CoucheNature, IdDeCotisation, NatureModifiee, ParametresDeLaReduction, Pile, Rubrique, RubriqueModifiee, Surcouche};
use crate::bareme::VersementMobiliteDit;
use socle::echec::Lieu;
use socle::grandeurs::MontantUnitaire;
use socle::valeur_de_texte::Borne;

use socle::date::{repr_texte, Duree, Jour, Periode};
use socle::fichiers::{CheminRelatif, NomDeFichier};
use socle::mois::{Annee, Mois};
use socle::echec::{Echec, R};
use socle::texte::cle_recherche;

/// Le dossier des gabarits de la compagnie (son identite : `gabarits/identite/`), sous sa racine.
pub const GABARITS: NomDeFichier = NomDeFichier::du_moteur("gabarits");

/// Le bareme livre, une suite de valeurs datees (`forme_bareme::datee::suite`), sous `donnees/`.
pub const BAREME: CheminRelatif = CheminRelatif::du_moteur("bareme.json");

// ------------------------------------------------------------ les petits outils

// ------------------------------------------------- la recherche floue

/// La distance de Levenshtein, sur les caracteres.
fn levenshtein(a: &str, b: &str) -> usize {
    if a == b {
        return 0;
    }
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut prec: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.iter().enumerate() {
        let mut cour = vec![i + 1];
        for (j, cb) in b.iter().enumerate() {
            cour.push((prec[j + 1] + 1).min(cour[j] + 1).min(prec[j] + usize::from(ca != cb)));
        }
        prec = cour;
    }
    prec[b.len()]
}

// ------------------------------------------------------------ les fiches

// ------------------------------------------------- la configuration datee (`fiche::dater`)

/// LES AUTRES ETABLISSEMENTS OUVERTS UN JOUR AU MOINS de la `periode` (la fiche Employeur datee : `etablissements`
/// est la liste de ceux qui sont ouverts, une version par ouverture, modification ou fermeture), chacun dans sa derniere
/// valeur de la periode. Un etablissement ferme en cours de mois a encore sa DSN de ce mois. `None` : la fiche n'en dit
/// rien.
pub fn etablissements_entre(liste: Option<&[Datee<Vec<Etablissement>>]>, periode: &Periode) -> Option<Vec<Etablissement>> {
    let (debut, fin) = (&periode.debut(), &periode.fin());
    let liste = liste?;
    let versions = crate::fiche::valeurs_datees(liste);
    let mut ordre: Vec<Option<String>> = Vec::new();
    let mut vus: HashMap<Option<String>, Etablissement> = HashMap::new();
    for (i, v) in versions.iter().enumerate() {
        let jusqu_a = versions.get(i + 1).and_then(|w| w.depuis);
        let commence_avant_la_fin = v.depuis.is_none_or(|j| j <= *fin);
        let finit_apres_le_debut = jusqu_a.is_none_or(|j| j > *debut);
        if !(commence_avant_la_fin && finit_apres_le_debut) {
            continue;
        }
        for e in v.valeur.dite().into_iter().flatten() {
            let nic = e.nic.en_texte();
            if !vus.contains_key(&nic) {
                ordre.push(nic.clone());
            }
            vus.insert(nic, e.clone());
        }
    }
    Some(ordre.into_iter().filter_map(|n| vus.remove(&n)).collect())
}

/// L'HISTOIRE DES AUTRES ETABLISSEMENTS : chacun dans sa derniere valeur, et le dernier jour ou il etait ouvert s'il est
/// ferme (la veille de la premiere version qui ne le porte plus).
pub fn histoire_des_etablissements(liste: Option<&[Datee<Vec<Etablissement>>]>) -> R<Vec<(Etablissement, Option<Jour>)>> {
    let versions: Vec<&Datee<Vec<Etablissement>>> = liste.into_iter().flat_map(crate::fiche::valeurs_datees).collect();
    let mut ordre: Vec<Option<String>> = Vec::new();
    let mut vus: HashMap<Option<String>, (Etablissement, Option<Jour>)> = HashMap::new();
    for (i, v) in versions.iter().enumerate() {
        let ouverts: Vec<&Etablissement> = v.valeur.dite().into_iter().flatten().collect();
        let presents: Vec<Option<&str>> = ouverts.iter().map(|e| e.nic.portee()).collect();
        for e in ouverts {
            let nic = e.nic.en_texte();
            if !vus.contains_key(&nic) {
                ordre.push(nic.clone());
            }
            vus.insert(nic, ((*e).clone(), None));
        }
        if i > 0 {
            if let Some(j) = v.depuis {
                for (nic, (_, ferme)) in vus.iter_mut() {
                    if !presents.contains(&nic.as_deref()) && ferme.is_none() {
                        *ferme = Some(j.veille()?);
                    }
                }
            }
        }
    }
    Ok(ordre.into_iter().filter_map(|n| vus.remove(&n)).collect())
}

// ------------------------------------------------ l'effectif

crate::natures::codes_fermes! {
    /// LE TYPE D'UN PARAMETRE NEOReS (`RO.B008.R001`) : l'effectif qu'un compte rendu de nature 118 communique, et la cle
    /// d'un effectif de `config/effectifs.json`. La table que net-entreprises sert
    /// (`atelier/reference/sources/neores/gip-mds-neores-table-types-de-parametres-20230703.csv`) : A01 a A05, A07, tous
    /// du compte rendu 118 « Effectifs ».
    TypeDeParametreNeores, "Type de paramètre NEOReS (RO.B008.R001)", texte "table des types de paramètres NEOReS (gip-mds-neores-table-types-de-parametres-20230703.csv), l. 2-7" {
        /// L'effectif de securite sociale (art. L. 130-1 CSS), celui des seuils de cotisation.
        EffectifMoyen = "A01",
        EffectifBoeth = "A02",
        EffectifEcap = "A03",
        EffectifOeth = "A04",
        EffectifCsaCfip = "A05",
        EffectifCsa = "A07",
    }
}

impl TypeDeParametreNeores {
    /// Son libelle, celui de la table.
    pub fn libelle(self) -> &'static str {
        match self {
            TypeDeParametreNeores::EffectifMoyen => "effectif moyen annuel (niveau entreprise)",
            TypeDeParametreNeores::EffectifBoeth => "effectif moyen BOETH annuel (niveau entreprise)",
            TypeDeParametreNeores::EffectifEcap => "effectif moyen ECAP annuel (niveau entreprise)",
            TypeDeParametreNeores::EffectifOeth => "effectif moyen d'assujettissement OETH annuel (niveau entreprise)",
            TypeDeParametreNeores::EffectifCsaCfip => "effectif moyen CSA CFIP annuel (niveau entreprise)",
            TypeDeParametreNeores::EffectifCsa => "effectif moyen CSA annuel (niveau entreprise)",
        }
    }
}

/// Les effectifs A01 connus, par annee civile (`config/effectifs.json`) : ceux que l'Urssaf renvoie en compte rendu de
/// nature 118, que le releve des retours y ecrit, ceux que la compagnie dit pour une annee sans 118
/// (`envois::releve_retours::poser_effectif`), qu'un 118 de la meme annee remplace, et ceux que les paies reprises d'un
/// ancien logiciel donnent (`EffectifEcrit::repris_le`).
///
/// Effectifs par année : les effectifs annuels A01 de la compagnie, et ce qui s'en lit : les seuils, le CSE, cinquante
/// salariés ; les effectifs que l'Urssaf calcule, chacun une grandeur `Effectif`. Ceux que la compagnie dit, et ceux
/// que les paies reprises d'un ancien logiciel donnent (`engagement::effectif_repris::effectifs_repris`, écrits à
/// l'import avec leur date, `repris_le`) quand ni l'Urssaf ni la compagnie ne disent l'année ; chacun dit d'où il vient
/// (`ProvenanceDeLEffectif`). Leur fichier, `config/effectifs.json`, a une seule forme,
/// `droit::contexte::FichierEffectifs` (par `Annee`, puis par `TypeDeParametreNeores`, un `EffectifEcrit`), lue par
/// `mur::effectifs_lus` seule, une fois par geste, et rendue par `Contexte::effectifs_ecrits` (l'effectif A01, la CSA
/// et l'OETH, le relevé des retours), écrite par `envois::releve_retours` seul.
#[derive(Debug, Clone, PartialEq)]
pub struct EffectifsParAnnee {
    pub annees: BTreeMap<Annee, socle::grandeurs::Effectif>,
    /// L'annee de la premiere embauche (fiche Employeur) : avant elle, zero.
    pub premiere_embauche: Option<Annee>,
    /// La fiche dit la compagnie d'au moins cinquante salaries (`cinquante_salaries_et_plus`, une compagnie qui emploie des
    /// permanents) : sans elle, aucun seuil de cinquante et plus n'est atteint, et l'effectif ne se lit pas pour eux.
    pub cinquante_salaries: bool,
}

/// LA CLE DE LA REPRESENTATION DU PERSONNEL (`fiche::Piece::Cse`) : seul l'effectif de la compagnie la donne
/// (`EffectifsParAnnee::cse`), quand un comite social et economique peut exister a l'annee lue. Il ne se met en place qu'a partir
/// de onze salaries atteints douze mois consecutifs (C. trav. L2311-2,
/// `atelier/reference/sources/code-du-travail/xml/L2311-2.xml`) ; elu, il dure le mandat de ses membres, quatre ans
/// (L2314-33), deux a quatre par accord (L2314-34), et ne disparait qu'a son terme, si l'effectif est reste sous onze
/// salaries douze mois consecutifs (L2313-10 : « l'instance n'est pas renouvelée »).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnCsePossible(());

/// LA CLE DE CE QUI NE VAUT QU'A PARTIR DE CINQUANTE SALARIES (l'exemption de la CASC-SVP, 3090, art. 4.22 B :
/// `fiche::ChampsEntreprise::exemption_casc`) : seul l'effectif la donne (`EffectifsParAnnee::cinquante`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CinquanteSalaries(());

/// La case est-elle cochee ? Elle est rangee avec les cases d'une compagnie qui emploie des permanents, la seule voie
/// vers cinquante salaries (`fiche::EmploieDesPermanents`) : une compagnie d'intermittents ne la voit pas, et un seuil
/// de cinquante et plus ne l'atteint pas.
pub fn cinquante_salaries_et_plus(fiche: &ChampsEntreprise) -> bool {
    fiche.avec_permanents().is_some_and(|cle| fiche.avec_permanents.ouvrir(&cle).cinquante_salaries_et_plus.oui())
}

/// LE FICHIER DES EFFECTIFS (`config/effectifs.json`), sa seule forme : les effectifs par annee civile et par code, ceux
/// que l'Urssaf renvoie en 118 (`calcule_le`, `source`), ceux que la compagnie a dits (`dit_le`) et ceux que les paies
/// reprises d'un ancien logiciel donnent (`repris_le`). Ecrit par `envois::releve_retours` seul ; lu par
/// `mur::effectifs_lus` seule.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FichierEffectifs {
    /// Ce que le fichier dit de lui-meme.
    pub quoi: String,
    /// Les effectifs par annee, puis par code.
    pub annees: BTreeMap<Annee, BTreeMap<TypeDeParametreNeores, EffectifEcrit>>,
}

/// UN EFFECTIF ECRIT : celui qu'un 118 a calcule (`calcule_le`, `source` : le jour du calcul, l'archive du compte rendu),
/// celui que la compagnie a dit (`dit_le`), ou celui que les paies reprises d'un ancien logiciel donnent (`repris_le` :
/// le jour de l'import, `engagement::effectif_repris`). Un 118 de la meme annee remplace les deux autres, ce que la
/// compagnie dit remplace celui des paies reprises ; un seul des deux jours s'ecrit (`provenance`).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EffectifEcrit {
    #[serde(serialize_with = "socle::grandeurs::ecrit::nombre_json::serialize", deserialize_with = "socle::grandeurs::lu::court::deserialize")]
    pub valeur: socle::grandeurs::Effectif,
    #[serde(default, skip_serializing_if = "Option::is_none", with = "socle::paris::ecrit::seconde::option")]
    pub calcule_le: Option<socle::paris::Moment>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<CheminRelatif>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dit_le: Option<Jour>,
    /// Un fichier ecrit avant les effectifs repris n'en a pas.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repris_le: Option<Jour>,
}

/// D'OU VIENT UN EFFECTIF ECRIT : l'Urssaf (un compte rendu 118), la compagnie (la route `effectif`), ou les paies
/// reprises d'un ancien logiciel (l'import). Une liste du logiciel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProvenanceDeLEffectif {
    Urssaf,
    Compagnie,
    PaiesReprises,
}

impl ProvenanceDeLEffectif {
    /// Ce que la phrase dit apres « d'après ».
    pub fn d_apres(self) -> &'static str {
        match self {
            ProvenanceDeLEffectif::Urssaf => "l'Urssaf",
            ProvenanceDeLEffectif::Compagnie => "la compagnie",
            ProvenanceDeLEffectif::PaiesReprises => "les paies reprises",
        }
    }
}

impl EffectifEcrit {
    /// D'ou il vient : le jour ou les paies reprises l'ont donne, ou celui ou la compagnie l'a dit ; ni l'un ni l'autre,
    /// un 118.
    pub fn provenance(&self) -> ProvenanceDeLEffectif {
        match (self.repris_le, self.dit_le) {
            (Some(_), _) => ProvenanceDeLEffectif::PaiesReprises,
            (None, Some(_)) => ProvenanceDeLEffectif::Compagnie,
            (None, None) => ProvenanceDeLEffectif::Urssaf,
        }
    }
}

impl FichierEffectifs {
    /// L'effectif du code `code` pour l'annee `annee`, s'il est ecrit.
    pub fn du_118(&self, annee: Annee, code: TypeDeParametreNeores) -> Option<socle::grandeurs::Effectif> {
        self.annees.get(&annee).and_then(|c| c.get(&code)).map(|e| e.valeur)
    }

    /// D'ou vient l'effectif A01 ecrit pour `annee`, s'il l'est.
    pub fn provenance(&self, annee: Annee) -> Option<ProvenanceDeLEffectif> {
        self.annees.get(&annee).and_then(|c| c.get(&TypeDeParametreNeores::EffectifMoyen)).map(EffectifEcrit::provenance)
    }
}

impl EffectifsParAnnee {
    /// L'effectif de la compagnie tel que ses effectifs ecrits `ecrits` (`config/effectifs.json`, aucun s'il n'existe
    /// pas) et la fiche Employeur `fiche` le disent.
    pub fn des_effectifs(ecrits: Option<&FichierEffectifs>, fiche: &ChampsEntreprise) -> EffectifsParAnnee {
        let mut annees = BTreeMap::new();
        for (an, codes) in ecrits.into_iter().flat_map(|f| f.annees.iter()) {
            if let Some(a01) = codes.get(&TypeDeParametreNeores::EffectifMoyen) {
                annees.insert(*an, a01.valeur);
            }
        }
        EffectifsParAnnee {
            annees,
            premiere_embauche: fiche.premiere_embauche.dite().map(Jour::annee),
            cinquante_salaries: cinquante_salaries_et_plus(fiche),
        }
    }

    pub fn annee(&self, a: Annee) -> Option<socle::grandeurs::Effectif> {
        if let Some(v) = self.annees.get(&a) {
            return Some(*v);
        }
        match self.premiere_embauche {
            Some(p) if a < p => Some(socle::grandeurs::Effectif::ZERO),
            _ => None,
        }
    }

    /// L'effectif le plus recent connu pour payer en `annee_paie`, ou `None`.
    pub fn valeur(&self, annee_paie: Annee) -> Option<socle::grandeurs::Effectif> {
        match self.annees.range(..annee_paie).next_back() {
            Some((_, v)) => Some(*v),
            None => annee_paie.les_precedentes(Duree::UNE_ANNEE).into_iter().find_map(|a| self.annee(a)),
        }
    }

    /// LA CLE DE LA REPRESENTATION DU PERSONNEL pour `annee` (`UnCsePossible`) : une des annees civiles d'avant a un
    /// effectif connu qui exige un comite (`regles::ComiteSocialEtEconomique`). Elles sont autant que le mandat des elus et
    /// les mois d'effectif qu'il faut pour le renouveler : un mandat renouvele au plus tard un an apres le dernier mois a
    /// cet effectif court jusqu'a son terme. L'effectif lu est celui de l'Urssaf (moyenne annuelle, L. 130-1 CSS : les 118,
    /// ou ce que la compagnie en dit, zero avant la premiere embauche), pas celui, mois par mois, de L1111-2 que le code du
    /// travail compte : c'est le seul que le moteur connaisse. `None` : aucune de ces annees ne l'atteint, ou leur effectif
    /// n'est pas connu (`a_dire` le demande).
    pub fn cse(&self, annee: Annee) -> R<Option<UnCsePossible>> {
        let regles = crate::regles::regles()?;
        let comite = &regles.effectifs.comite;
        let vu = annee.les_precedentes(comite.mandat.plus(comite.pendant)).into_iter().any(|a| self.annee(a).is_some_and(|v| comite.effectif.franchi(v)));
        Ok(vu.then_some(UnCsePossible(())))
    }

    /// LE VERSEMENT MOBILITE EST-IL DU en `annee` (`regles::SeuilsDEffectif::versement_mobilite`) ?
    pub fn doit_le_versement_mobilite(&self, annee: Annee) -> R<bool> {
        self.atteint(crate::regles::regles()?.effectifs.versement_mobilite.effectif, annee)
    }

    /// LA TAXE D'APPRENTISSAGE ET LA FORMATION SONT-ELLES DUES SUR LA PAIE D'UN APPRENTI en `annee`
    /// (`regles::SeuilsDEffectif::paie_d_un_apprenti` ; `contrat_d_apprentissage::dispositif`, `bareme::bareme_apprenti`) ?
    pub fn doit_la_taxe_d_un_apprenti(&self, annee: Annee) -> R<bool> {
        self.atteint(crate::regles::regles()?.effectifs.paie_d_un_apprenti.effectif, annee)
    }

    /// LA CLE DE CINQUANTE SALARIES pour `annee` (`CinquanteSalaries`) : la fiche dit la compagnie d'au moins cinquante
    /// salaries (`cinquante_salaries`), et l'effectif connu le plus recent (`valeur`) met hors de la CASC-SVP.
    pub fn cinquante(&self, annee: Annee) -> R<Option<CinquanteSalaries>> {
        let regles = crate::regles::regles()?;
        let seuil = regles.effectifs.hors_de_la_casc.effectif;
        Ok((self.cinquante_salaries && self.valeur(annee).is_some_and(|v| seuil.franchi(v))).then_some(CinquanteSalaries(())))
    }

    /// LES ANNEES DONT L'EFFECTIF MANQUE POUR LES TAUX DE LA PAIE EN `annee_paie` : celles de la fenetre d'un seuil
    /// (`regles::Franchissement`) que le plus petit seuil d'un taux, la formation des permanents, ne departage pas
    /// (`atteint`). Vide : les seuils de la paie sont connus. Ce qui lit l'effectif de l'annee d'avant (`valeur` : le FNAS
    /// de la CCNEAC sans CSE dit) le demande lui-meme. Rien n'attend une annee qui manque : elle compte sous le seuil.
    pub fn a_dire(&self, annee_paie: Annee) -> R<Vec<Annee>> {
        let regles = crate::regles::regles()?;
        let effectifs = &regles.effectifs;
        let fenetre = annee_paie.les_precedentes(effectifs.franchissement.annees);
        // Une annee connue sous le seuil le departage deja : il n'est pas franchi (`atteint`).
        if fenetre.iter().copied().any(|a| self.annee(a).is_some_and(|v| !effectifs.formation_professionnelle.effectif.franchi(v))) {
            return Ok(Vec::new());
        }
        Ok(fenetre.into_iter().filter(|a| self.annee(*a).is_none()).collect())
    }

    /// LE SEUIL EST-IL FRANCHI pour payer en `annee_paie` ? Il ne l'est qu'apres les annees civiles consecutives que dit la
    /// loi (`regles::Franchissement`) : autant d'annees connues, chacune de son cote (un 118, ce que la compagnie dit, ce
    /// que les paies reprises donnent). UNE ANNEE DONT L'EFFECTIF N'EST PAS CONNU COMPTE SOUS LE SEUIL (Léandre, 20/12/2026 :
    /// « Je voulais que l'on suppose de base moins de 11 », « Pour justement éviter de bloquer ») : rien ne refuse faute
    /// d'effectif. Un seuil de cinquante salaries et plus n'est atteint que si la fiche dit la compagnie de cette taille
    /// (`SeuilsDEffectif::que_la_fiche_dit`).
    pub fn atteint(&self, seuil: Borne<socle::grandeurs::Effectif>, annee_paie: Annee) -> R<bool> {
        let regles = crate::regles::regles()?;
        let effectifs = &regles.effectifs;
        if effectifs.que_la_fiche_dit(seuil) && !self.cinquante_salaries {
            return Ok(false);
        }
        Ok(annee_paie.les_precedentes(effectifs.franchissement.annees).into_iter().all(|a| self.annee(a).is_some_and(|v| seuil.franchi(v))))
    }
}

// ----------------------------------------- les baremes : socle, convention, fusion

/// LE SOCLE LIVRE A `jour`, seul (sans convention ni compagnie) : chaque case du bareme livre a sa valeur de ce jour-la
/// (`forme_bareme::lire_le_socle`), tel qu'il est garde : partage, sans copie. `Ok(Err)` : une case exigee n'y a encore
/// aucune valeur ce jour-la.
pub fn socle_livre_au(jour: &Jour) -> R<Result<Arc<Pile>, SansValeur>> {
    Ok(crate::forme_bareme::lire_le_socle(jour, None)?.map(|s| s.pile))
}

/// UNE CASE EXIGEE DU BAREME LIVRE QUI N'A ENCORE AUCUNE VALEUR A `jour`, ou une valeur qui se date dans une case
/// (`forme_bareme::datee::suite`, `datee::valeur`) : le bareme ne se lit pas ce jour-la, et chaque calcul qui lit le
/// bareme de ce jour refuse, en nommant la case et le jour ; un autre jour, et ce qui ne lit pas le bareme, ne refusent
/// pas. Ses lecteurs le reconnaissent par son type : une paie importee qui ne se compare pas (`RienDeLivre`), une ligne
/// qui dit ce qui lui manque, un refus partout ailleurs (`From`).
#[derive(Debug, Clone)]
pub struct SansValeur {
    pub case: CaseDuBareme,
    pub jour: Jour,
}

/// UNE CASE DU BAREME LIVRE, par son chemin dans `logiciel/donnees/bareme.json` tel que sa lecture le rend
/// (`forme_bareme::lire_le_socle`) : `par_statut.artiste`, `rubriques_bulletin[3]`.
///
/// Une case du barème livré, par son chemin dans `bareme.json` tel que sa lecture le rend : ce que nomme une case sans
/// valeur.
#[derive(Debug, Clone, PartialEq)]
pub struct CaseDuBareme(pub(crate) String);

impl std::fmt::Display for CaseDuBareme {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl From<SansValeur> for Echec {
    #[track_caller]
    fn from(s: SansValeur) -> Echec {
        // La phrase est pour la personne : le chemin de la case va a part (`Lieu::cle`), pour qui corrige le bareme.
        socle::echec::cle(socle::mots!("Le barème du logiciel n'a pas encore la valeur que ce calcul lit au {} : il ne se fait pas.", s.jour.jj_mm_aaaa()), &s.case.0)
            .reclasser(socle::echec::Classe::BaremeSansValeur)
    }
}

/// LES TARIFS DE LA CONVENTION `idcc` A `jour` SANS COMPAGNIE (un contrat depose, la route `relecture-des-contrats`) :
/// le socle livre de ce jour et la couche de cette convention, comme `Contexte::tarifs_conventionnels` les lit, sans
/// surcouche ni organisation patronale (aucune fiche ne la dit). `None` : le bareme livre n'a pas de valeur ce jour-la
/// (`SansValeur`), ou ni le socle ni la convention n'en fixent ; `Ok(Err)` : la convention n'a pas de couche dans le
/// socle.
pub fn tarifs_conventionnels_livres(idcc: &Idcc, jour: &Jour) -> R<Result<Option<crate::forme_bareme::Tarifs>, socle::echec::Echec>> {
    let Ok(socle_an) = socle_livre_au(jour)? else {
        return Ok(Ok(None));
    };
    let de_la_convention = match convention(&socle_an, idcc) {
        Ok(couche) => couche.and_then(|c| c.tarifs_conventionnels.clone()),
        Err(non_couverte) => return Ok(Err(non_couverte.into())),
    };
    // La couche de la convention remplace les tarifs du socle, comme a la fonte.
    Ok(Ok(match de_la_convention {
        Some(de_la_convention) => Some(de_la_convention),
        None => socle_an.tarifs_conventionnels.clone(),
    }))
}

/// LE SMIC HORAIRE LIVRE A `jour`, sans compagnie (`socle_livre_au`, `smic_en_vigueur`) ; `None` : le bareme livre n'a
/// pas de valeur ce jour-la (`SansValeur`), ou aucun SMIC n'y vaut encore.
pub fn smic_livre_au(jour: &Jour) -> R<Option<MontantUnitaire>> {
    let Ok(pile) = socle_livre_au(jour)? else { return Ok(None) };
    Ok(smic_en_vigueur(&pile.smic_horaire, jour).map(|(_, v)| socle::grandeurs::courte(v)))
}

/// CE QUE LE LOGICIEL NE LIVRE PAS POUR CALCULER UNE PAIE A UN JOUR : une case exigee du bareme, sans valeur ce
/// jour-la (`SansValeur`), ou la couche de la convention collective de la compagnie dans le socle, absente (`SansCouche` ;
/// `couvertes` : celles que le socle couvre) ou relevee sans etre confirmee (`NonConfirmee`). Rien que la compagnie
/// saisisse : ce qui manque est une donnee livree, qu'une version suivante peut apporter. Rendu a part par
/// `Contexte::de_quoi_calculer` ; un refus partout ailleurs (`From`).
#[derive(Debug)]
pub enum RienDeLivre {
    Bareme(SansValeur),
    SansCouche { an: Annee, idcc: Idcc, couvertes: Vec<Idcc> },
    NonConfirmee { an: Annee, idcc: Idcc, libelle: String, a_confirmer: Option<String> },
}

impl RienDeLivre {
    /// LA PAIE EST-ELLE D'AVANT CE QUE LE LOGICIEL LIVRE : ce qui manque ce jour-la est livre a `aujourdhui`, ses valeurs
    /// commencent plus tard. On n'a pas les donnees d'avant : il n'y a rien a comparer, ni a corriger.
    pub fn avant_nos_donnees(&self, aujourdhui: &Jour) -> R<bool> {
        let Ok(socle) = socle_livre_au(aujourdhui)? else { return Ok(false) };
        Ok(match self {
            RienDeLivre::Bareme(_) => true,
            RienDeLivre::SansCouche { idcc, .. } | RienDeLivre::NonConfirmee { idcc, .. } => convention(&socle, idcc).is_ok(),
        })
    }
}

impl From<RienDeLivre> for Echec {
    #[track_caller]
    fn from(rien: RienDeLivre) -> Echec {
        match rien {
            RienDeLivre::Bareme(absent) => absent.into(),
            RienDeLivre::SansCouche { an, idcc, couvertes } => socle::echec::refus_avec(
                concat!("Le logiciel ne connaît pas les cotisations de votre convention collective : vérifiez-la dans ", crate::page!(Employeur), " ; si c'est la bonne, dites-le à l'éditeur par « Un problème, une idée ? »."),
                Lieu {
                    detail: Some(format!(
                        "Barème {} : la convention collective {} n'a pas de couche dans le \
socle, et le moteur refuse de payer avec celle d'une autre \
branche.\n\
\x20 Couvertes à ce jour : {}.\n\
\x20 Ce qui manque n'est pas du code : les cotisations propres à \
cette convention (celle qui remplace la CASC-SVP, la prévoyance \
de ses intermittents cadres), à relever puis à ajouter, datées, \
dans `par_convention` de donnees/bareme.json, avec leur source.",
                        an,
                        idcc,
                        couvertes.iter().map(|k| k.as_ref()).collect::<Vec<&str>>().join(", ")
                    )),
                    ..Lieu::default()
                },
            ),
            RienDeLivre::NonConfirmee { an, idcc, libelle, a_confirmer } => socle::refus!(
                "Barème {}, convention {} ({}) : la couche est RELEVEE mais pas \
confirmée, le moteur ne paie donc pas.\n  {}",
                an,
                idcc,
                libelle,
                match &a_confirmer {
                    Some(a) => a.as_str(),
                    None => "Ce qui reste à vérifier n'est pas dit.",
                }
            ),
        }
    }
}

/// LA COUCHE DE LA CONVENTION COLLECTIVE `idcc` (`par_convention` du socle), ce qu'elle fond dans le socle ; `None` : un
/// socle qui ne couvre aucune convention, ou une convention qui n'a rien a fondre. Une convention sans couche, ou une
/// couche relevee sans etre confirmee : `RienDeLivre`.
fn convention<'a>(pile: &'a Pile, idcc: &Idcc) -> Result<Option<&'a CoucheConvention>, RienDeLivre> {
    if pile.par_convention.is_empty() {
        return Ok(None);
    }
    let an = pile.annee;
    let Some(couche) = pile.par_convention.get(idcc) else {
        return Err(RienDeLivre::SansCouche { an, idcc: idcc.clone(), couvertes: pile.par_convention.keys().cloned().collect() });
    };
    if !couche.applicable {
        return Err(RienDeLivre::NonConfirmee { an, idcc: idcc.clone(), libelle: couche.libelle.clone(), a_confirmer: couche.a_confirmer.clone() });
    }
    Ok(couche.bareme.as_ref())
}

/// Une couche change ce que le bareme n'a pas : elle se corrige.
#[track_caller]
fn inconnue(ou: &str, quoi: &str) -> Echec {
    socle::echec::cle(socle::mots!("{} change « {} », que le barème de l'année n'a pas : la corriger.", ou, quoi), quoi)
}

/// Ce qu'une couche ecrit des rubriques `liste`, par leur `id`.
fn modifier_rubriques(liste: &mut [Rubrique], mods: &BTreeMap<IdDeCotisation, RubriqueModifiee>, ou: &str) -> R<()> {
    for (id, m) in mods {
        let r = liste.iter_mut().find(|r| r.id == *id).ok_or_else(|| inconnue(ou, id.as_str()))?;
        crate::bareme::modifier(r, m);
    }
    Ok(())
}

/// Ce qu'une couche ecrit des cotisations `liste`, par leur cle (`CleDeCotisationDsn::nomme`).
fn modifier_cotisations(liste: &mut [CotisationDsn], mods: &BTreeMap<CleDeCotisationDsn, CotisationModifiee>, ou: &str) -> R<()> {
    for (cle, m) in mods {
        let mut vue = false;
        for c in liste.iter_mut().filter(|c| cle.nomme(c)) {
            crate::bareme::modifier_cotisation(c, m);
            vue = true;
        }
        if !vue {
            return Err(inconnue(ou, &cle.to_string()));
        }
    }
    Ok(())
}

/// Ce qu'une couche ecrit des modifications de rubriques d'une section s'ajoute a ce qu'elles portaient.
fn par_dessus_rubriques(section: &mut BTreeMap<IdDeCotisation, RubriqueModifiee>, mods: &BTreeMap<IdDeCotisation, RubriqueModifiee>) {
    for (id, m) in mods {
        crate::bareme::par_dessus(section.entry(id.clone()).or_default(), m);
    }
}

/// Ce qu'une couche ecrit de la section d'une nature.
fn modifier_la_nature(nat: &mut CoucheNature, m: &NatureModifiee, ou: &str) -> R<()> {
    if let Some(mods) = &m.rubriques {
        par_dessus_rubriques(nat.rubriques.get_or_insert_with(BTreeMap::new), mods);
    }
    if let Some(mods) = &m.rubriques_ajoutees {
        modifier_rubriques(nat.rubriques_ajoutees.as_mut().ok_or_else(|| inconnue(ou, "rubriques_ajoutees"))?, mods, ou)?;
    }
    if let Some(mods) = &m.cotisations_dsn {
        let l = nat.cotisations_dsn.as_mut().ok_or_else(|| inconnue(ou, "cotisations_dsn"))?;
        modifier_cotisations(l, mods, ou)?;
    }
    // Ce qu'elle ecrit de la section d'un statut s'ajoute a ce que le socle y ecrit ; une cotisation qu'elle y nomme est une
    // de la nature (`bareme::bareme_du_statut_dans_la_nature` ne modifie que celles-la).
    for (s, sm) in m.par_statut.iter().flatten() {
        for cle in sm.cotisations_dsn.iter().flatten().map(|(cle, _)| cle) {
            if !nat.cotisations_dsn.iter().flatten().any(|c| cle.nomme(c)) {
                return Err(inconnue(ou, &format!("par_statut.{}.cotisations_dsn.{}", s, cle)));
            }
        }
        let sec = nat.par_statut.get_or_insert_with(BTreeMap::new).entry(*s).or_default();
        if let Some(mods) = &sm.rubriques {
            par_dessus_rubriques(sec.rubriques.get_or_insert_with(BTreeMap::new), mods);
        }
        for (cle, cm) in sm.cotisations_dsn.iter().flatten() {
            crate::bareme::cotisation_par_dessus(sec.cotisations_dsn.get_or_insert_with(BTreeMap::new).entry(cle.clone()).or_default(), cm);
        }
    }
    Ok(())
}

/// LA COUCHE DE LA CONVENTION FONDUE DANS LE SOCLE : ses tarifs, ses contributions, son champ s'ajoutent ; ce qu'elle
/// ecrit des rubriques et des sections du socle les change ; la section d'un statut qu'elle donne est la sienne entiere.
fn fondre_la_convention(pile: &mut Pile, c: &CoucheConvention, idcc: &Idcc) -> R<()> {
    let ou = format!("La couche de la convention {} du barème {}", idcc, pile.annee);
    if let Some(t) = &c.tarifs_conventionnels {
        pile.tarifs_conventionnels = Some(t.clone());
    }
    for x in c.contributions_conventionnelles.iter().flatten() {
        let liste = pile.contributions_conventionnelles.get_or_insert_with(Vec::new);
        match liste.iter_mut().find(|y| y.id == x.id) {
            Some(y) => *y = x.clone(),
            None => liste.push(x.clone()),
        }
    }
    if let Some(l) = &c.contributions_dsn {
        pile.contributions_dsn = Some(l.clone());
    }
    if let Some(s) = &c.secteurs {
        pile.secteurs = Some(s.clone());
    }
    if let Some(mods) = &c.rubriques {
        modifier_rubriques(&mut pile.rubriques_bulletin, mods, &ou)?;
    }
    for (n, m) in c.par_nature.iter().flatten() {
        modifier_la_nature(pile.par_nature.entry(*n).or_default(), m, &ou)?;
    }
    for (k, m) in c.par_categorie.iter().flatten() {
        let cat = pile.par_categorie.entry(k.clone()).or_default();
        if let Some(mods) = &m.rubriques {
            par_dessus_rubriques(cat.rubriques.get_or_insert_with(BTreeMap::new), mods);
        }
        for (s, sec) in m.par_statut.iter().flatten() {
            cat.par_statut.get_or_insert_with(BTreeMap::new).insert(*s, sec.clone());
        }
    }
    Ok(())
}

/// LA SURCOUCHE DE LA COMPAGNIE PAR-DESSUS : son annee, son versement mobilite, et ce qu'elle change des rubriques et des
/// cotisations (`fondre_les_modifications`).
fn fondre_la_surcouche(pile: &mut Pile, s: Surcouche, ou: &str) -> R<()> {
    let ou = format!("La surcouche de la compagnie ({})", ou);
    pile.annee = s.annee;
    if let Some(v) = s.versement_mobilite {
        pile.versement_mobilite = Some(crate::bareme::VersementMobiliteDit::lu(v, s.annee)?);
    }
    fondre_les_modifications(pile, &s.rubriques, &s.cotisations_dsn, &s.par_statut, &s.par_nature, &ou)
}

/// CE QU'UNE COUCHE CHANGE DES RUBRIQUES ET DES COTISATIONS, par leur `id` ou leur code : la surcouche de la compagnie
/// (`fondre_la_surcouche`) et ce que le bareme porte au-dela d'un seuil d'effectif (`franchir_les_seuils`), par le meme
/// chemin. Une rubrique ou une cotisation qu'elle nomme et que la pile n'a pas refuse (`ou` dit qui l'ecrit).
fn fondre_les_modifications(
    pile: &mut Pile,
    rubriques: &Option<BTreeMap<IdDeCotisation, RubriqueModifiee>>,
    cotisations_dsn: &Option<BTreeMap<CleDeCotisationDsn, CotisationModifiee>>,
    par_statut: &Option<BTreeMap<crate::fiche::Statut, crate::forme_bareme::StatutModifie>>,
    par_nature: &Option<BTreeMap<crate::natures::Paie, NatureModifiee>>,
    ou: &str,
) -> R<()> {
    if let Some(mods) = rubriques {
        modifier_rubriques(&mut pile.rubriques_bulletin, mods, ou)?;
    }
    if let Some(mods) = cotisations_dsn {
        modifier_cotisations(&mut pile.cotisations_dsn, mods, ou)?;
    }
    for (k, m) in par_statut.iter().flatten() {
        let st = pile.par_statut.get_mut(k).ok_or_else(|| inconnue(ou, &format!("par_statut.{}", k)))?;
        if let Some(mods) = &m.rubriques {
            modifier_rubriques(st.rubriques_bulletin.as_mut().ok_or_else(|| inconnue(ou, "rubriques_bulletin"))?, mods, ou)?;
        }
        if let Some(mods) = &m.cotisations_dsn {
            modifier_cotisations(st.cotisations_dsn.as_mut().ok_or_else(|| inconnue(ou, "cotisations_dsn"))?, mods, ou)?;
        }
        if let Some(r) = &m.reduction_generale {
            crate::bareme::reduction_par_dessus(st.reduction_generale.get_or_insert_with(ParametresDeLaReduction::default), r);
        }
    }
    for (n, m) in par_nature.iter().flatten() {
        modifier_la_nature(pile.par_nature.get_mut(n).ok_or_else(|| inconnue(ou, &format!("par_nature.{}", n.population())))?, m, ou)?;
    }
    Ok(())
}

/// LES SEUILS DU BAREME QUE LA COMPAGNIE A `franchis` pour payer en `an` (`EffectifsParAnnee::atteint`), ou les autres.
fn seuils<'a>(decl: &'a crate::forme_bareme::SeuilsEffectif, eff: &EffectifsParAnnee, an: Annee, franchis: bool) -> R<Vec<&'a crate::forme_bareme::SeuilEffectif>> {
    let regles = crate::regles::regles()?;
    let mut out = Vec::new();
    for v in &decl.valeurs {
        if eff.atteint(v.seuil.regle(&regles).effectif, an)? == franchis {
            out.push(v);
        }
    }
    Ok(out)
}

/// LES SEUILS D'EFFECTIF QUE LA COMPAGNIE A FRANCHIS (`EffectifsParAnnee::atteint`) : ce que le bareme porte au-dela de chacun (`seuils_effectif.valeurs[].au_dela`) se pose sur la pile,
/// avant la surcouche de la compagnie. Un effectif inconnu ne franchit aucun seuil.
fn franchir_les_seuils(pile: &mut Pile, eff: &EffectifsParAnnee) -> R<()> {
    let Some(decl) = pile.seuils_effectif.clone() else { return Ok(()) };
    let an = pile.annee;
    for v in seuils(&decl, eff, an, true)? {
        let a = &v.au_dela;
        let ou = format!("Le barème livré, au-delà du seuil « {} » (un défaut du logiciel, à signaler à l'éditeur)", v.cle);
        fondre_les_modifications(pile, &a.rubriques, &a.cotisations_dsn, &a.par_statut, &a.par_nature, &ou)?;
    }
    Ok(())
}

/// LE VERSEMENT MOBILITE DU SIEGE, quand il est du (`EffectifsParAnnee::doit_le_versement_mobilite`) : la commune de son adresse, son
/// code postal et son nom (`communes::de_l_adresse`), ou ses taux se lisent dans la table de l'Urssaf au jour de chaque
/// paie (`bareme::versements_mobilite`, CGCT L2333-64, L2531-2). Elle remplace ce qu'une surcouche en disait. Une adresse
/// dont la commune ne se trouve pas : rien ne change, et `controler_le_versement_mobilite` demande la commune.
fn versement_mobilite_du_siege(pile: &mut Pile, fiche: &ChampsEntreprise, eff: &EffectifsParAnnee) -> R<()> {
    if !eff.doit_le_versement_mobilite(pile.annee)? {
        return Ok(());
    }
    let Some(cp) = fiche.code_postal.portee() else { return Ok(()) };
    let nom = fiche.commune_affichage.remplie().or(fiche.commune.portee());
    if let Some(c) = crate::communes::de_l_adresse(cp.as_ref(), nom.as_deref())? {
        pile.versement_mobilite = Some(VersementMobiliteDit::DeLaCommune(c.code_insee));
    }
    Ok(())
}

/// QUAND IL EST DU (`EffectifsParAnnee::doit_le_versement_mobilite`), le versement mobilite se dit : la commune du siege, ou ses taux se
/// lisent (CGCT L2333-64, L2531-2 : un taux que l'autorite organisatrice fixe). Rien de dit, ni dans la fiche ni dans une
/// surcouche : les paies se refusent en demandant la case.
fn controler_le_versement_mobilite(pile: &Pile, fiche: &ChampsEntreprise, eff: &EffectifsParAnnee) -> R<()> {
    if !eff.doit_le_versement_mobilite(pile.annee)? {
        // Sous onze salaries, il n'est pas du (CGCT L2333-64, L2531-2) : celui qu'une surcouche ecrit serait paye a tort.
        if !matches!(pile.versement_mobilite, Some(VersementMobiliteDit::Du(_))) {
            return Ok(());
        }
        return Err(socle::echec::refus_avec(
            format!(
                concat!("Paies de {} : le barème de la compagnie écrit un versement mobilité, qui n'est dû qu'à partir de onze salariés, \
                 et l'effectif de la compagnie n'atteint pas ce seuil. Le logiciel ne fait pas ces paies plutôt que de les faire \
                 fausses : saisissez l'effectif dans ", crate::page!(Employeur), " s'il est d'au moins onze, ou signalez-le à \
                 l'éditeur par « Un problème, une idée ? »."),
                pile.annee
            ),
            Lieu {
                cle: Some("versement_mobilite".into()),
                detail: Some(format!(
                    "config/baremes/{}.json, versement_mobilite : un taux est écrit, dû qu'à partir de onze salariés (CGCT \
                     L2333-64, L2531-2). À FAIRE : l'effacer de la surcouche.",
                    pile.annee
                )),
                ..Lieu::default()
            },
        ));
    }
    if pile.versement_mobilite.is_some() {
        return Ok(());
    }
    // Ce qui manque pour trouver la commune du siege, dit sur la case qui le porte.
    use crate::fiche::CaseEntreprise as E;
    let (case, que_faire) = match fiche.code_postal.portee() {
        None => (E::CodePostal, "Écrivez le code postal de son siège"),
        Some(cp) if crate::communes::du_code_postal(cp.as_ref())?.is_empty() => (
            E::CodePostal,
            "Le code postal de son siège n'est pas dans la base de La Poste (un CEDEX) : écrivez celui de sa commune",
        ),
        Some(_) => (E::CommuneAffichage, "Choisissez la commune de son siège dans la liste de son code postal"),
    };
    Err(crate::fiche::CaseARemplir::de_l_entreprise(case).refus(
        socle::echec::Classe::Manque,
        format!(
            concat!("Paies de {} : la compagnie a au moins onze salariés depuis cinq ans. {}, dans ", crate::page!(Employeur), "."),
            pile.annee, que_faire
        ),
    ))
}

// ----------------------------------------- l'entreprise et ses etablissements

/// La cle de Luhn d'un SIRET (14 chiffres).
fn cle_siret(siret: &str) -> bool {
    if siret.len() != 14 || !siret.chars().all(|c| c.is_ascii_digit()) {
        return false;
    }
    let total: u32 = siret
        .chars()
        .rev()
        .enumerate()
        .map(|(i, c)| {
            let n = c.to_digit(10).unwrap() * if i % 2 == 1 { 2 } else { 1 };
            if n > 9 { n - 9 } else { n }
        })
        .sum();
    total % 10 == 0
}

/// Les etablissements de la fiche se tiennent-ils (SIRET, NIC, une fois chacun) ?
pub fn controler_etablissements(fiche: &ChampsEntreprise) -> R<()> {
    let siren = fiche.siren.portee();
    let mut vus: Vec<&str> = fiche.nic_principal().map(|n| -> &str { n }).into_iter().collect();
    let mut griefs: Vec<String> = Vec::new();
    for e in fiche.secondaires() {
        let nom = match (e.libelle.remplie(), e.nic.portee()) {
            (Some(l), _) => l.to_string(),
            (None, Some(n)) => n.to_string(),
            (None, None) => "Un établissement sans libellé ni NIC".to_string(),
        };
        let nic = match e.nic.portee() {
            Some(n) => n,
            None => {
                griefs.push(format!("{} : NIC vide (cinq chiffres attendus)", nom));
                continue;
            }
        };
        if vus.contains(&nic) {
            griefs.push(format!("{} : NIC {} en double", nom, nic));
        }
        vus.push(nic);
        if let Some(siren) = siren.filter(|s| !cle_siret(&format!("{}{}", s, nic))) {
            griefs.push(format!("{} : le SIRET {}{} n'a pas une clé juste", nom, siren, nic));
        }
        for (cle, c) in [("adresse", e.adresse.portee()), ("code_postal", e.code_postal.portee()), ("commune", e.commune.portee())] {
            if c.is_none_or(|t| t.trim().is_empty()) {
                griefs.push(format!("{} : `{}` manque", nom, cle));
            }
        }
        // Le code risque se dit toujours ; le taux de la periode, c'est la paie qui le demande (`bareme::surcharger`).
        if e.taux_atmp.dite().and_then(|t| t.code_risque.dite()).is_none() {
            griefs.push(format!(
                concat!("{} : son code risque AT/MP, tel que la CARSAT le notifie à CET établissement (", crate::page!(Employeur), " › Avancé, « Établissements »)"),
                nom
            ));
        }
    }
    if griefs.is_empty() {
        return Ok(());
    }
    Err(socle::echec::refus_avec(
        socle::mots!("Les établissements de la fiche Employeur se mêlent : chacun se déclare dans sa propre DSN, avec ce qui est à lui."),
        Lieu {
            detail: Some(format!(
                "config/entreprise.json, établissements : chaque établissement se \
déclare dans sa propre DSN, avec ce qui est à lui.\n  - {}",
                griefs.join("\n  - ")
            )),
            ..Lieu::default()
        },
    ))
}

/// Le secteur de la fiche est-il un de ceux du bareme ?
fn controler_secteur(pile: &Pile, fiche: &ChampsEntreprise) -> R<()> {
    let Some(sec) = &pile.secteurs else { return Ok(()) };
    let dit = sec.champ.dit(fiche);
    if sec.portes.iter().any(|p| Some(*p) == dit) {
        return Ok(());
    }
    // Les secteurs viennent de la couche d'une convention : celle que la fiche dit.
    let idcc = fiche.idcc.dite().ok_or_else(|| socle::refus!("Le barème porte les secteurs d'une convention que la fiche Employeur ne dit pas."))?;
    Err(socle::refus!(
        "Convention {} : {}\n  Fiche Employeur, « {} » : {}. Portés : {}.",
        idcc,
        sec.refus,
        sec.libelle,
        match dit {
            Some(d) => d.as_str(),
            None => "non renseigné",
        },
        sec.portes.iter().map(|p| p.as_str()).collect::<Vec<_>>().join(", ")
    )
    .selon(crate::avis::Selon::from(crate::avis::texte_de(&sec.source, &BAREME, "secteurs")?)))
}

/// L'organisation patronale de la fiche est-elle une de celles du bareme ?
fn controler_organisation_patronale(pile: &Pile, fiche: &ChampsEntreprise) -> R<()> {
    let Some(nom) = fiche.organisation_patronale.dite() else {
        return Ok(());
    };
    let annee = pile.annee;
    let connues: Vec<&str> = pile.par_organisation_patronale.keys().map(crate::forme_bareme::OrganisationPatronale::as_str).collect();
    let Some((_, couche)) = pile.organisation(nom) else {
        return Err(socle::echec::refus_avec(
            concat!("Le logiciel ne connaît pas les taux de votre organisation patronale : laissez la case vide dans ", crate::page!(Employeur), " si la compagnie n'y adhère pas ; sinon, dites-le à l'éditeur par « Un problème, une idée ? »."),
            Lieu {
                detail: Some(format!(
                    "Barème {} : la fiche Employeur déclare une adhésion à \
l'organisation patronale {}, et le socle n'a pas de couche pour \
elle.\n\
\x20 Couvertes à ce jour : {}.\n\
\x20 Ce qui manque n'est pas du code : les taux que cette adhésion \
change, à relever à la source (l'accord lui-même, la fiche de \
paramétrage de l'organisme), puis à écrire, datées, dans \
`par_organisation_patronale` de donnees/bareme.json.\n\
\x20 Une compagnie qui n'adhère à rien laisse ce champ vide, et rien \
ne change pour elle.",
                    annee,
                    repr_texte(nom.as_str()),
                    if connues.is_empty() { "aucune".to_string() } else { connues.join(", ") }
                )),
                ..Lieu::default()
            },
        ));
    };
    if !couche.applicable {
        return Err(socle::refus!(
            "Barème {}, adhésion à l'organisation patronale {} ({}) : la \
couche existe mais n'est pas applicable, le moteur ne paie donc \
pas.\n  {}",
            annee,
            nom,
            couche.libelle,
            match &couche.a_confirmer {
                Some(a) => a.as_str(),
                None => "Ce qui reste à vérifier n'est pas dit.",
            }
        ));
    }
    Ok(())
}

/// SOUS UN SEUIL D'EFFECTIF QUE LA COMPAGNIE N'A PAS FRANCHI, la valeur du socle est seule due quand le bareme le dit
/// (`sous_le_seuil`, et le texte qu'il cite : pour la formation, C. trav. L. 6331-1 et L. 6331-1 A, CSS L. 130-1, II).
/// Une surcouche qui en ecrit une autre -- restee d'avant un franchissement a la baisse -- ferait payer ce qui n'est pas
/// du : les paies se refusent. Au-dela d'un seuil, le moteur pose lui-meme ce que le bareme porte
/// (`franchir_les_seuils`). Un bareme sans seuils ne se controle pas.
fn controler_effectif(pile: &Pile, eff: &EffectifsParAnnee, ou: &str) -> R<()> {
    let Some(decl) = &pile.seuils_effectif else { return Ok(()) };
    let an = pile.annee;
    let ou = if ou.is_empty() { "config/baremes/<annee>.json" } else { ou };
    let (mut griefs, mut noms): (Vec<String>, Vec<String>) = (vec![], vec![]);
    let regles = crate::regles::regles()?;
    let mut seuil_le_plus_petit: Option<Borne<socle::grandeurs::Effectif>> = None;
    for v in seuils(decl, eff, an, false)? {
        let Some(texte) = v.sous_le_seuil.as_deref().filter(|t| !t.is_empty()) else { continue };
        let mut autres: Vec<String> = v
            .effets
            .iter()
            .filter_map(|e| {
                let ecrit = e.lu(pile)?;
                (!ecrit.meme(&e.sous_le_seuil())).then(|| format!("{} = {} (le socle : {})", e, ecrit, e.sous_le_seuil()))
            })
            .collect();
        if autres.is_empty() {
            continue;
        }
        autres.sort();
        noms.push(v.cle.clone());
        let seuil = v.seuil.regle(&regles).effectif;
        seuil_le_plus_petit = Some(match seuil_le_plus_petit {
            Some(s) if s.nombre() <= seuil.nombre() => s,
            _ => seuil,
        });
        griefs.push(format!(
            "  - {} : l'effectif n'atteint pas le seuil de {} salariés, et la surcouche écrit une autre valeur que celle du socle
    {}
    Écrit : {}
    À FAIRE : effacer ces valeurs de la surcouche ({}) ; le socle porte celle qui est due.
    Source : {}",
            v.cle,
            socle::texte::virgule(seuil.nombre()),
            v.quoi,
            autres.join(" ; "),
            ou,
            texte
        ));
    }
    let Some(n) = seuil_le_plus_petit else { return Ok(()) };
    // La personne lit ce qu'elle peut faire ; le detail (chaque valeur, le fichier ou elle s'ecrit, son texte) va a part,
    // pour qui ecrit la surcouche du bareme.
    let effectif = match eff.valeur(an) {
        None => concat!("l'effectif de la compagnie n'est pas connu, et il compte alors sous ce seuil : saisissez-le dans \
                 ", crate::page!(Employeur), ", case « Effectif moyen de l'année (Urssaf) »")
            .to_string(),
        Some(x) if n.franchi(x) && regles.effectifs.que_la_fiche_dit(n) => format!(
            "la compagnie compte {} salariés, mais ce seuil ne compte qu'après {} de suite à ce niveau, et \
             quand la fiche Employeur dit qu'elle a au moins {} salariés",
            socle::texte::virgule(x.a_deux_decimales()),
            regles.effectifs.franchissement.annees,
            socle::texte::virgule(regles.effectifs.echeance_de_la_dsn.effectif.nombre())
        ),
        Some(x) if n.franchi(x) => format!(
            "la compagnie compte {} salariés, mais ce seuil ne compte qu'après {} de suite à ce niveau",
            socle::texte::virgule(x.a_deux_decimales()),
            regles.effectifs.franchissement.annees
        ),
        Some(x) => format!("la compagnie compte {} salariés", socle::texte::virgule(x.a_deux_decimales())),
    };
    let phrase = format!(
        "Paies de {} : le barème de la compagnie écrit des cotisations qui ne sont dues qu'à partir de {} salariés, et {}. \
         Le logiciel ne fait pas ces paies plutôt que de les faire fausses. Signalez-le à l'éditeur par « Un problème, une \
         idée ? ».",
        an,
        socle::texte::virgule(n.nombre()),
        effectif
    );
    let detail = format!("Seuils d'effectif du barème {} ({}) :\n{}", an, noms.join(", "), griefs.join("\n"));
    Err(socle::echec::refus_avec(phrase, Lieu { cle: Some("seuils_effectif".into()), detail: Some(detail), ..Lieu::default() }))
}

/// AU-DELA D'UN SEUIL FRANCHI, LA SURCOUCHE NE REECRIT PAS AUTREMENT CE QUE LE BAREME LIVRE PORTE (`franchir_les_seuils`) :
/// la surcouche se fond case par case, et une case qu'elle ecrit autrement (une autre base, un autre taux) ferait dire au
/// bulletin, au nominatif et au bordereau trois choses differentes. Ce qu'elle ecrit de meme passe ; ses textes (`source`,
/// `note`) ne comptent pas. Le pendant, sous le seuil, est `controler_effectif`.
fn controler_l_au_dela(pile: &Pile, s: &Surcouche, eff: &EffectifsParAnnee, ou: &str) -> R<()> {
    let Some(decl) = &pile.seuils_effectif else { return Ok(()) };
    let mut reecrites: Vec<String> = Vec::new();
    for v in seuils(decl, eff, pile.annee, true)? {
        let a = &v.au_dela;
        let cle = |c: &str| format!("{} ({})", c, v.cle);
        rubriques_reecrites(&a.rubriques, &s.rubriques, &cle(""), &mut reecrites);
        cotisations_reecrites(&a.cotisations_dsn, &s.cotisations_dsn, &cle(""), &mut reecrites);
        for (st, m) in a.par_statut.iter().flatten() {
            let Some(sm) = s.par_statut.as_ref().and_then(|p| p.get(st)) else { continue };
            let ici = cle(&format!("par_statut.{}.", st));
            rubriques_reecrites(&m.rubriques, &sm.rubriques, &ici, &mut reecrites);
            cotisations_reecrites(&m.cotisations_dsn, &sm.cotisations_dsn, &ici, &mut reecrites);
            if let (Some(r), Some(rs)) = (&m.reduction_generale, &sm.reduction_generale) {
                let mut fondue = r.clone();
                crate::bareme::reduction_par_dessus(&mut fondue, rs);
                (fondue.source, fondue.note) = (r.source.clone(), r.note.clone());
                if fondue != *r {
                    reecrites.push(format!("{}reduction_generale", ici));
                }
            }
        }
        for (n, m) in a.par_nature.iter().flatten() {
            let Some(sm) = s.par_nature.as_ref().and_then(|p| p.get(n)) else { continue };
            let ici = cle(&format!("par_nature.{}.", n.population()));
            rubriques_reecrites(&m.rubriques, &sm.rubriques, &ici, &mut reecrites);
            rubriques_reecrites(&m.rubriques_ajoutees, &sm.rubriques_ajoutees, &format!("{}rubriques_ajoutees.", ici), &mut reecrites);
            cotisations_reecrites(&m.cotisations_dsn, &sm.cotisations_dsn, &ici, &mut reecrites);
            for (st, ms) in m.par_statut.iter().flatten() {
                let Some(sms) = sm.par_statut.as_ref().and_then(|p| p.get(st)) else { continue };
                let la = format!("{}par_statut.{}.", ici, st);
                rubriques_reecrites(&ms.rubriques, &sms.rubriques, &la, &mut reecrites);
                cotisations_reecrites(&ms.cotisations_dsn, &sms.cotisations_dsn, &la, &mut reecrites);
            }
        }
    }
    if reecrites.is_empty() {
        return Ok(());
    }
    Err(socle::echec::refus_avec(
        socle::mots!(
            "Paies de {} : le barème de la compagnie écrit autrement des cotisations que le logiciel calcule déjà pour son \
             effectif. Le logiciel ne fait pas ces paies plutôt que de les faire fausses. Signalez-le à l'éditeur par « Un \
             problème, une idée ? ».",
            pile.annee
        ),
        Lieu {
            cle: Some("seuils_effectif".into()),
            detail: Some(format!(
                "{} : au-delà d'un seuil franchi, ces valeurs sont celles du barème livré, et la surcouche les écrit autrement : {}. \
                 À FAIRE : effacer ces valeurs de la surcouche ; le socle porte celle qui est due.",
                ou,
                reecrites.join(", ")
            )),
            ..Lieu::default()
        },
    ))
}

/// Les rubriques que `au_dela` nomme et que la surcouche `ecrit` change (`controler_l_au_dela`).
fn rubriques_reecrites(
    au_dela: &Option<BTreeMap<IdDeCotisation, RubriqueModifiee>>, ecrit: &Option<BTreeMap<IdDeCotisation, RubriqueModifiee>>, ici: &str, out: &mut Vec<String>,
) {
    for (id, m) in au_dela.iter().flatten() {
        let Some(ms) = ecrit.as_ref().and_then(|e| e.get(id)) else { continue };
        let mut fondue = m.clone();
        crate::bareme::par_dessus(&mut fondue, ms);
        (fondue.source, fondue.note) = (m.source.clone(), m.note.clone());
        if fondue != *m {
            out.push(format!("{}{}", ici, id));
        }
    }
}

/// Les cotisations que `au_dela` nomme et que la surcouche `ecrit` change (`controler_l_au_dela`).
fn cotisations_reecrites(
    au_dela: &Option<BTreeMap<CleDeCotisationDsn, CotisationModifiee>>, ecrit: &Option<BTreeMap<CleDeCotisationDsn, CotisationModifiee>>, ici: &str,
    out: &mut Vec<String>,
) {
    for (cle, m) in au_dela.iter().flatten() {
        let Some(ms) = ecrit.as_ref().and_then(|e| e.get(cle)) else { continue };
        let mut fondue = m.clone();
        crate::bareme::cotisation_par_dessus(&mut fondue, ms);
        (fondue.source, fondue.note) = (m.source.clone(), m.note.clone());
        if fondue != *m {
            out.push(format!("{}cotisations_dsn.{}", ici, cle));
        }
    }
}

/// LE TAUX AT/MP DU SIEGE QUE LA PILE EMPILEE N'A PAS (`EpoquesDuBareme::empiler`, `taux_atmp_manque`) : toute paie calculee ici
/// le cotise, la pile qui la calcule le refuse en disant ce qu'il faut saisir. Seule la pile d'une paie importee s'en
/// passe (`Contexte::bareme_lu`).
fn exiger_le_taux_atmp(pile: &Pile) -> R<()> {
    match &pile.taux_atmp_manque {
        Some(pourquoi) => Err(pourquoi.clone()),
        None => Ok(()),
    }
}

/// LE TAUX AT/MP DU SIEGE POUR L'ANNEE `an`, tel que la case de la fiche `ent` le dit (`ChampsEntreprise::taux_atmp`,
/// datee comme toute la configuration), lue par la regle `lire` (`bareme::taux_atmp_de_l_annee`, celui de l'annee seule ;
/// `bareme::taux_atmp_applique`, celui que la paie applique), d'apres `socle_an`. Le taux qu'une piece atteste (`atmp_lu`, `Contexte::avec_le_taux_atmp_lu`) vaut pour une annee que la case ne dit pas.
fn taux_atmp_du_siege(
    lire: fn(&TauxAtmp, Annee, Option<&Pile>, bool) -> Option<R<TauxAtmp>>, atmp_lu: &Option<(Annee, socle::grandeurs::Taux)>, an: Annee, ent: &ChampsEntreprise, socle_an: Option<&Pile>,
) -> Option<R<TauxAtmp>> {
    let dit = ent.taux_atmp.as_ref().filter(|t| !t.est_vide());
    if let Some((a, v)) = atmp_lu {
        if *a == an && !dit.is_some_and(|t| t.valeur.is_some() && t.depuis.is_some_and(|d| d.annee() == an)) {
            return Some(Ok(TauxAtmp { valeur: Some(*v), ..TauxAtmp::default() }));
        }
    }
    lire(dit?, an, socle_an, crate::bareme::en_alsace_moselle(ent.code_postal.portee()))
}

/// Les cinq, dans l'ordre du plus structurel au plus chiffre.
fn controler(pile: &Pile, fiche: &ChampsEntreprise, eff: &EffectifsParAnnee, ou: &str) -> R<()> {
    controler_secteur(pile, fiche)?;
    controler_etablissements(fiche)?;
    controler_organisation_patronale(pile, fiche)?;
    controler_effectif(pile, eff, ou)?;
    controler_le_versement_mobilite(pile, fiche, eff)
}

/// LE `depuis` DU SMIC EN VIGUEUR a `jour` (la case reste toute sa liste dans la pile : `Contexte::smic`), et sa valeur.
pub fn smic_en_vigueur(liste: &[crate::forme_bareme::Datee<MontantUnitaire>], jour: &Jour) -> Option<(Jour, MontantUnitaire)> {
    let mut entrees: Vec<(Jour, MontantUnitaire)> = liste.iter().map(|e| (e.depuis, e.valeur)).collect();
    entrees.sort_by_key(|(j, _)| *j);
    entrees.into_iter().filter(|(j, _)| j <= jour).last()
}



// --------------------------------------------------------------- le Contexte

/// Le jour courant (UTC : sans fuseau, un jour local differe
/// entre minuit et l'heure locale). Au temps du moteur (`temps`) : la montre, ou le temps simule du banc et du rejeu.
pub fn jour_reel() -> Jour {
    socle::temps::jour_utc()
}

/// `PUPPETPAIE_AUJOURDHUI` (AAAA-MM-JJ) remplace l'horloge.
pub fn aujourdhui() -> R<Jour> {
    // LE TEMPS SIMULE (le banc d'essai, le rejeu d'un scenario : `temps`) fait foi : c'est lui qui dit quel jour on est.
    if socle::temps::simule() {
        return Ok(socle::temps::jour_de_paris());
    }
    Ok(match socle::temps::jour_pose() {
        Some(pose) => pose,
        None => jour_reel(),
    })
}

/// LA CLE D'UN SALARIE : celle de sa fiche dans `config/salaries.json`, interne au logiciel (aucun texte n'en fixe la
/// forme). Elle se retrouve d'un nom par `Contexte::cle_du_salarie`, ou se lit d'un fichier, d'une charge (`lire`, ou
/// `serde` : la meme chaine) ; un type a part, pour qu'elle ne se confonde pas avec un autre texte (un nom, un numero).
/// INFERENCE du code : une cle n'est jamais vide (`routes::fiches::cle_neuve` refuse de nommer une fiche sans
/// nom) ; rien de plus ne vaut pour toutes les cles qui existent (celles qu'un import ou un jeu d'essai a ecrites).
///
/// Salarié : une personne que la compagnie emploie ; `SalarieDuContrat`, la fiche figée d'un contrat.
///
/// Salarié : une personne que la compagnie emploie ; `SalarieDuContrat`, la fiche figée d'un contrat.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Deserialize, serde::Serialize)]
#[serde(try_from = "String", into = "String")]
pub struct IdSalarie(String);

impl IdSalarie {
    /// La cle ecrite `texte` ; vide ou faite de blancs (`socle::texte::blanc`), elle se refuse.
    pub fn lire(texte: &str) -> R<IdSalarie> {
        if texte.chars().all(socle::texte::blanc) {
            return Err(socle::refus!("clé de salarié vide"));
        }
        Ok(IdSalarie(texte.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for IdSalarie {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl TryFrom<String> for IdSalarie {
    type Error = socle::echec::Echec;
    fn try_from(s: String) -> R<IdSalarie> {
        IdSalarie::lire(&s)
    }
}

impl From<IdSalarie> for String {
    fn from(c: IdSalarie) -> String {
        c.0
    }
}

/// LE SALARIE TEL QU'ON LE DESIGNE : la cle de sa fiche, ou son nom, son prenom, son NIR (ce que tape la personne, ce
/// qu'une charge porte). Ce n'est pas une cle : il se resout en une, a un seul endroit (`Contexte::cle_du_salarie`).
/// Jamais vide ni fait de blancs : il ne designerait personne.
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(try_from = "String", into = "String")]
pub struct SalarieDesigne(String);

impl SalarieDesigne {
    /// Le salarie que `texte` designe ; vide ou fait de blancs, il se refuse.
    pub fn lire(texte: &str) -> R<SalarieDesigne> {
        if texte.chars().all(socle::texte::blanc) {
            return Err(socle::refus!("Le salarié n'est pas dit : donner sa clé ou son nom."));
        }
        Ok(SalarieDesigne(texte.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Une cle designe sa fiche.
impl From<IdSalarie> for SalarieDesigne {
    fn from(c: IdSalarie) -> SalarieDesigne {
        SalarieDesigne(c.0)
    }
}

impl std::fmt::Display for SalarieDesigne {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl TryFrom<String> for SalarieDesigne {
    type Error = socle::echec::Echec;
    fn try_from(s: String) -> R<SalarieDesigne> {
        SalarieDesigne::lire(&s)
    }
}

impl From<SalarieDesigne> for String {
    fn from(d: SalarieDesigne) -> String {
        d.0
    }
}

/// LA CLE D'UN SPECTACLE : celle de sa fiche dans `config/spectacles.json`, interne au logiciel. Elle se retrouve d'un nom
/// (titre, numero d'objet) par `Contexte::spectacle`, ou se lit d'un fichier, d'une charge (`lire`, ou `serde` :
/// la meme chaine) ; un type a part, pour qu'elle ne se confonde pas avec un autre texte. Jamais vide.
///
/// Spectacle : une production. Il s'archive à la main (`activer-fiche`), ou se range de lui-même au geste `ouverture`
/// après 24 mois sans engagement ni réactivation (ticket #621, `fiches::ranger_les_spectacles_endormis`), écrit comme à
/// la main ; archivé ou non, c'est sa case `actif` (`ChampsSpectacle::archivee`).
///
/// Spectacle : une production. Il s'archive à la main (`activer-fiche`), ou se range de lui-même au geste `ouverture`
/// après 24 mois sans engagement ni réactivation (ticket #621, `fiches::ranger_les_spectacles_endormis`), écrit comme à
/// la main ; archivé ou non, c'est sa case `actif` (`ChampsSpectacle::archivee`).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Deserialize, serde::Serialize)]
#[serde(try_from = "String", into = "String")]
pub struct IdSpectacle(String);

impl IdSpectacle {
    /// La cle ecrite `texte` ; vide, elle se refuse.
    pub fn lire(texte: &str) -> R<IdSpectacle> {
        if texte.is_empty() {
            return Err(socle::refus!("clé de spectacle vide"));
        }
        Ok(IdSpectacle(texte.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::ops::Deref for IdSpectacle {
    type Target = str;
    fn deref(&self) -> &str {
        &self.0
    }
}

impl AsRef<str> for IdSpectacle {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl std::borrow::Borrow<str> for IdSpectacle {
    fn borrow(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for IdSpectacle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl TryFrom<String> for IdSpectacle {
    type Error = socle::echec::Echec;
    fn try_from(s: String) -> R<IdSpectacle> {
        IdSpectacle::lire(&s)
    }
}

impl From<IdSpectacle> for String {
    fn from(c: IdSpectacle) -> String {
        c.0
    }
}

impl PartialEq<str> for IdSpectacle {
    fn eq(&self, autre: &str) -> bool {
        self.0 == autre
    }
}

impl PartialEq<&str> for IdSpectacle {
    fn eq(&self, autre: &&str) -> bool {
        self.0 == *autre
    }
}

impl PartialEq<String> for IdSpectacle {
    fn eq(&self, autre: &String) -> bool {
        self.0 == *autre
    }
}

impl PartialEq<IdSpectacle> for &str {
    fn eq(&self, autre: &IdSpectacle) -> bool {
        *self == autre.0
    }
}

impl PartialEq<IdSpectacle> for String {
    fn eq(&self, autre: &IdSpectacle) -> bool {
        *self == autre.0
    }
}

/// LA FICHE ENTREPRISE QU'UN DOCUMENT LIT : ses cases, et le dossier `gabarits/` de CETTE compagnie, ou il trouve son
/// modele, la signature, le logo ou le cachet. La compagnie vient du contexte, jamais d'une variable du processus : la
/// fenetre sert plusieurs compagnies dans le meme processus.
#[derive(Debug, Clone)]
pub struct EntrepriseDuDocument {
    pub fiche: ChampsEntreprise,
    pub gabarits: PathBuf,
}

impl std::ops::Deref for EntrepriseDuDocument {
    type Target = ChampsEntreprise;
    fn deref(&self) -> &ChampsEntreprise {
        &self.fiche
    }
}

/// Les donnees de la compagnie, lues une fois, et resolues a une date (`lue_au`).
#[derive(Debug, Clone)]
pub struct Contexte {
    pub racine: PathBuf,
    /// Le jour de la declaration (celui ou l'on demande si un taux de PAS vaut encore).
    pub date: Jour,
    /// La date a laquelle la configuration est lue : `date`, ou la periode payee (`au`).
    pub lue_au: Jour,
    /// Quel jour on est, pour les gardes du calendrier (distinct de `date`).
    pub aujourdhui: Jour,
    /// La fiche Employeur a `lue_au`.
    pub entreprise: ChampsEntreprise,
    /// Ce que le mur a lu du dossier de la compagnie (`LuDeLaCompagnie`) : les fiches telles qu'ecrites, datees (une
    /// periode se lit a sa date, `salarie_au`, `au`), les effectifs et les surcouches du bareme.
    pub lu: Arc<LuDeLaCompagnie>,
    /// Les fiches salaries a `lue_au` (celles qui existaient ce jour-la), dans l'ordre du fichier.
    pub salaries: IndexMap<IdSalarie, FicheSalarie>,
    /// Les fiches spectacles a `lue_au` (celles qui existaient ce jour-la), dans l'ordre du fichier.
    pub spectacles: IndexMap<IdSpectacle, ChampsSpectacle>,
    /// Le taux AT/MP d'une annee qu'une piece atteste, pour une compagnie qui n'en a pas encore pose
    /// (`avec_le_taux_atmp_lu`) ; en memoire seulement.
    atmp_lu: Option<(Annee, socle::grandeurs::Taux)>,
    /// Les taux qu'un ancien logiciel a appliques autrement que le texte, pour la seule comparaison d'une paie importee
    /// qui retombe sur ses ecarts connus (`avec_les_taux_appliques`) ; en memoire seulement.
    taux_appliques: Vec<TauxApplique>,
}

/// UN TAUX QU'UN ANCIEN LOGICIEL A APPLIQUE AUTREMENT QUE LE TEXTE, sur une paie importee qui retombe exactement sur
/// l'un de ses ecarts connus (`engagement::ecarts_connus`) : la rubrique de la cotisation `cotisation` dont la part `part`
/// porte le taux du texte `texte` le porte a `applique` (`bareme::bareme_applique`, son dernier etage). La comparaison refait
/// ainsi la paie telle que l'ancien logiciel l'a calculee, et ce qui en retombe (l'assiette de la CSG, les nets) ne se
/// compte pas pour un ecart. Rien ne s'ecrit.
#[derive(Debug, Clone, PartialEq)]
pub struct TauxApplique {
    pub cotisation: IdDeCotisation,
    pub part: crate::forme_bareme::Part,
    pub texte: socle::grandeurs::Taux,
    pub applique: socle::grandeurs::Taux,
}

/// LE BAREME D'UNE COMPAGNIE POUR UNE ANNEE, PAR EPOQUES : entre deux jours ou une valeur du bareme livre commence (le
/// `depuis` d'une valeur d'une case, d'une valeur datee en elle, d'un accord tel qu'il lie la compagnie,
/// `minima::lie_depuis`, du SMIC), le bareme est le meme ; chaque epoque est une pile et son premier jour, et un jour lit
/// la sienne sans rien calculer. Ses variables (`VariablesDuBareme`) ne changent pas. Une epoque se lit la premiere fois
/// qu'un jour la demande, et une seule fois ; une lecture qui refuse ne se garde pas (son refus dit le jour demande).
pub struct EpoquesDuBareme {
    variables: VariablesDuBareme,
    /// Le socle livre lu seul, sans organisation, au premier jour de l'annee qui le demande (`socle_seul`) : ce contre
    /// quoi l'organisation patronale de la fiche se reconnait (`Pile::organisation`), et son SMIC.
    seul: OnceLock<Arc<crate::forme_bareme::SocleLu>>,
    epoques: OnceLock<Partage>,
}

/// LES VARIABLES DU BAREME D'UNE COMPAGNIE POUR UNE ANNEE, lues a la porte (`Contexte::epoques`) : la compagnie, l'annee,
/// la fiche Employeur avec laquelle il s'empile, ses effectifs, le taux AT/MP qu'une piece atteste, la surcouche de
/// l'annee. Les memes variables font les memes epoques.
#[derive(PartialEq)]
struct VariablesDuBareme {
    racine: PathBuf,
    annee: Annee,
    fiche: ChampsEntreprise,
    effectifs: EffectifsParAnnee,
    atmp_lu: Option<(Annee, socle::grandeurs::Taux)>,
    surcouche: Surcouche,
}

/// LES EPOQUES DE L'ANNEE : leur premier jour, du plus ancien au plus recent (le 1er janvier d'abord), et chacune lue
/// avec l'organisation patronale reconnue, une fois qu'un jour l'a demandee.
struct Partage {
    organisation: Option<crate::forme_bareme::OrganisationPatronale>,
    debuts: Vec<Jour>,
    lues: Vec<OnceLock<Arc<Epoque>>>,
}

/// UNE EPOQUE : le socle lu, avant la convention et la compagnie (les tarifs et la couche de la convention s'y lisent,
/// que le bareme empile refuse ou non), et le bareme empile.
struct Epoque {
    socle: Arc<Pile>,
    empile: Result<Empile, Echec>,
}

/// LE BAREME EMPILE D'UNE EPOQUE : la pile (le taux AT/MP du siege, ou ce qui le refuse), et ce que son controle en dit
/// (`controler`).
struct Empile {
    pile: Arc<Pile>,
    controle: R<()>,
}

impl Partage {
    /// Les epoques que bornent les jours ou la lecture `lu` a vu une valeur commencer (`SocleLu::vues`), dans l'annee.
    fn de(annee: Annee, organisation: Option<crate::forme_bareme::OrganisationPatronale>, lu: &crate::forme_bareme::SocleLu) -> Partage {
        let premier = annee.premier_jour();
        let mut debuts: Vec<Jour> = lu.vues.iter().copied().filter(|j| j.annee() == annee && *j > premier).collect();
        debuts.push(premier);
        debuts.sort();
        debuts.dedup();
        Partage { organisation, lues: debuts.iter().map(|_| OnceLock::new()).collect(), debuts }
    }

    /// L'epoque de `jour`, un jour de l'annee.
    fn indice(&self, jour: &Jour) -> usize {
        self.debuts.partition_point(|d| d <= jour).saturating_sub(1)
    }
}

impl EpoquesDuBareme {
    /// LE SOCLE LIVRE LU SEUL, sans organisation ni compagnie, au premier jour `jour` de l'annee qui le demande : une case
    /// qui ne commence qu'en cours d'annee ne ferme pas les jours d'apres son debut. `Err` a part : une case exigee n'a
    /// encore aucune valeur ce jour-la ; rien n'est garde, et le jour suivant qui le demande le relit.
    fn socle_seul(&self, jour: &Jour) -> R<Result<Arc<crate::forme_bareme::SocleLu>, SansValeur>> {
        if let Some(seul) = self.seul.get() {
            return Ok(Ok(seul.clone()));
        }
        let lu = match crate::forme_bareme::lire_le_socle(jour, None)? {
            Ok(lu) => Arc::new(lu),
            Err(sans_valeur) => return Ok(Err(sans_valeur)),
        };
        Ok(Ok(self.seul.get_or_init(|| lu).clone()))
    }

    /// L'EPOQUE DE `jour` (un jour de l'annee), lue la premiere fois qu'un jour la demande. La premiere lecture borne les
    /// epoques : celle du socle seul quand la fiche ne dit pas d'organisation (c'est la meme lecture), sinon celle de `jour`
    /// avec l'organisation reconnue.
    fn epoque(&self, jour: &Jour) -> R<Result<Arc<Epoque>, SansValeur>> {
        let partage = match self.epoques.get() {
            Some(p) => p,
            None => {
                let seul = match self.socle_seul(jour)? {
                    Ok(s) => s,
                    Err(sans_valeur) => return Ok(Err(sans_valeur)),
                };
                let organisation = self.variables.fiche.organisation_patronale.dite().and_then(|o| seul.pile.organisation(o)).map(|(k, _)| k.clone());
                let (lu, le) = match &organisation {
                    None => (seul, *jour),
                    Some(o) => match crate::forme_bareme::lire_le_socle(jour, Some(o))? {
                        Ok(lu) => (Arc::new(lu), *jour),
                        Err(sans_valeur) => return Ok(Err(sans_valeur)),
                    },
                };
                let p = self.epoques.get_or_init(|| Partage::de(self.variables.annee, organisation, &lu));
                self.ranger(p, &lu, &le);
                p
            }
        };
        if let Some(e) = partage.lues[partage.indice(jour)].get() {
            return Ok(Ok(e.clone()));
        }
        Ok(crate::forme_bareme::lire_le_socle(jour, partage.organisation.as_ref())?.map(|lu| self.ranger(partage, &lu, jour)))
    }

    /// L'epoque de `jour` tiree de sa lecture `lu`, gardee.
    fn ranger(&self, partage: &Partage, lu: &crate::forme_bareme::SocleLu, jour: &Jour) -> Arc<Epoque> {
        let e = Arc::new(Epoque { socle: lu.pile.clone(), empile: self.empiler(lu) });
        partage.lues[partage.indice(jour)].get_or_init(|| e).clone()
    }

    /// LES TROIS ETAGES EMPILES (regle 8, le seul endroit qui le fait) sur le socle lu `lu` : la couche de la convention
    /// que la fiche nomme, ce que le bareme livre porte au-dela des seuils d'effectif franchis (`franchir_les_seuils`),
    /// la surcouche de la compagnie, le versement mobilite du siege (`versement_mobilite_du_siege`), puis le taux AT/MP
    /// du siege que la fiche dit (`taux_atmp_du_siege`) ; et le controle de la pile empilee (`controler_l_au_dela`,
    /// `controler`), avec les effectifs.
    fn empiler(&self, lu: &crate::forme_bareme::SocleLu) -> R<Empile> {
        let v = &self.variables;
        let chemin = surcouche(v.annee)?;
        let ou = chemin.texte();
        let mut pile = (*lu.pile).clone();
        if let Some(idcc) = v.fiche.idcc.dite() {
            if let Some(c) = convention(&pile, idcc)?.cloned() {
                fondre_la_convention(&mut pile, &c, idcc)?;
            }
        }
        // Les seuils franchis se posent avant la surcouche : ce qu'elle ecrit passe par-dessus.
        franchir_les_seuils(&mut pile, &v.effectifs)?;
        let au_dela = controler_l_au_dela(&pile, &v.surcouche, &v.effectifs, &ou);
        fondre_la_surcouche(&mut pile, v.surcouche.clone(), &ou)?;
        let siege = au_dela.and_then(|()| versement_mobilite_du_siege(&mut pile, &v.fiche, &v.effectifs));
        // Ce qui ne se reprend pas d'une autre annee dit pourquoi, et ce qu'il faut saisir (`taux_atmp_manque`, que
        // `exiger_le_taux_atmp` rend).
        (pile.taux_atmp, pile.taux_atmp_manque) = match taux_atmp_du_siege(crate::bareme::taux_atmp_applique, &v.atmp_lu, v.annee, &v.fiche, Some(&pile)) {
            Some(Ok(t)) => (Some(t), None),
            Some(Err(pourquoi)) => (None, Some(pourquoi)),
            None => (
                None,
                Some(crate::fiche::CaseARemplir::de_l_entreprise(crate::fiche::CaseEntreprise::TauxAtmp).refus(
                    socle::echec::Classe::TauxAtmpAbsent,
                    socle::mots!("Le code risque et le taux AT/MP de {} ne sont pas dits. Ils se lisent sur la notification de la CARSAT (compte AT/MP sur net-entreprises).",
                    v.annee),
                )),
            ),
        };
        let controle = siege.and_then(|()| controler(&pile, &v.fiche, &v.effectifs, &ou));
        // Le forfait social sur les contributions patronales de prevoyance n'est pas du sous un effectif
        // (`regles::SeuilsDEffectif::forfait_social`). C'est la loi, pas un choix de la compagnie : `seuils_effectif` ne controle que ce que
        // sa surcouche ecrit, et elle n'a rien a y ecrire. L'effectif est celui du code de la securite sociale (L. 130-1 :
        // « Au sens du présent code »), lu par `EffectifsParAnnee::atteint` comme tout seuil.
        if controle.is_ok() && pile.forfait_social.is_some() {
            let seuil = crate::regles::regles()?.effectifs.forfait_social.effectif;
            pile.forfait_social_du = crate::forme_bareme::ForfaitSocialDu::de_l_effectif(v.effectifs.atteint(seuil, v.annee)?);
        }
        Ok(Empile { pile: Arc::new(pile), controle })
    }

    /// LE BAREME EMPILE A `jour`, controle ; `taux_lus` : la pile d'une paie importee, dont les taux se lisent sur ses
    /// pieces (`bareme::EntrepriseLue::taux_lus`), sans le taux AT/MP du siege.
    fn lu_au(&self, jour: &Jour, taux_lus: bool) -> R<Arc<Pile>> {
        let epoque = self.epoque(jour)??;
        let empile = epoque.empile.as_ref().map_err(Echec::clone)?;
        if !taux_lus {
            exiger_le_taux_atmp(&empile.pile)?;
        }
        empile.controle.clone()?;
        Ok(empile.pile.clone())
    }

    /// LE BAREME A `jour`, un jour de son annee : la pile de son epoque, controlee.
    pub fn au(&self, jour: &Jour) -> R<Arc<Pile>> {
        self.lu_au(jour, false)
    }
}

/// CE QUE LE CALCUL LIT DU DOSSIER DE LA COMPAGNIE, lu d'avance par le mur (`mur::lu`), une fois par geste : les fiches
/// telles qu'ecrites, datees, lues par leur forme (`mur::lire_fiche_posee`), ses effectifs ecrits
/// (`config/effectifs.json`), les surcouches de son bareme (`config/baremes/<an>.json`), son catalogue des rubriques et
/// ses metiers crees ; un fichier qui ne se lit pas garde son refus, que seul le calcul qui en a
/// besoin rend. Le `Contexte` s'en construit (`Contexte::de`) sans rien lire.
#[derive(Debug)]
pub struct LuDeLaCompagnie {
    pub racine: PathBuf,
    pub entreprise: Arc<FicheEntrepriseDatee>,
    pub salaries: Arc<Salaries>,
    pub spectacles: Arc<Spectacles>,
    pub effectifs: R<Option<FichierEffectifs>>,
    /// Les surcouches que le dossier porte, par annee ; une annee absente n'en a pas.
    pub surcouches: BTreeMap<Annee, R<Surcouche>>,
    /// Son catalogue des rubriques, toutes ses epoques (`config/rubriques-compagnie.json` sur les rubriques livrees).
    pub catalogues: R<Arc<crate::catalogue::Catalogues>>,
    /// Ses metiers crees (`config/metiers-crees.json`) ; aucun sans le fichier.
    pub metiers_crees: R<Arc<Vec<crate::emplois::MetierCree>>>,
}

impl LuDeLaCompagnie {
    /// SON CATALOGUE DES RUBRIQUES, toutes ses epoques : le seul chemin ; son refus ne ferme que qui le lit.
    pub fn catalogues(&self) -> R<&crate::catalogue::Catalogues> {
        self.catalogues.as_deref().map_err(Clone::clone)
    }

    /// SES METIERS CREES : le seul chemin dans un geste ; leur refus ne ferme que qui les lit.
    pub fn metiers_crees(&self) -> R<&[crate::emplois::MetierCree]> {
        self.metiers_crees.as_deref().map(Vec::as_slice).map_err(Clone::clone)
    }

    /// Les regles de ses rubriques : ses copies, de la meme lecture que son catalogue (`Catalogues::regles`).
    pub fn regles(&self) -> R<crate::catalogue::Regles> {
        Ok(self.catalogues()?.regles())
    }
}

/// Les fiches spectacles a `jour` : celles qui existaient ce jour-la.
fn spectacles_au(s: &Spectacles, jour: &Jour) -> IndexMap<IdSpectacle, ChampsSpectacle> {
    s.fiches.iter().map(|(k, f)| (k.clone(), f.au(jour))).filter(|(_, c)| !c.est_vide()).collect()
}

/// La fiche du salarie `f` a `jour`, avec l'adresse du premier jour de son mois (`ChampsSalarie::avec_l_adresse_du_premier_jour`).
fn fiche_du_mois(f: &crate::fiche::FicheSalarieDatee, jour: &Jour) -> crate::fiche::ChampsSalarie {
    f.au(jour).avec_l_adresse_du_premier_jour(&f.au(&jour.mois_civil().premier_jour()))
}

/// Les fiches salaries a `jour` : celles qui existaient ce jour-la.
fn salaries_au(s: &Salaries, jour: &Jour) -> IndexMap<IdSalarie, FicheSalarie> {
    s.fiches
        .iter()
        .map(|(id, f)| (id, fiche_du_mois(f, jour)))
        .filter(|(_, c)| !c.est_vide())
        .map(|(id, champs)| (id.clone(), FicheSalarie { id: id.clone(), champs }))
        .collect()
}

/// Les fiches d'une compagnie et ce qu'elle a dit d'elle-meme, sous sa racine.
pub const ENTREPRISE: CheminRelatif = CheminRelatif::du_moteur("config/entreprise.json");
pub const SALARIES: CheminRelatif = CheminRelatif::du_moteur("config/salaries.json");
pub const SPECTACLES: CheminRelatif = CheminRelatif::du_moteur("config/spectacles.json");
pub const EFFECTIFS: CheminRelatif = CheminRelatif::du_moteur("config/effectifs.json");
/// Les baremes propres a la compagnie (`<annee>.json`), sous sa racine.
pub const BAREMES: CheminRelatif = CheminRelatif::du_moteur("config/baremes");

/// LA SURCOUCHE DE LA COMPAGNIE POUR L'ANNEE `an`, sous sa racine : `config/baremes/<an>.json`. Le seul ecrivain de ce
/// chemin : le bareme le lit, son controle le nomme, la raison d'un recalcul le reconnait (`engagement::etats`).
pub fn surcouche(an: Annee) -> R<CheminRelatif> {
    CheminRelatif::lire(&format!("{}/{}.json", BAREMES, an))
}

/// L'annee de la surcouche que `chemin` nomme, s'il en est une (`surcouche`, dont c'est la seule relecture).
pub fn annee_de_la_surcouche(chemin: &CheminRelatif) -> Option<Annee> {
    let an = chemin.texte().strip_prefix(BAREMES.texte())?.strip_prefix('/')?.strip_suffix(".json")?;
    // Un nom qui n'est pas une annee ne nomme pas une surcouche.
    let an = match socle::piece::Zone::lue(an, socle::piece::format::AnneeEnChiffres).valeur()? {
        Ok(a) => a,
        Err(_) => return None,
    };
    surcouche(an).is_ok_and(|c| c == *chemin).then_some(an)
}
/// Le fichier des organismes et contrats de la DSN, sous la compagnie.
pub const ORGANISMES: CheminRelatif = CheminRelatif::du_moteur("config/organismes.json");

impl Contexte {
    /// LE CONTEXTE DE CE QUE LE MUR A LU (`lu`), quel jour on est `aujourdhui`, a la date `date` : rien ne se lit.
    pub fn de(lu: Arc<LuDeLaCompagnie>, aujourdhui: Jour, date: Jour) -> Contexte {
        Contexte {
            racine: lu.racine.clone(),
            date,
            lue_au: date,
            aujourdhui,
            entreprise: lu.entreprise.au(&date),
            salaries: salaries_au(&lu.salaries, &date),
            spectacles: spectacles_au(&lu.spectacles, &date),
            lu,
            atmp_lu: None,
            taux_appliques: Vec::new(),
        }
    }

    /// LE CONTEXTE D'UNE PERIODE : la meme compagnie, sa configuration lue a `jour` (la fin de la periode payee). Le
    /// calcul d'une paie, la DSN d'un mois et leurs documents lisent tout par lui, jamais « tel qu'aujourd'hui ».
    pub fn au(&self, jour: &Jour) -> R<Contexte> {
        if *jour == self.lue_au {
            return Ok(self.clone());
        }
        Ok(Contexte {
            racine: self.racine.clone(),
            date: self.date,
            lue_au: *jour,
            aujourdhui: self.aujourdhui,
            entreprise: self.lu.entreprise.au(jour),
            salaries: salaries_au(&self.lu.salaries, jour),
            spectacles: spectacles_au(&self.lu.spectacles, jour),
            lu: self.lu.clone(),
            atmp_lu: self.atmp_lu.clone(),
            taux_appliques: self.taux_appliques.clone(),
        })
    }

    /// LES TAUX QU'UN ANCIEN LOGICIEL A APPLIQUES AUTREMENT QUE LE TEXTE (`TauxApplique`) : le meme contexte, dont la
    /// compagnie que la pile lit les porte (`entreprise_lue`), et la pile d'une paie avec eux
    /// (`bareme::bareme_applique`). Pour la seule comparaison d'une paie importee qui retombe exactement sur des ecarts
    /// connus : rien ne s'ecrit.
    pub fn avec_les_taux_appliques(mut self, taux: Vec<TauxApplique>) -> Contexte {
        self.taux_appliques = taux;
        self
    }

    /// LES EFFECTIFS QUE LA COMPAGNIE A ECRITS (`config/effectifs.json`, lu par le mur) ; aucun s'il n'existe pas.
    pub fn effectifs_ecrits(&self) -> R<Option<&FichierEffectifs>> {
        Ok(self.lu.effectifs.as_ref().map_err(Echec::clone)?.as_ref())
    }

    /// L'effectif de la compagnie tel que la fiche `fiche` et `config/effectifs.json` le disent
    /// (`EffectifsParAnnee::des_effectifs`).
    fn effectif_lu(&self, fiche: &ChampsEntreprise) -> R<EffectifsParAnnee> {
        Ok(EffectifsParAnnee::des_effectifs(self.effectifs_ecrits()?, fiche))
    }

    /// LE TAUX AT/MP QU'UNE PIECE ATTESTE : le meme contexte, qui lit pour l'annee `an` le taux AT/MP `valeur` (en
    /// pourcent) quand la compagnie n'a pas dit le sien pour cette annee (`taux_atmp_dit`). Ce taux est propre a
    /// l'etablissement, notifie par l'Assurance Maladie : il ne se devine pas, il se lit, ici du bulletin d'un autre
    /// logiciel qui l'a applique. Rien ne s'ecrit ; une compagnie qui a pose le sien garde le sien.
    pub fn avec_le_taux_atmp_lu(mut self, an: Annee, valeur: socle::grandeurs::Taux) -> Contexte {
        // Le taux tel qu'un bareme l'ecrit : sa forme la plus courte, un entier gardant sa decimale (`1.0`).
        self.atmp_lu = Some((an, socle::grandeurs::courte(valeur)));
        self
    }

    /// CE QU'UN CALCUL FAIT AU CONTEXTE D'UN MOIS (`du_mois`) PREND DE CELUI-CI, en plus du mois : la compagnie, le jour de
    /// la declaration, aujourd'hui, et ce qu'il porte en memoire seulement (le taux AT/MP qu'une piece atteste, les
    /// taux appliques). Deux contextes qui le disent egal calculent un mois de meme ; ce qu'un
    /// geste garde d'un tel calcul se garde sous lui (`engagement::etats::cle_du_mois`).
    pub fn ce_que_prend_un_calcul(&self) -> String {
        format!("{}|{:?}|{:?}|{:?}|{:?}", self.racine.display(), self.date, self.aujourdhui, self.atmp_lu, self.taux_appliques)
    }

    /// Le contexte du mois : sa configuration lue au dernier jour du mois.
    pub fn du_mois(&self, mois: Mois) -> R<Contexte> {
        self.au(&mois.dernier_jour())
    }

    /// La fiche Employeur a `jour`.
    pub fn entreprise_au(&self, jour: &Jour) -> ChampsEntreprise {
        if *jour == self.lue_au {
            return self.entreprise.clone();
        }
        self.lu.entreprise.au(jour)
    }

    /// La fiche salarie `cle` a `jour`. Refus : la fiche ne dit rien ce jour-la.
    pub fn salarie_au(&self, cle: &IdSalarie, jour: &Jour) -> R<FicheSalarie> {
        let (id, brute) = self
            .lu
            .salaries
            .fiches
            .get_key_value(cle)
            .ok_or_else(|| socle::echec::erreur(socle::echec::Classe::Manque, format!(concat!("« {} » n'a pas de fiche dans ", crate::page!(Salaries), "."), cle)))?;
        let champs = fiche_du_mois(brute, jour);
        if champs.est_vide() {
            // Ce qui manque est la date de sa fiche, qu'aucune case ne porte : le refus mene a la fiche.
            let ou = crate::fiche::OuRemplir::Salarie { cle: id.clone(), nom: self.nomme(cle) };
            return Err(crate::fiche::CaseARemplir { ou, case: None, dans: None, autres: Vec::new() }.refus(
                socle::echec::Classe::Manque,
                socle::mots!(
                    "La fiche de {} ne dit rien au {} : sa première valeur est postérieure. Dater sa fiche à partir de ce jour \
(« à partir du »).",
                    cle,
                    jour.jj_mm_aaaa()
                ),
            ));
        }
        Ok(FicheSalarie { id: id.clone(), champs })
    }

    /// Les cles des salaries qu'on peut encore embaucher (les archives restent dans `salaries`).
    pub fn salaries_actifs(&self) -> Vec<&IdSalarie> {
        self.salaries.iter().filter(|(_, v)| !v.archivee()).map(|(k, _)| k).collect()
    }

    /// LA CASE DES PERMANENTS, SUR UNE PERIODE : la fiche Employeur dit-elle, a un jour au moins de `debut..=fin`, que la
    /// compagnie emploie des salaries payes au mois (`emploie_des_permanents`, datee par son historique) ? Une case
    /// jamais cochee ne le dit pas.
    /// La seule lecture de la case : elle ne regle que ce que le moteur PROPOSE (un CDI ou un CDD neuf), jamais ce qui est
    /// du a un permanent deja engage (`engagement::permanents::Permanents`). Lue au premier jour, puis a chaque jour ou
    /// la case change dans la periode.
    pub fn emploie_des_permanents_pendant(&self, periode: &socle::date::Periode) -> bool {
        self.lu.entreprise.emploie_des_permanents.as_deref().is_some_and(|liste| {
            std::iter::once(periode.debut())
                .chain(liste.iter().filter_map(|e| e.depuis).filter(|j| *j > periode.debut() && periode.contient(j)))
                .any(|j| crate::fiche::valeur_au(liste, &j).oui())
        })
    }

    /// Idem pour les spectacles.
    pub fn spectacles_actifs(&self) -> Vec<&IdSpectacle> {
        self.spectacles.iter().filter(|(_, v)| !v.archivee()).map(|(k, _)| k).collect()
    }

    /// LE JOUR QU'ON EST, tel qu'un calcul le lit (`aujourdhui`, lu une fois par le mur).
    pub fn aujourdhui_lu(&self) -> Jour {
        self.aujourdhui
    }

    /// L'effectif de la compagnie (`config/effectifs.json`).
    pub fn effectif(&self) -> R<EffectifsParAnnee> {
        self.effectif_lu(&self.entreprise)
    }

    /// Le jour du mois suivant ou la DSN est due (`regles::EcheanceDeLaDsn`) ; un effectif inconnu compte sous le seuil
    /// (`EffectifsParAnnee::atteint`).
    pub fn echeance_dsn(&self) -> R<u32> {
        let regles = crate::regles::regles()?;
        let r = &regles.effectifs.echeance_de_la_dsn;
        Ok(if self.effectif()?.atteint(r.effectif, self.aujourdhui_lu().annee())? { r.jour } else { r.jour_sinon }.a_ecrire())
    }

    /// LES CONVENTIONS QUE LE SOCLE SERT (`par_convention`), lues par leur forme : celles du socle livre en vigueur
    /// aujourd'hui. Elles ne dependent d'aucune compagnie : la fiche qui n'a pas encore choisi la sienne les propose.
    pub fn conventions_servies(&self) -> R<BTreeMap<Idcc, crate::forme_bareme::Convention>> {
        let jour = self.aujourdhui;
        let socle = socle_livre_au(&jour)??;
        Ok(socle.par_convention.clone())
    }

    /// Le dossier des gabarits de la compagnie.
    pub fn gabarits(&self) -> PathBuf {
        self.racine.join(GABARITS)
    }

    /// La fiche Employeur de ce contexte, telle qu'un document la lit.
    pub fn entreprise_et_gabarits(&self) -> EntrepriseDuDocument {
        self.pour_un_modele(&self.entreprise)
    }

    /// LE BAREME DE L'ANNEE `an` POUR LA FICHE EMPLOYEUR `fiche` (`EpoquesDuBareme`), garde d'un geste a l'autre tant que
    /// ses variables (`VariablesDuBareme`) sont les memes : une compagnie et une annee gardent un bareme, celui de leurs
    /// variables presentes ; une lecture qui refuse ne se garde pas.
    fn epoques(&self, an: Annee, fiche: &ChampsEntreprise) -> R<Arc<EpoquesDuBareme>> {
        type Garde = Mutex<HashMap<(PathBuf, Annee), Arc<EpoquesDuBareme>>>;
        static GARDE: OnceLock<Garde> = OnceLock::new();
        let garde = GARDE.get_or_init(|| Mutex::new(HashMap::new()));
        let variables = VariablesDuBareme {
            racine: self.racine.clone(),
            annee: an,
            fiche: fiche.clone(),
            effectifs: self.effectif_lu(fiche)?,
            atmp_lu: self.atmp_lu,
            surcouche: self.surcouche_de_l_annee(an)?,
        };
        let cle = (self.racine.clone(), an);
        let mut tenue = socle::memoire::tenu(garde);
        if let Some(gardee) = tenue.get(&cle).filter(|g| g.variables == variables) {
            return Ok(gardee.clone());
        }
        if tenue.len() >= socle::fichiers::CACHE_MAX {
            tenue.clear();
        }
        let e = Arc::new(EpoquesDuBareme { variables, seul: OnceLock::new(), epoques: OnceLock::new() });
        tenue.insert(cle, e.clone());
        Ok(e)
    }

    /// LE SOCLE LIVRE EN VIGUEUR A `jour`, l'epoque de ce jour du bareme de la compagnie avant sa convention, sa
    /// surcouche et son taux AT/MP. Ce contre quoi une organisation patronale se reconnait (`Pile::organisation`).
    /// `Ok(Err)` : une case exigee du bareme livre n'a encore aucune valeur ce jour-la ; `Err` : tout le reste (le
    /// disque, un socle illisible).
    pub fn socle_au(&self, jour: &Jour) -> R<Result<Arc<Pile>, SansValeur>> {
        Ok(self.epoques(jour.annee(), &self.entreprise_au(jour))?.epoque(jour)?.map(|e| e.socle.clone()))
    }

    /// L'ORGANISATION PATRONALE `o` (la case de la fiche Employeur, un alias peut-etre) RECONNUE DANS LE SOCLE EN
    /// VIGUEUR A `jour` (`socle_au`, `Pile::organisation`, la seule porte) : sa cle, celle que nomment les signataires
    /// d'un accord (`minima::signataire`). `None` : la fiche n'en dit pas, ou ce socle ne la couvre pas (le bareme la
    /// refuse alors, `controler_organisation_patronale`).
    pub fn organisation_reconnue(&self, jour: &Jour, o: Option<&crate::forme_bareme::OrganisationPatronale>) -> R<Option<crate::forme_bareme::OrganisationPatronale>> {
        let Some(o) = o else { return Ok(None) };
        Ok(self.socle_au(jour)??.organisation(o).map(|(k, _)| k.clone()))
    }

    /// LE LOGICIEL LIVRE-T-IL DE QUOI CALCULER UNE PAIE A `jour` POUR CETTE COMPAGNIE : le bareme livre de ce jour et,
    /// quand la fiche Employeur nomme sa convention, la couche de celle-ci dans le socle de l'epoque, les memes lectures
    /// que le bareme empile. `Ok(Err)` : ce que le logiciel ne livre pas (`RienDeLivre`) ; `Err` : tout le reste (le
    /// disque, une surcouche ou un socle illisibles).
    pub fn de_quoi_calculer(&self, jour: &Jour) -> R<Result<(), RienDeLivre>> {
        let ent = self.entreprise_au(jour);
        let epoque = match self.epoques(jour.annee(), &ent)?.epoque(jour)? {
            Ok(e) => e,
            Err(avant) => return Ok(Err(RienDeLivre::Bareme(avant))),
        };
        let Some(idcc) = ent.idcc.dite() else { return Ok(Ok(())) };
        Ok(convention(&epoque.socle, idcc).map(|_| ()))
    }

    /// LES TARIFS DE LA CONVENTION QUE LA FICHE ENTREPRISE NOMME A `jour` (`tarifs_conventionnels`), lus dans le socle que
    /// le bareme de l'annee reprend, a l'epoque de `jour`, et la couche de cette convention, comme le bareme les fond
    /// (`fondre_la_convention`). Rien d'autre ne les change (ni la surcouche de la compagnie, ni son taux AT/MP, ni le
    /// controle du bareme) : ce qui ferait refuser le bareme empile ne les cache pas. `None` : le logiciel n'a pas le
    /// bareme de l'annee, ou ni le socle ni la convention n'en fixent. `Ok(Err)` : ce que la compagnie a pose empeche de
    /// les lire (sa surcouche `config/baremes/<an>.json` ne se lit pas, ou sa convention n'a pas de couche dans le socle de
    /// l'annee) ; une lecture qui peut s'en passer le dit et continue, le calcul le refuse.
    pub fn tarifs_conventionnels(&self, jour: &Jour) -> R<Result<Option<crate::forme_bareme::Tarifs>, socle::echec::Echec>> {
        let ent = self.entreprise_au(jour);
        let epoques = match self.epoques(jour.annee(), &ent) {
            Ok(e) => e,
            // La surcouche de la compagnie qui ne se lit pas (sa forme, ou le disque) : dit, pas avale.
            Err(ne_se_lit_pas) => return Ok(Err(ne_se_lit_pas)),
        };
        let epoque = match epoques.epoque(jour)? {
            Ok(e) => e,
            Err(_sans_bareme) => return Ok(Ok(None)),
        };
        let de_la_convention = match ent.idcc.dite() {
            Some(idcc) => match convention(&epoque.socle, idcc) {
                Ok(couche) => couche.and_then(|c| c.tarifs_conventionnels.clone()),
                Err(non_couverte) => return Ok(Err(non_couverte.into())),
            },
            None => None,
        };
        // La couche de la convention remplace les tarifs du socle, comme a la fonte.
        Ok(Ok(match de_la_convention {
            Some(de_la_convention) => Some(de_la_convention),
            None => epoque.socle.tarifs_conventionnels.clone(),
        }))
    }

    /// LA SURCOUCHE DE LA COMPAGNIE POUR L'ANNEE `an` (`config/baremes/<an>.json`), un fichier de la compagnie ; `None` :
    /// elle n'en a pas. Une surcouche illisible refuse, sans classe ; le disque qui refuse, de sa classe.
    pub fn surcouche_de(&self, an: Annee) -> R<Option<Surcouche>> {
        match self.lu.surcouches.get(&an) {
            Some(lue) => lue.clone().map(Some),
            None => Ok(None),
        }
    }

    /// LA SURCOUCHE DE L'ANNEE `an` QUE LE BAREME EMPILE : celle de la compagnie ; sans elle, la compagnie n'a rien
    /// change au bareme livre. Une surcouche illisible, le disque : `Err`.
    fn surcouche_de_l_annee(&self, an: Annee) -> R<Surcouche> {
        Ok(match self.surcouche_de(an)? {
            Some(s) => s,
            None => Surcouche {
                annee: an,
                socle: std::marker::PhantomData,
                quoi: None,
                versement_mobilite: None,
                rubriques: None,
                cotisations_dsn: None,
                par_statut: None,
                par_nature: None,
                source: None,
                note: None,
            },
        })
    }

    /// LE JOUR OU SE LIT LE TAUX AT/MP DE L'ANNEE `an` : aujourd'hui dans l'annee en cours, son dernier jour pour une
    /// annee passee, son premier pour une annee a venir.
    fn jour_du_taux_atmp(&self, an: Annee) -> Jour {
        match self.aujourdhui.annee() {
            a if a < an => an.premier_jour(),
            a if a > an => an.dernier_jour(),
            _ => self.aujourdhui,
        }
    }

    /// LE TAUX AT/MP PROPRE A L'ANNEE `an` (la paie, en l'attendant, applique celui d'avant : `bareme::taux_atmp_applique`) : celui que la fiche Employeur dit (`taux_atmp`), lue au
    /// jour de l'annee (`jour_du_taux_atmp`), avec sa date et d'ou il vient (`taux_atmp_du_siege`). `Some(Err)` : le taux
    /// de l'annee manque, ou un socle illisible ; `None` : aucun code dit. Tout ce qui demande « le taux de l'annee
    /// est-il pose ? » lit ici.
    pub fn taux_atmp_de(&self, an: Annee) -> Option<R<TauxAtmp>> {
        let jour = self.jour_du_taux_atmp(an);
        let socle_an = match socle_livre_au(&jour) {
            Ok(s) => s,
            Err(e) => return Some(Err(e)),
        };
        taux_atmp_du_siege(crate::bareme::taux_atmp_de_l_annee, &self.atmp_lu, an, &self.entreprise_au(&jour), socle_an.as_ref().ok().map(|s| &**s))
    }

    /// LE TAUX DE L'ANNEE `an` EST-IL ENCORE ATTENDU de la CARSAT, au siege, celui d'avant s'appliquant en attendant
    /// (`bareme::taux_atmp_applique`) ? Son manque dit la phrase.
    pub fn taux_atmp_attendu(&self, an: Annee) -> Option<Echec> {
        let manque = match self.taux_atmp_de(an)? {
            Err(e) if e.classe == Some(socle::echec::Classe::TauxAtmpAbsent) => e,
            _ => return None,
        };
        let dit = self.entreprise_au(&self.jour_du_taux_atmp(an)).taux_atmp?;
        matches!(crate::bareme::taux_atmp_applique(&dit, an, None, true), Some(Ok(_))).then_some(manque)
    }

    /// TOUS LES TAUX DE L'ANNEE `an` ENCORE ATTENDUS : celui du siege (`taux_atmp_attendu`), puis celui de chaque autre
    /// etablissement que la paie cotise a son taux d'avant, nomme.
    pub fn taux_atmp_attendus(&self, an: Annee) -> R<Vec<Echec>> {
        let jour = self.jour_du_taux_atmp(an);
        let socle_an = socle_livre_au(&jour)?.ok();
        let mut attendus: Vec<Echec> = self.taux_atmp_attendu(an).into_iter().collect();
        for e in self.entreprise_au(&jour).secondaires() {
            let Some(dit) = e.taux_atmp.as_ref().filter(|t| !t.est_vide()) else { continue };
            let alsace_moselle = crate::bareme::en_alsace_moselle(e.code_postal.portee());
            let manque = match crate::bareme::taux_atmp_de_l_annee(dit, an, socle_an.as_deref(), alsace_moselle) {
                Some(Err(m)) if m.classe == Some(socle::echec::Classe::TauxAtmpAbsent) => m,
                _ => continue,
            };
            if !matches!(crate::bareme::taux_atmp_applique(dit, an, socle_an.as_deref(), alsace_moselle), Some(Ok(_))) {
                continue;
            }
            let nom = match e.libelle.portee().filter(|l| !l.trim().is_empty()) {
                Some(l) => l.to_string(),
                None => e.nic.dite().map(ToString::to_string).into_iter().collect(),
            };
            attendus.push(manque.reformuler(|p| format!("Établissement « {} » : {}", nom, p)));
        }
        Ok(attendus)
    }

    /// La compagnie a-t-elle dit son taux AT/MP pour l'annee `an` (sa fiche le porte avec cette annee) ? Sinon, celui
    /// qu'une piece atteste se lit (`avec_le_taux_atmp_lu`).
    pub fn taux_atmp_dit(&self, an: Annee) -> bool {
        let jour = self.jour_du_taux_atmp(an);
        self.entreprise_au(&jour).taux_atmp.is_some_and(|t| t.valeur.is_some() && t.depuis.is_some_and(|d| d.annee() == an))
    }

    /// LE BAREME DE `jour` AVANT SON CONTROLE (le socle, la convention, la surcouche de la compagnie) : ce contre quoi une
    /// fiche qu'on enregistre se controle avant d'etre ecrite (`controler_etablissements`). `Ok(Err)` : une case exigee
    /// du bareme livre n'a encore aucune valeur ce jour-la.
    pub fn bareme_fondu(&self, jour: &Jour) -> R<Result<Pile, SansValeur>> {
        let epoque = match self.epoques(jour.annee(), &self.entreprise)?.epoque(jour)? {
            Ok(e) => e,
            Err(sans_valeur) => return Ok(Err(sans_valeur)),
        };
        let empile = epoque.empile.as_ref().map_err(Echec::clone)?;
        exiger_le_taux_atmp(&empile.pile)?;
        Ok(Ok((*empile.pile).clone()))
    }

    /// LES CONTRIBUTIONS DE BRANCHE QUE LA COMPAGNIE DOIT EN DSN A CE JOUR (`bareme::contributions_dues`) : celles de la
    /// couche de la convention que la fiche Employeur nomme ce jour-la, dans le socle de l'annee (la meme liste que le
    /// bareme fondu porte), sauf celle qui n'a aucune part pour la compagnie. Un bareme que l'effectif ou le taux AT/MP
    /// rendent illisible les a quand meme : seule celle qui depend de la representation du personnel porte alors ce qui
    /// empeche de la savoir due. Une annee sans socle, ou une fiche sans convention couverte, n'en a aucune (le refus se
    /// dit au bareme).
    pub fn contributions_dues(&self, jour: &Jour) -> R<Vec<(crate::forme_bareme::ContributionDsn, Option<socle::echec::Echec>)>> {
        let lire = |couche: &CoucheConvention| {
            (couche.contributions_dsn.iter().flatten().cloned().collect::<Vec<_>>(), couche.contributions_conventionnelles.iter().flatten().cloned().collect::<Vec<_>>())
        };
        let Some((dsn, conventionnelles)) = self.dans_la_couche(jour, lire)? else {
            return Ok(Vec::new());
        };
        if dsn.is_empty() {
            return Ok(Vec::new());
        }
        let lue = self.entreprise_lue(jour);
        Ok(crate::bareme::contributions_dues(&dsn, &conventionnelles, lue.as_ref()))
    }

    /// Ce que `lire` tire de la couche de la convention que la fiche Employeur nomme a `jour`, dans le socle de ce jour ;
    /// `None` : un bareme livre sans valeur ce jour-la (`SansValeur`), une fiche sans convention, ou une convention que le
    /// socle ne couvre pas.
    fn dans_la_couche<T>(&self, jour: &Jour, lire: impl FnOnce(&CoucheConvention) -> T) -> R<Option<T>> {
        let ent = self.entreprise_au(jour);
        let Some(idcc) = ent.idcc.dite() else { return Ok(None) };
        let Ok(socle_an) = crate::forme_bareme::lire_le_socle(jour, ent.organisation_patronale.dite())? else {
            return Ok(None);
        };
        Ok(convention(&socle_an.pile, idcc)?.map(lire))
    }

    /// LA CONVENTION QUE LA FICHE ENTREPRISE NOMME A `jour` FAIT-ELLE DEPENDRE UNE CONTRIBUTION DE LA REPRESENTATION DU
    /// PERSONNEL (`par_representation` de ses `contributions_conventionnelles` : le FNAS de la CCNEAC, article III.3.1) ?
    /// Lu dans la couche de la convention du socle de l'annee, comme `contributions_dsn` ; une annee sans socle, ou une
    /// fiche sans convention, n'en a aucune.
    pub fn contribution_par_representation(&self, jour: &Jour) -> R<bool> {
        let depend = |couche: &CoucheConvention| couche.contributions_conventionnelles.iter().flatten().any(|c| c.par_representation.as_ref().is_some_and(|p| !p.is_empty()));
        Ok(self.dans_la_couche(jour, depend)?.is_some_and(|d| d))
    }

    /// Le bareme resolu a ce jour, garde et partage : il se lit sans se copier ; ce qui le change (la pile d'un contrat,
    /// `bareme::bareme_applique` ; la surcharge d'un etablissement) en part.
    pub fn bareme(&self, jour: &Jour) -> R<Arc<Pile>> {
        let ent = self.entreprise_au(jour);
        self.epoques(jour.annee(), &ent)?.au(jour)
    }

    /// LE BAREME A CE JOUR DE LA COMPAGNIE TELLE QUE LA PILE LA LIT (`entreprise_lue`) : `bareme`, et, pour une paie
    /// importee (`bareme::EntrepriseLue::taux_lus` : ses taux se lisent sur ses pieces, la pile ne fait que ranger ses
    /// bases), sans le taux AT/MP du siege, que l'ancien logiciel a applique : la compagnie n'a pas a le dire pour qu'on
    /// lise ce qu'il a paye.
    pub fn bareme_lu(&self, jour: &Jour, lue: &crate::bareme::EntrepriseLue) -> R<Arc<Pile>> {
        self.epoques(jour.annee(), &lue.fiche)?.lu_au(jour, lue.taux_lus)
    }

    /// LA COMPAGNIE TELLE QUE LA PILE DU BAREME LA LIT a `jour` (`bareme::bareme_applique`) : sa fiche a ce jour, et son
    /// effectif de l'annee.
    pub fn entreprise_lue(&self, jour: &Jour) -> R<crate::bareme::EntrepriseLue> {
        let fiche = self.entreprise_au(jour);
        let epoques = self.epoques(jour.annee(), &fiche)?;
        let lu = &epoques.variables.effectifs;
        Ok(crate::bareme::EntrepriseLue {
            fiche,
            effectif: lu.valeur(jour.annee()),
            cse: lu.cse(jour.annee())?,
            effectifs: lu.clone(),
            cinquante: lu.cinquante(jour.annee())?,
            taux_lus: false,
            taux_appliques: self.taux_appliques.clone(),
        })
    }

    /// Le plafond de la Securite sociale de l'annee, ses deux valeurs en euros entiers, d'apres la fiche Employeur de ce
    /// contexte.
    pub fn plafond_securite_sociale(&self, annee: Annee) -> R<crate::plafond::Pss> {
        let jour = annee.premier_jour();
        let pile = self.epoques(annee, &self.entreprise)?.au(&jour)?;
        let plafond = pile.plafond_securite_sociale.as_ref().map(|p| crate::plafond::Pss::en_euros_entiers(p.mensuel, p.horaire));
        match plafond.filter(|p| !p.mensuel().est_nul() && !p.horaire().est_nul()) {
            Some(p) => Ok(p),
            None => Err(socle::echec::refus_avec(
                socle::du_logiciel!("Le barème de l'année n'a pas le plafond de la Sécurité sociale."),
                Lieu {
                    detail: Some(format!(
                        "Pas de plafond de Sécurité sociale pour {} dans \
config/baremes/{}.json : ajouter la section \
plafond_securite_sociale ({{\"mensuel\": ..., \"horaire\": ...}}), \
relevée sur la table des paramètres du BOSS (PSS_M_METROP, \
PSS_H_METROP).",
                        annee, annee
                    )),
                    ..Lieu::default()
                },
            )),
        }
    }

    /// Le SMIC horaire applicable a la date (le bareme liste les revalorisations ; la derniere dont `depuis <= date`
    /// gagne). Le SMIC est la loi : il ne depend ni de la convention ni de la compagnie, et seul le socle le porte ; il se
    /// lit dans le socle livre, sans rien demander a la fiche Employeur. Un bareme livre sans valeur ce jour-la, ou un
    /// SMIC qu'il ne dit pas a ce jour, se refuse.
    pub fn smic(&self, jour: &Jour) -> R<MontantUnitaire> {
        match self.smic_livre(jour)? {
            Ok(Some(v)) => Ok(v),
            Ok(None) => Err(socle::refus!("Aucun SMIC applicable au {} dans le barème.", jour.iso())),
            Err(sans_valeur) => Err(sans_valeur.into()),
        }
    }

    /// `smic`, pour une lecture qui s'en passe (l'aide d'une ligne, qui met le SMIC par-dessus les minimums de la
    /// convention) : `Ok(None)`, le socle ne dit pas de SMIC a ce jour ; `Err` (a part), le bareme livre n'a pas de
    /// valeur ce jour-la.
    pub fn smic_livre(&self, jour: &Jour) -> R<Result<Option<MontantUnitaire>, SansValeur>> {
        let seul = match self.epoques(jour.annee(), &self.entreprise_au(jour))?.socle_seul(jour)? {
            Ok(s) => s,
            Err(sans_valeur) => return Ok(Err(sans_valeur)),
        };
        Ok(Ok(smic_en_vigueur(&seul.pile.smic_horaire, jour).map(|(_, v)| socle::grandeurs::courte(v))))
    }

    /// Les autres etablissements que la fiche dit en dernier (ouverts ou fermes depuis), hors le siege : ce que l'ecran en
    /// montre.
    pub fn etablissements_dits(&self) -> Vec<crate::fiche::Etablissement> {
        let derniere = self.lu.entreprise.etablissements.as_deref().and_then(|l| l.iter().max_by_key(|d| d.depuis)).and_then(|d| d.valeur.dite());
        let principal = self.entreprise.nic_principal();
        derniere.into_iter().flatten().filter(|e| e.nic.dite() != principal).cloned().collect()
    }

    /// La fiche Employeur d'un mois : lue au dernier jour du mois, avec chaque autre etablissement ouvert un
    /// jour au moins du mois (`etablissements_entre`).
    pub fn entreprise_du_mois(&self, mois: Mois) -> ChampsEntreprise {
        let dernier = mois.dernier_jour();
        let mut ent = self.entreprise_au(&dernier);
        if let Some(l) = etablissements_entre(self.lu.entreprise.etablissements.as_deref(), &Periode::du_mois(mois)) {
            ent.etablissements = Some(l);
        }
        ent
    }

    /// La fiche Employeur `ent` telle qu'un document de cette compagnie la lit (`EntrepriseDuDocument`).
    pub fn pour_un_modele(&self, ent: &ChampsEntreprise) -> EntrepriseDuDocument {
        EntrepriseDuDocument { fiche: ent.clone(), gabarits: self.gabarits() }
    }

    /// Le numero de licence de la fiche Employeur a la date (`None` : pas de licence).
    pub fn licence(&self, jour: &Jour) -> Option<String> {
        self.entreprise_au(jour).licence_spectacle
    }

    /// CE QUE LES FICHES DE LA COMPAGNIE PORTENT ET QUE LE MOTEUR NE LIT PAS (`fiche::non_lus`) : l'entreprise, chaque
    /// salarie, chaque spectacle, dans l'ordre des fichiers.
    pub fn non_lus(&self) -> Vec<crate::fiche::NonLu> {
        use crate::fiche::{non_lus, FicheNommee};
        let f = &self.lu;
        let mut out = non_lus(&*f.entreprise, &FicheNommee::Entreprise);
        for (k, s) in &f.salaries.fiches {
            out.extend(non_lus(s, &FicheNommee::Salarie(k.clone())));
        }
        for (k, s) in &f.spectacles.fiches {
            out.extend(non_lus(s, &FicheNommee::Spectacle(k.clone())));
        }
        out
    }

    /// CE QUE DISENT LES FICHES `nom` QUI NE SE LISENT PAS (`fiche::FichierDeFiches::illisibles`), une phrase chacune.
    pub fn fiches_illisibles(&self, nom: crate::fiche::NomDeFiche) -> Vec<String> {
        use crate::fiche::NomDeFiche as N;
        let gardees = match nom {
            N::Salarie => &self.lu.salaries.illisibles,
            N::Spectacle => &self.lu.spectacles.illisibles,
            N::Entreprise => return Vec::new(),
        };
        gardees.keys().map(|k| crate::fiche::fiche_illisible_dite(nom, k)).collect()
    }

    /// LES VALEURS A SAISIR DE NOUVEAU : celles des fiches que le type de leur case ne lit plus, dans l'ordre des fichiers.
    pub fn a_redire(&self) -> Vec<crate::fiche::ValeurARedire> {
        crate::fiche::valeurs_a_redire(self.non_lus())
    }

    /// CE QUI SE FAIT DE CES SALARIES ET DE CES SPECTACLES ATTEND-IL UNE VALEUR A SAISIR DE NOUVEAU ? Lue vide, elle fausserait
    /// en silence ce qui la lit : une paie (`fiche::CeQueRegleUneCase::LaPaie`) ou un ecrit (`UnEcrit`), dit par `quoi`,
    /// refuse (`Classe::ValeurARedire`), et lui seul, tant qu'une case qu'il lit ne se lit pas dans la fiche de
    /// l'employeur, de l'un de ces salaries ou de ces spectacles. Le reste se fait. `depuis` : le premier jour ou il lit les
    /// fiches (le debut du contrat ; aujourd'hui s'il est plus tot) ; une valeur remplacee avant n'est lue de rien et
    /// n'arrete rien. `None` : on ne le sait pas, toutes comptent.
    pub fn exiger_lisible<'a>(&self, quoi: crate::fiche::CeQueRegleUneCase, depuis: Option<Jour>, salaries: impl IntoIterator<Item = &'a IdSalarie>, spectacles: impl IntoIterator<Item = &'a IdSpectacle>) -> R<()> {
        use crate::fiche::{a_redire, FicheNommee};
        let f = &self.lu;
        let mut attend = a_redire(&*f.entreprise, &FicheNommee::Entreprise);
        for k in salaries {
            attend.extend(f.salaries.fiches.get(k).into_iter().flat_map(|s| a_redire(s, &FicheNommee::Salarie(k.clone()))));
        }
        for k in spectacles {
            attend.extend(f.spectacles.fiches.get(k).into_iter().flat_map(|s| a_redire(s, &FicheNommee::Spectacle(k.clone()))));
        }
        let depuis = depuis.map(|d| d.min(self.aujourdhui));
        match attend.iter().find(|v| v.arrete(quoi, depuis)) {
            None => Ok(()),
            Some(v) => Err(socle::echec::erreur(socle::echec::Classe::ValeurARedire, socle::mots!("Une valeur de {} ne se lit plus : la saisir de nouveau.", self.fiche_dite(&v.fiche)))),
        }
    }

    /// « la fiche Employeur », « la fiche de Solène Marchetot » (sa cle, si elle ne le nomme pas), « la fiche du
    /// spectacle « Titre » ».
    pub fn fiche_dite(&self, f: &crate::fiche::FicheNommee) -> String {
        use crate::fiche::FicheNommee;
        match f {
            FicheNommee::Entreprise => "la fiche Employeur".to_string(),
            FicheNommee::Salarie(k) => format!("la fiche de {}", self.nomme(k)),
            FicheNommee::Spectacle(k) => match self.spectacles.get(k).and_then(|s| s.titre.clone()) {
                Some(t) => format!("la fiche du spectacle « {} »", t),
                None => format!("la fiche du spectacle {}", k),
            },
        }
    }

    /// La fiche Employeur telle qu'ecrite, datee.
    pub fn entreprise_brute(&self) -> &FicheEntrepriseDatee {
        &self.lu.entreprise
    }

    /// La fiche salarie `cle` telle qu'ecrite, datee, `None` si la cle est inconnue.
    pub fn salarie_brut(&self, cle: &IdSalarie) -> Option<&FicheSalarieDatee> {
        self.lu.salaries.fiches.get(cle)
    }

    /// La fiche spectacle `cle` telle qu'ecrite, datee, `None` si la cle est inconnue.
    pub fn spectacle_brut(&self, cle: &str) -> Option<&FicheSpectacleDatee> {
        self.lu.spectacles.fiches.get(cle)
    }

    // -------------------------------------------------------------- recherche

    /// Le salarie de cette cle tel que l'ecran le nomme (`socle::texte::salarie_nomme` : « NOM Prénom ») ; la cle sans
    /// fiche.
    pub fn nomme(&self, cle: &IdSalarie) -> String {
        match self.salaries.get(cle).and_then(|f| f.nomme()) {
            Some(nom) => nom,
            None => cle.to_string(),
        }
    }

    /// La fiche dont la cle est `cle`, sans rien chercher d'approchant. Refus : aucune fiche n'a cette cle, une fiche que
    /// la compagnie n'a pas (`Classe::Manque`).
    pub fn fiche_de(&self, cle: &IdSalarie) -> R<FicheSalarie> {
        self.fiche_lue(cle).cloned()
    }

    /// La fiche dont la cle est `cle`, telle que le contexte la tient, pour en lire quelques cases sans la copier
    /// (`fiche_de`).
    pub fn fiche_lue(&self, cle: &IdSalarie) -> R<&FicheSalarie> {
        self.salaries.get(cle).ok_or_else(|| {
            let dit = match self.lu.salaries.illisibles.contains_key(cle.as_str()) {
                true => crate::fiche::fiche_illisible_dite(crate::fiche::NomDeFiche::Salarie, cle.as_str()),
                false => format!(concat!("« {} » n'a pas de fiche dans ", crate::page!(Salaries), "."), cle),
            };
            socle::echec::erreur(socle::echec::Classe::Manque, dit)
        })
    }

    /// LA CLE DE LA FICHE QUE `designe` RETROUVE, la seule resolution d'un salarie designe : par cle, NIR, nom, prenom
    /// ou faute de frappe. Le nom EXACT retrouve n'importe qui, archive compris ; la recherche APPROCHANTE (prefixe,
    /// Levenshtein <= 3) ne va que parmi les actifs. La cle meme se retrouve d'abord.
    pub fn cle_du_salarie(&self, designe: &SalarieDesigne) -> R<IdSalarie> {
        IdSalarie::lire(&self.cle_trouvee(designe.as_str())?)
    }

    fn cle_trouvee(&self, nom: &str) -> R<String> {
        if let Some(cle) = self.salaries.keys().find(|c| c.as_str() == nom) {
            return Ok(cle.to_string());
        }
        let q = cle_recherche(nom);
        for cle in self.salaries.keys() {
            if cle_recherche(cle.as_str()) == q {
                return Ok(cle.to_string());
            }
        }
        // Le NIR, quand c'est lui qu'on donne : 13 caracteres, ou 15 avec la cle.
        let brut: String = nom.replace(' ', "").to_uppercase();
        if forme_de_nir(&brut) {
            // Un NIR saisi se range en capitales (`Nir::rangee`) : 2A, 2B.
            let cherche = crate::fiche::Nir::lire(&brut[..13])?;
            for (cle, s) in &self.salaries {
                if s.nir.dite() == Some(&cherche) {
                    return Ok(cle.to_string());
                }
            }
        }
        let mut trouves: Vec<&IdSalarie> = Vec::new();
        for (cle, s) in &self.salaries {
            // Une fiche sans nom ou sans prenom ne se trouve pas par son nom, et n'empeche pas de trouver les autres.
            let (Some(n), Some(p)) = (s.nom.portee(), s.prenom.portee()) else { continue };
            let ensemble = [cle_recherche(&n), cle_recherche(&p), cle_recherche(&format!("{} {}", n, p)), cle_recherche(&format!("{} {}", p, n))];
            if ensemble.contains(&q) {
                trouves.push(cle);
            }
        }
        if trouves.len() > 1 {
            return Err(socle::refus!(
                "Salarié ambigu : {} désigne {} fiches ({}). L'appeler par son nom, ou par sa clé.",
                repr_texte(nom),
                trouves.len(),
                trouves.iter().map(|c| c.as_str()).collect::<Vec<_>>().join(", ")
            ));
        }
        if let Some(cle) = trouves.first() {
            return Ok(cle.to_string());
        }
        // Tolerance : prefixe (Celi -> CELIMENE) puis distance d'edition, sur les seuls actifs.
        let actifs = self.salaries_actifs();
        let noms_de = |cle: &IdSalarie| -> R<[String; 2]> {
            let s = &self.salaries[cle];
            Ok([cle_recherche(s.prenom.ecrite(s, crate::fiche::CaseSalarie::Prenom)?), cle_recherche(s.nom.ecrite(s, crate::fiche::CaseSalarie::Nom)?)])
        };
        let mut prefixes: Vec<&IdSalarie> = Vec::new();
        for cle in &actifs {
            if q.chars().count() >= 3 && noms_de(cle)?.iter().any(|c| c.starts_with(&q)) {
                prefixes.push(cle);
            }
        }
        if prefixes.len() > 1 {
            return Err(socle::refus!(
                "Salarié ambigu : {} commence {} fiches ({}). Écrire le nom en entier.",
                repr_texte(nom),
                prefixes.len(),
                prefixes.iter().map(|c| c.as_str()).collect::<Vec<_>>().join(", ")
            ));
        }
        if let Some(cle) = prefixes.first() {
            return Ok(cle.to_string());
        }
        let (mut meilleur, mut score) = (None, 99);
        for cle in &actifs {
            for c in noms_de(cle)? {
                let dist = levenshtein(&q, &c);
                if dist < score {
                    meilleur = Some(*cle);
                    score = dist;
                }
            }
        }
        if let Some(cle) = meilleur.filter(|_| score <= 3) {
            return Ok(cle.to_string());
        }
        // Rien parmi les actifs : si une archive ressemble, le dire plutot que « inconnu ».
        for (cle, s) in &self.salaries {
            if !s.archivee() {
                continue;
            }
            // Une fiche sans nom ou sans prenom ne se trouve pas par son nom, et n'empeche pas de trouver les autres.
            let (Some(n), Some(p)) = (s.nom.portee(), s.prenom.portee()) else { continue };
            let ressemble = [p, n, cle.as_str()].iter().any(|x| {
                let c = cle_recherche(x);
                c.starts_with(&q) || levenshtein(&q, &c) <= 3
            });
            if ressemble {
                return Err(socle::echec::refus_avec(format!(concat!("{} ressemble à {} {}, dont la fiche est archivée : pour l'embaucher à nouveau, rendre sa fiche active dans ", crate::page!(Salaries), "."), repr_texte(nom), n, p), Lieu { cle: Some(cle.to_string()), detail: Some(format!(
                    "Salarié archivé : {} ressemble à {} {} (clé {}), dont la fiche porte \
`actif: false`. L'appeler par sa clé exacte pour rejouer \
une paie passée ; pour l'embaucher à nouveau, remettre \
`actif: true` dans config/salaries.json.",
                    repr_texte(nom),
                    n,
                    p,
                    repr_texte(cle.as_str())
                )), ..Lieu::default() }));
            }
        }
        Err(socle::refus!("Salarié inconnu : {}. Connus : {}.", repr_texte(nom), actifs.iter().map(|c| c.as_str()).collect::<Vec<_>>().join(", ")))
    }

    /// Par cle, titre ou numero d'objet, puis par inclusion dans un sens ou l'autre. Rend la fiche et sa cle, ou le
    /// refus : un nom qui designe plusieurs spectacles (archives compris) se refuse en les nommant.
    /// Un nom vide (ou blanc) ne designe AUCUN spectacle : la recherche par inclusion le trouverait
    /// dans tous (« » est dans tout titre) -- c'est ainsi qu'un permanent repris se rattachait a un
    /// spectacle. Il se refuse.
    pub fn spectacle(&self, nom: &str) -> R<Spectacle> {
        let q = cle_recherche(nom);
        if q.is_empty() && !self.spectacles.contains_key(nom.trim()) {
            return Err(socle::refus!(
                "Aucun spectacle n'est nommé ({}). Le spectacle porte le numéro d'objet, qui part en DSN, \
                 en AEM et sur le bulletin : il se choisit, il ne se devine pas. Un contrat payé au mois \
                 (CDI, CDD de droit commun) n'en a pas.",
                repr_texte(nom)
            ));
        }
        let trouve = |cle: &IdSpectacle| Spectacle { cle: cle.clone(), champs: self.spectacles[cle].clone() };
        let ordre: Vec<(&IdSpectacle, &ChampsSpectacle)> = self.spectacles.iter().collect();
        let net = nom.trim();
        // Un nom qui designe plusieurs spectacles ne se devine pas : il se refuse, et dit lesquels.
        let un_seul = |trouves: Vec<&IdSpectacle>| -> R<Option<Spectacle>> {
            if trouves.len() > 1 {
                return Err(socle::refus!(
                    "Spectacle ambigu : {} désigne plusieurs spectacles : {}. L'appeler par sa clé.",
                    repr_texte(nom),
                    trouves.iter().map(|c| c.as_str()).collect::<Vec<_>>().join(", ")
                ));
            }
            Ok(trouves.first().map(|c| trouve(c)))
        };
        if let Some((cle, _)) = self.spectacles.get_key_value(net) {
            return Ok(trouve(cle));
        }
        // Sa fiche ne se lit pas : aucun autre ne se cherche a sa place.
        if self.lu.spectacles.illisibles.contains_key(net) {
            return Err(socle::echec::erreur(socle::echec::Classe::Manque, crate::fiche::fiche_illisible_dite(crate::fiche::NomDeFiche::Spectacle, net)));
        }
        // Un spectacle sans titre ne se trouve que par sa cle.
        let noms_de = |cle: &str, sp: &ChampsSpectacle| -> Vec<String> { std::iter::once(cle).chain(sp.titre.portee()).map(str::to_string).collect() };
        // Un nom qui n'a pas la forme d'un numero d'objet ne designe aucun numero.
        let objet = match crate::fiche::NumeroObjetSpectacle::lire(net) {
            Ok(n) => Some(n),
            Err(_) => None,
        };
        let mut exacts = Vec::new();
        for (cle, sp) in &ordre {
            if noms_de(cle, sp).iter().any(|n| cle_recherche(n) == q) || sp.numero_objet.dite().is_some_and(|n| objet.as_ref().is_some_and(|o| o.meme(n))) {
                exacts.push(*cle);
            }
        }
        if let Some(sp) = un_seul(exacts)? {
            return Ok(sp);
        }
        let mut approchants = Vec::new();
        for (cle, sp) in &ordre {
            let ressemble = noms_de(cle, sp).iter().filter(|n| !n.is_empty()).any(|n| {
                let c = cle_recherche(n);
                c.contains(&q) || q.contains(&c)
            });
            if ressemble {
                approchants.push(*cle);
            }
        }
        if let Some(sp) = un_seul(approchants)? {
            return Ok(sp);
        }
        let connus: Vec<String> = ordre.iter().filter_map(|(_, v)| v.titre.portee()).map(|t| format!("« {} »", t)).collect();
        Err(socle::refus!(
            concat!("Spectacle inconnu : {}. Connus : {}.\nUn spectacle se crée dans ", crate::page!(Spectacles), ", \
avec son numéro d'objet France Travail."),
            repr_texte(nom),
            if connus.is_empty() { "aucun".to_string() } else { connus.join(", ") }
        ))
    }
}

/// Un NIR : 1 ou 2, quatre chiffres, le département (deux chiffres, 2A ou 2B), six chiffres, et la clé facultative.
fn forme_de_nir(s: &str) -> bool {
    let c: Vec<char> = s.chars().collect();
    if !(c.len() == 13 || c.len() == 15) || !matches!(c[0], '1' | '2') {
        return false;
    }
    let chiffres = |de: usize, a: usize| c[de..a].iter().all(char::is_ascii_digit);
    let dep = chiffres(5, 7) || (c[5] == '2' && matches!(c[6], 'A' | 'B'));
    chiffres(1, 5) && dep && chiffres(7, 13) && (c.len() == 13 || chiffres(13, 15))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// UN SEUIL N'EST FRANCHI QU'APRES CINQ ANNEES CIVILES CONSECUTIVES AU-DESSUS (CSS L. 130-1, II,
    /// `atelier/reference/sources/code-de-la-securite-sociale/articles-20261110.md`) : sans rien de connu, la compagnie
    /// compte sous le seuil ; cinq annees au-dessus, que les paies reprises donnent, le franchissent. Un fichier ecrit
    /// avant `repris_le` se lit, et chaque effectif dit d'ou il vient.
    #[test]
    fn un_seuil_ne_se_franchit_qu_apres_cinq_annees_au_dessus() {
        let fiche = socle::forme::lire_texte::<ChampsEntreprise>("{}", "la fiche").unwrap();
        let an = |ecrit: &str| -> Annee { socle::forme::lire_texte(ecrit, "l'annee du test").unwrap() };
        let onze = crate::regles::regles().unwrap().effectifs.formation_professionnelle.effectif;
        let fichier = |texte: &str| socle::forme::lire_texte::<FichierEffectifs>(texte, "les effectifs").unwrap();
        assert!(!EffectifsParAnnee::des_effectifs(None, &fiche).atteint(onze, an("2026")).unwrap());
        let ancien = fichier(r#"{"quoi": "q", "annees": {"2023": {"A01": {"valeur": 3.0, "calcule_le": "2024-07-01T00:00:00", "source": "s"}}}}"#);
        assert!(!EffectifsParAnnee::des_effectifs(Some(&ancien), &fiche).atteint(onze, an("2026")).unwrap());
        assert_eq!(ancien.provenance(an("2023")), Some(ProvenanceDeLEffectif::Urssaf));
        let annee = |a: u32, quoi: &str| format!(r#""{}": {{"A01": {{"valeur": 12.0, "{}": "2026-12-20"}}}}"#, a, quoi);
        let repris = fichier(&format!(r#"{{"quoi": "q", "annees": {{{}}}}}"#, (2021..=2025).map(|a| annee(a, "repris_le")).collect::<Vec<_>>().join(", ")));
        assert!(EffectifsParAnnee::des_effectifs(Some(&repris), &fiche).atteint(onze, an("2026")).unwrap());
        assert_eq!(repris.provenance(an("2025")), Some(ProvenanceDeLEffectif::PaiesReprises));
        let dit = fichier(&format!(r#"{{"quoi": "q", "annees": {{{}}}}}"#, annee(2025, "dit_le")));
        assert_eq!(dit.provenance(an("2025")), Some(ProvenanceDeLEffectif::Compagnie));
    }
}
