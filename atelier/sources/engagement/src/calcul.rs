//! Les pieces de `calculer` : les
//! lignes de remuneration et leur designation, les structs de sortie
//! (`LigneCotisation`, `Paie`), la reduction generale, le seuil de SMIC et la
//! deduction forfaitaire, puis `calculer` lui-meme (§7).

use std::collections::BTreeMap;
use std::sync::Arc;

use droit::bareme::{bareme_applique, SANTE_SUSPENSION, SANTE_SUSPENSION_SUSPENDUE};
use droit::natures::{AuMois, Nature};
use droit::fiche::{AccordDfs, ChampsEntreprise, Lue, ChampsSalarie, FicheSalarie, OptionDfs, SalarieDuContrat, Statut};
use droit::catalogue::{code_54, HorsAssiette, Unite};
use droit::contexte::Contexte;
use socle::date::{Jour, Periode};
use socle::texte::euros;
use droit::emplois::emploi_de;
use crate::{Engagement, LignePaie};
use droit::avis::{textes, Avis};
use droit::{detail, dit};
use crate::variables::VariablesDUnePaie;
use crate::paie_ecrite::{Cle, FormeDePaie};
use droit::assiette::Assiette;
use socle::echec::R;
use socle::grandeurs::{courte, Coefficient, Heures, Montant, MontantUnitaire};
use crate::ligne::{PaiementDeLigne, QuantiteDeLigne};
pub use droit::reduction::ReductionGenerale;
pub use ::calcul::cotisation::{BaseDeCotisation, LigneCotisation, ALLEGEMENTS};
pub use ::calcul::cotisations::assiette_de_la_ligne;
pub use ::calcul::deduction::{DeductionForfaitaire, DfsDuSalarie};
pub(crate) use ::calcul::cotisation::{csg_non_admise_en_deduction, reintegrations};
pub(crate) use ::calcul::garanties::{contributions_aux_garanties, garanties_collectives};
pub(crate) use ::calcul::reduction::ligne_de_reduction;
use ::calcul::deduction::remuneration_de_la_retraite;
use ::calcul::entrees::{Apprenti, DeductionDuSalarie, DejaDansLeMois, Entrees, Remuneration, SalarieDeLaPaie};
use ::calcul::refus_detaille;
use droit::forme_bareme::{IdDeCotisation, Pile};
use droit::periodes::DU_MOIS;
use droit::plafond::{plafond_de_la_periode, pour_paie, EngagementPlafond};

// ------------------------------------------------------ les lignes de brut

/// UNE LIGNE DE REMUNERATION : une rubrique, ce qu'elle paie (`P`), son montant. Celle que le calcul rend d'une ligne de
/// paie dit toujours ce qu'elle paie, une quantite a un taux (`LigneBrut`, `P` = `PaiementDeLigne`) ; celle d'un
/// bulletin importe que l'import a rattachee a sa rubrique garde son montant lu, et ce qu'elle paie quand le bulletin
/// l'imprime (`LigneRattachee` : un forfait imprime a son seul montant n'a pas de quantite). Celle du calcul s'ecrit
/// dans la paie ecrite (`paie_ecrite::FormeDePaie::remuneration`), ses nombres en texte normalise.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields, bound(serialize = "P: EcritSansZero", deserialize = "P: serde::Deserialize<'de>"))]
pub struct LigneBrut<P = PaiementDeLigne> {
    pub code: droit::catalogue::CodeDeRubrique,
    pub libelle: String,
    pub unite: Unite,
    /// Ce qu'elle paie, sa quantite et son taux dans l'unite de sa rubrique (`unite`), ecrit par sa forme sans zero
    /// inutile (`{"cachets": ["2", "150"]}`).
    #[serde(serialize_with = "EcritSansZero::ecrit")]
    pub paiement: P,
    #[serde(with = "socle::grandeurs::ecrit::nombre")]
    pub montant: Montant,
    #[serde(with = "socle::grandeurs::ecrit::nombre")]
    pub heures_annexes: Heures,
    /// LES HEURES DE TRAVAIL que la ligne a saisies (sa quantite fois ses heures par unite), que le bulletin imprime
    /// (C. trav. R. 3243-1, 5° : « le nombre d'heures de travail auxquels se rapporte le salaire ») ; jamais un forfait
    /// d'heures de sa rubrique, qui compte des heures qui n'ont pas ete faites (`heures_annexes`). Vide : la ligne n'en
    /// saisit pas, ou une paie ecrite avant qu'elle les porte.
    #[serde(default, with = "socle::grandeurs::ecrit::nombre::option", skip_serializing_if = "Option::is_none")]
    pub heures_faites: Option<Heures>,
    pub soumis: bool,
    pub imposable: bool,
    pub conges_spectacles: bool,
    pub salaire_de_base: bool,
    pub retabli: bool,
    pub conges_pris: bool,
    pub dsn_bloc52: Option<droit::type_de_prime::TypeDePrime>,
    pub arret_de_travail: bool,
    pub dsn_autres_bruts: Option<droit::autre_revenu_brut::AutreElementDeRevenuBrut>,
    /// Ce que la ligne dit d'elle-meme sur le bulletin quand sa quantite ne suffit pas : la part payee d'un mois incomplet
    /// (`droit::periodes::DecompteDuMois::sur_le_bulletin`).
    pub precision: Option<String>,
}

/// L'ECRITURE DE CE QU'UNE LIGNE DE REMUNERATION PAIE : par sa forme, sans zero inutile (`PaiementDeLigne::sans_zero`).
/// Seule la ligne du calcul s'ecrit.
pub trait EcritSansZero {
    fn ecrit<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error>;
}

impl EcritSansZero for PaiementDeLigne {
    fn ecrit<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        serde::Serialize::serialize(&self.sans_zero(), s)
    }
}

/// UNE LIGNE D'UN BULLETIN IMPORTE RATTACHEE A SA RUBRIQUE (`importe::LigneImprimee::rattachee`) : son montant tel que
/// le bulletin l'imprime, et ce qu'elle paie quand il l'imprime (`None` : un forfait imprime a son seul montant).
pub type LigneRattachee = LigneBrut<Option<PaiementDeLigne>>;

/// LE LIBELLE `libelle` D'UNE RUBRIQUE D'UNITE `unite`, ACCORDE A LA QUANTITE `q`, quand son premier mot nomme ce qui
/// se compte (un cachet, une heure, une journee, un service, une semaine) : le pluriel porte sur ce premier mot
/// (« Cachets de répétition » ; au singulier jusqu'a deux exclus, « 1,5 journée »). `None` : son premier mot ne nomme
/// pas l'unite (« Enseignement (cours) »), ou l'unite ne se compte pas en choses (un mois, un forfait, un
/// pourcentage) ; la quantite se dit alors dans son unite (`QuantiteDeLigne::unite_dite`).
pub fn libelle_accorde(libelle: &str, unite: Unite, q: QuantiteDeLigne) -> Option<String> {
    accorde(libelle, unite, q.au_pluriel())
}

/// Le libelle `libelle` d'une rubrique d'unite `unite`, au pluriel ou non sur son premier mot (`libelle_accorde`).
fn accorde(libelle: &str, unite: Unite, pluriel: bool) -> Option<String> {
    let (tete, reste) = match libelle.split_once(' ') {
        Some((t, r)) => (t, Some(r)),
        None => (libelle, None),
    };
    let compte = match unite {
        Unite::Heure => ["heure"].as_slice(),
        Unite::Jour => ["jour", "journée"].as_slice(),
        Unite::Cachet => ["cachet"].as_slice(),
        Unite::Service => ["service"].as_slice(),
        Unite::Semaine => ["semaine"].as_slice(),
        Unite::Mois | Unite::Forfait | Unite::Pourcentage => [].as_slice(),
    };
    if !compte.contains(&tete.to_lowercase().as_str()) {
        return None;
    }
    let tete = if pluriel && !tete.ends_with('s') { format!("{}s", tete) } else { tete.to_string() };
    Some(match reste {
        Some(r) => format!("{} {}", tete, r),
        None => tete,
    })
}

/// CE QUI DISTINGUE DES HEURES EN PLUS SUR LE BULLETIN, avant leur pourcentage (`majorees_de`) : le lecteur des
/// bulletins (`import::bulletin_lu`) relit une ligne avec ces mots.
pub const MAJOREES_DE: &str = "majorées de ";

/// Ce qu'une ligne d'heures en plus dit d'elle-meme (`LigneBrut::precision`) : « majorées de 25 % ».
pub(crate) fn majorees_de(majoration: socle::grandeurs::Taux) -> String {
    format!("{MAJOREES_DE}{} %", socle::texte::virgule(majoration))
}

/// CE QUI SUIT LE NOMBRE D'HEURES d'une ligne a l'heure dont le libelle ne nomme pas l'unite : « h », puis le libelle,
/// l'initiale en minuscule (« h d'enseignement (cours) »).
fn en_heures(libelle: &str) -> String {
    let mut l = libelle.chars();
    let minuscule: String = l.next().into_iter().flat_map(|c| c.to_lowercase()).chain(l).collect();
    format!("h {}", socle::texte::de(&minuscule))
}

/// LES LIBELLES QU'UNE LIGNE DE LA RUBRIQUE (`libelle`, `unite`) IMPRIME AU BULLETIN, sans sa quantite en tete ni ce
/// qui suit le libelle (« (8 h) », « (4,92 jours) », « à <taux> ») : ce que `LigneBrut::designation` ecrit, et que le
/// lecteur des bulletins relit sur un bulletin de PuppetPaie (`import::bulletin_lu`). Son libelle ; accorde au
/// singulier et au pluriel quand son premier mot nomme l'unite (`libelle_accorde`) ; « h de <libelle> » pour une autre
/// rubrique a l'heure (`en_heures`). Une ligne d'heures majorees suit son libelle de leur nombre (« <libelle>, <n> h »).
pub fn libelles_au_bulletin(libelle: &str, unite: Unite) -> Vec<String> {
    let mut l = vec![libelle.to_string()];
    match (accorde(libelle, unite, false), accorde(libelle, unite, true)) {
        (Some(un), Some(plusieurs)) => l.extend([un, plusieurs]),
        _ if unite == Unite::Heure && !libelle.split(' ').next().is_some_and(|t| t.to_lowercase() == "heures") => l.push(en_heures(libelle)),
        _ => {}
    }
    l.dedup();
    l
}

/// LE MOT QUI SUIT LA QUANTITE `q` D'UNE RUBRIQUE (`libelle`, `unite`) dans une phrase : son libelle accorde
/// (`libelle_accorde`), l'initiale en minuscule (« 1 cachet de répétition », « 2 cachets ») ; son unite quand le libelle
/// ne la nomme pas (« 6 heures »). Le detail d'un jour au contrat et sur la carte le disent ainsi.
pub fn mot_de_la_quantite(libelle: &str, unite: Unite, q: QuantiteDeLigne) -> String {
    match libelle_accorde(libelle, unite, q) {
        Some(m) => {
            let mut c = m.chars();
            c.next().into_iter().flat_map(char::to_lowercase).chain(c).collect()
        }
        None => q.unite_dite(),
    }
}

impl LigneBrut {
    /// La ligne en francais, telle qu'une personne la lit : « 2 Cachets », « 1 Journée de travail (8 h) », « 6 h
    /// d'enseignement (cours) », « 154 h d'absence non rémunérée », « Indemnité compensatrice de congés payés
    /// (4,92 jours) », « Indemnité de fin de contrat (précarité) ». Un nombre se dit au centieme. La quantite se compte
    /// devant le libelle quand son premier mot nomme l'unite (un cachet, une journee, un service, une semaine) ; sinon
    /// elle se dit apres lui, dans son unite. Un forfait et un pourcentage se disent par leur seul libelle : leur
    /// quantite n'est pas un nombre de choses.
    pub fn designation(&self) -> String {
        if matches!(self.unite, Unite::Forfait | Unite::Pourcentage) {
            return self.libelle.clone();
        }
        // UN SALAIRE MENSUEL se paie au mois : sa quantite est la fraction du mois payee (`rubriques-base.json`, `mois`).
        // Un mois entier se dit seul ; une fraction se dit en part du mois, pas en decimales.
        if let PaiementDeLigne::PartDuMois(part, _) = self.paiement {
            if part == Coefficient::UN {
                return self.libelle.clone();
            }
            if let Some(p) = &self.precision {
                return format!("{} ({})", self.libelle, p);
            }
            let part = socle::texte::virgule(socle::grandeurs::au_centieme_au_pair(part.en_taux()));
            return format!("{} ({} %{DU_MOIS})", self.libelle, part);
        }
        // Une base (une ligne en pourcentage) n'est pas un nombre de choses, ni un montant seul : son seul libelle.
        let Some(q) = self.paiement.quantite().map(QuantiteDeLigne::au_centieme) else { return self.libelle.clone() };
        let nb = q.dit();
        // DES HEURES MAJOREES : leur libelle, puis leur nombre (« …, 1 h ») ; leur taux suit
        // (`ligne::TauxDeLigne::Majore` : C. trav. R. 3243-1, 5°, les heures majorees et le taux applique).
        if let PaiementDeLigne::HeuresMajorees(..) = self.paiement {
            return format!("{}, {} h", self.libelle, nb);
        }
        // Des heures qui se nomment au pluriel (« Heures supplémentaires ») : leur nombre, et ce qui les distingue
        // (leur majoration), entre parentheses.
        if self.unite == Unite::Heure && self.libelle.split(' ').next().is_some_and(|t| t.to_lowercase() == "heures") {
            return match &self.precision {
                Some(p) => format!("{} ({} h, {})", self.libelle, nb, p),
                None => format!("{} ({} h)", self.libelle, nb),
            };
        }
        let Some(accorde) = libelle_accorde(&self.libelle, self.unite, q) else {
            if self.unite == Unite::Heure {
                return format!("{} {}", nb, en_heures(&self.libelle));
            }
            return format!("{} ({} {})", self.libelle, nb, q.unite_dite());
        };
        let dite = format!("{} {}", nb, accorde);
        // LES HEURES DE TRAVAIL AUXQUELLES LE SALAIRE SE RAPPORTE (C. trav. R. 3243-1, 5°,
        // `atelier/reference/sources/code-du-travail/articles-20261028.md`, l. 442) : celles qu'une ligne comptee en
        // services, en journees ou en semaines a saisies, toutes ensemble (« 2 services de répétition (8 h) ») : jamais
        // un forfait d'heures (`heures_faites`), qui compte des heures qui n'ont pas ete faites.
        match (self.unite, self.heures_faites.filter(|h| !h.est_nul())) {
            (Unite::Service | Unite::Jour | Unite::Semaine, Some(h)) => format!("{} ({})", dite, socle::texte::heures(h)),
            _ => dite,
        }
    }

}

/// Les lignes de remuneration d'un engagement : une par ligne de paie, le
/// montant arrondi ligne par ligne.
pub(crate) fn lignes_brut(eng: &Engagement, ctx: &Contexte) -> R<Vec<LigneBrut>> {
    eng.lignes.iter().map(|l| ligne_brut(l, ctx)).collect()
}

/// LA LIGNE DE REMUNERATION D'UNE LIGNE DE PAIE, son montant arrondi : ce qu'elle paie, toujours dit (une case vide se
/// refuse en se nommant, `LignePaie::paiement`), et sa quantite a son taux.
pub(crate) fn ligne_brut(l: &LignePaie, ctx: &Contexte) -> R<LigneBrut> {
    let r = ctx.lu.catalogues()?.rubrique(l.rubrique(), &ctx.lue_au)?;
    let paiement = l.paiement(r.unite)?;
    let heures_annexes = heures_annexes(&r, &paiement, l.heures())?;
    let heures_faites = heures_faites(&r, &paiement, l.heures())?;
    let montant = r.sens.de(paiement.montant().au_centime());
    let dsn_autres_bruts = code_54(&r, l.genre())?;
    let mut ligne = ligne_de(r, paiement, heures_annexes, heures_faites, montant, dsn_autres_bruts, l.precision());
    // Le libelle que la compagnie a saisi nomme la ligne (une prime de la carte), a la place de celui de sa rubrique.
    if let Some(saisi) = l.libelle_saisi() {
        ligne.libelle = saisi.to_string();
    }
    Ok(ligne)
}

/// LA LIGNE D'UN BULLETIN IMPORTE RATTACHEE A LA RUBRIQUE `code` (`importe::LigneImprimee::rattachee`) : son montant tel
/// qu'il le lit, qui ne se recompose jamais, et ce qu'il dit qu'elle paie et ses heures par unite quand il les imprime.
/// Un forfait imprime a son seul montant ne dit pas ce qu'il paie : il ne compte aucune heure.
pub(crate) fn ligne_rattachee(code: &droit::catalogue::CodeDeRubrique, paiement: Option<PaiementDeLigne>, heures: Option<socle::grandeurs::HeuresParUnite>, imprimees: Option<Heures>, montant: Montant, ctx: &Contexte) -> R<LigneRattachee> {
    let r = ctx.lu.catalogues()?.rubrique(code, &ctx.lue_au)?;
    // Les heures qu'elle imprime, toutes ensemble, sont ses heures, telles qu'imprimees, quand sa rubrique les fait
    // saisir (aucun forfait ne compte a leur place).
    let (heures_annexes, heures_faites) = match (&paiement, imprimees.filter(|_| r.heures_forfait.is_none())) {
        (Some(_), Some(total)) => (r.sens.de(total), r.heures_a_saisir().then(|| r.sens.de(total))),
        (Some(p), None) => (heures_annexes(&r, p, heures)?, heures_faites(&r, p, heures)?),
        (None, _) => (r.sens.de(courte(Heures::ZERO)), None),
    };
    // Le bulletin importe n'imprime pas le genre d'un avantage en nature : son type de la DSN (S21.G00.54.001) n'est pas
    // dit, et reste vide ; une paie importee ne se redeclare pas. Celui de toute autre rubrique est le sien.
    let dsn_autres_bruts = r.dsn_autres_bruts.filter(|c| !c.avantage_en_nature());
    Ok(ligne_de(r, paiement, heures_annexes, heures_faites, montant, dsn_autres_bruts, None))
}

/// La ligne de remuneration rattachee a sa rubrique `r`, ses heures, son type d'autre element de revenu brut
/// (`code_54`) et sa precision quand elle les dit.
fn ligne_de<P>(r: droit::catalogue::Rubrique, paiement: P, heures_annexes: Heures, heures_faites: Option<Heures>, montant: Montant, dsn_autres_bruts: Option<droit::autre_revenu_brut::AutreElementDeRevenuBrut>, precision: Option<&str>) -> LigneBrut<P> {
    LigneBrut {
        code: r.code.into(),
        libelle: r.libelle,
        unite: r.unite,
        paiement,
        montant,
        heures_annexes,
        heures_faites,
        soumis: r.soumis,
        imposable: r.imposable,
        conges_spectacles: r.conges_spectacles,
        salaire_de_base: r.salaire_de_base,
        retabli: r.retabli,
        conges_pris: r.conges_pris,
        dsn_bloc52: r.dsn_bloc52,
        arret_de_travail: r.arret_de_travail,
        dsn_autres_bruts,
        precision: precision.map(String::from),
    }
}

/// LES HEURES DE TRAVAIL QU'UNE LIGNE A SAISIES (`LigneBrut::heures_faites`) : sa quantite fois les heures par unite
/// qu'elle dit, quand sa rubrique les fait saisir (`Rubrique::heures_a_saisir` : aucun forfait), sous le signe de la
/// rubrique ; aucune sinon.
fn heures_faites(r: &droit::catalogue::Rubrique, paiement: &PaiementDeLigne, saisies: Option<socle::grandeurs::HeuresParUnite>) -> R<Option<Heures>> {
    match saisies.filter(|_| r.heures_a_saisir()) {
        Some(h) => Ok(Some(r.sens.de(paiement.heures(Some(h))?))),
        None => Ok(None),
    }
}

/// LES HEURES DES ANNEXES 8 ET 10 de ce que paie une ligne rattachee a sa rubrique `r`, a ses heures par unite quand elle
/// en dit, sous le signe de la rubrique (une absence en retire ; des heures nulles gardent leur echelle).
fn heures_annexes(r: &droit::catalogue::Rubrique, paiement: &PaiementDeLigne, heures: Option<socle::grandeurs::HeuresParUnite>) -> R<Heures> {
    Ok(r.sens.de(paiement.heures(r.heures_par_unite(heures))?))
}

// ----------------------------------------------------------------- sortie

/// Une paie d'un engagement : ce que son calcul a produit, ou sa forme ecrite relue (`relire`). Elle se lit partout, ce
/// qu'elle porte a travers `Contenu` ; elle ne se construit et ne s'ecrit que dans cette crate, qui seule calcule.
#[derive(Debug, Clone)]
pub struct Paie(Contenu);

impl std::ops::Deref for Paie {
    type Target = Contenu;
    fn deref(&self) -> &Contenu {
        &self.0
    }
}

/// Ce qu'une paie porte. Se lit a travers `Paie` ; un `Contenu` construit hors de cette crate ne devient jamais une paie.
#[derive(Debug, Clone)]
pub struct Contenu {
    pub engagement: Engagement,
    pub salarie: SalarieDuContrat,
    /// La fiche du spectacle telle que le calcul l'a lue ; `None` pour un contrat paye au mois.
    pub spectacle: Option<droit::fiche::Spectacle>,
    pub brut: Montant,
    pub base_csg: Montant,
    pub plafond: Montant,
    /// Le « Plafond Urssaf » du bas de bulletin, tel que le calcul l'a pose (`plafond_urssaf`) et que la paie ecrite le
    /// garde : un document le lit, il ne le recalcule pas.
    pub plafond_urssaf: Montant,
    /// LA PART DU BRUT QUE L'ABATTEMENT DE LA CSG A ABATTUE dans cette paie (`plafond::Regularisees::abattue_csg`, telle
    /// qu'elle s'est appliquee) : la paie suivante de l'annee la lit pour regulariser la limite de l'abattement
    /// (`ajouter_a_l_annee`), la taxe sur les salaires pour rendre l'abattement a l'assiette de la CSG (CGI 231, 1). Ce
    /// n'est pas une assiette : aucune cotisation ne s'y assoit, la DSN ne la declare pas, et deux paies qui ne different
    /// que par elle disent les memes chiffres (`etats::chiffres_egaux`).
    pub part_abattue_csg: Montant,
    /// CE QUE LA PAIE REINTEGRE DANS L'ASSIETTE DES COTISATIONS de ses contributions de l'employeur a la prevoyance et a la
    /// sante (`droit::plafond::prevoyance_a_reintegrer`, CSS D. 242-1) : soumis aux cotisations de securite sociale sans
    /// etre verse au salarie, il entre dans la base de calcul des cotisations (base 03, ses assiettes plafonnees, le
    /// chomage, la reduction generale), jamais dans le brut verse (`brut`), et sort de l'assiette du forfait social. Zero :
    /// rien a reintegrer.
    pub prevoyance_reintegree: Montant,
    /// Le SMIC horaire de la periode, dans sa forme la plus courte (`Contexte::smic`).
    pub smic: MontantUnitaire,
    pub heures: Heures,
    pub lignes: Vec<LigneCotisation>,
    pub total_pat: Montant,
    pub total_sal: Montant,
    /// Ce qui se paie au salarie avant impot : le brut, moins les cotisations salariales, plus ou moins TOUTES les
    /// lignes hors assiette (defraiements, acompte retenu, indemnites), moins les avantages en nature, recus en nature
    /// (C. trav. R. 3243-1, 9° : « la somme qui aurait été versée au salarié en l'absence de retenue à la source »).
    pub net_a_payer: Montant,
    /// Le montant net social (S21.G00.58.004 de type 03, « Montant net social » du bulletin) : voir `calculer`
    /// (7.10). Le brut, moins les cotisations salariales, plus les lignes hors assiette qui sont un revenu ; ni
    /// remboursement de frais, ni mouvement de tresorerie (acompte).
    pub net_social: Montant,
    /// La remuneration nette fiscale (S21.G00.50.002, « Net imposable » du bulletin, base du PAS) : voir
    /// `calculer` (7.10) ; les lignes hors assiette n'y entrent que si le catalogue les dit imposables.
    pub net_imposable: Montant,
    pub cout_employeur: Montant,
    pub numero_bulletin: Option<crate::numeros::NumeroDeBulletin>,
    /// Les assiettes du calcul, que la DSN declare telles quelles, chacune dans ce qu'elle compte.
    pub bases: BTreeMap<Assiette, BaseDeCotisation>,
    /// Les lignes de remuneration (le haut du bulletin), pas les cotisations.
    pub remuneration: Vec<LigneBrut>,
    pub reduction_generale: Option<ReductionGenerale>,
    pub deduction_forfaitaire: Option<DeductionForfaitaire>,
    pub avertissements: Vec<Avis>,
    pub salaire_de_base: Montant,
    pub salaire_retabli: Montant,
    pub assiette_chomage: Montant,
    pub heures_travaillees: Heures,
    /// Les heures du SMIC de sa reduction generale (`calcul::Chiffres::heures_de_la_reduction`), que l'assemblage d'un mois
    /// decoupe lit de chaque periode ; zero pour une paie relue, qui ne se refait pas.
    pub heures_de_la_reduction: Heures,
    pub heures_absence: Heures,
    /// LES RAPPELS DE SALAIRE VERSES AVEC CETTE PAIE (`rappel::RappelCotise`), chacun cotise au contexte du mois qu'il
    /// corrige ; vide sans rappel. Ce qu'ils paient n'est dans aucun autre champ de la paie : ses montants, ses lignes et
    /// ses assiettes sont ceux du seul mois (`rappel::RappelCotise::net_imposable_de` et les autres en font la somme).
    pub rappels: Vec<crate::rappel::RappelCotise>,
    /// Les periodes elementaires de paie d'un mois decoupe (`periodes`), chacune une paie calculee sur ses
    /// bornes, sa fiche et sa pile ; vide pour un mois d'un seul tenant. La paie du mois en est la somme ; la DSN declare
    /// leurs remunerations (51) et leurs bases (78, 79, 81) une par une.
    pub periodes: Vec<Paie>,
    /// Le prelevement a la source de la paie, tel que la validation l'a calcule au taux qu'elle avait (`etats::valider`) ;
    /// `None` pour une paie que rien n'a encore validee.
    pub pas: Option<droit::pas::Versement>,
    /// Le compteur de conges payes que le bulletin montre (`conges::compteur_au_bulletin`), tel que la validation l'a
    /// ecrit ; `None` pour une paie que rien n'a encore validee, et pour un contrat sans compteur de l'employeur.
    pub conges: Option<crate::conges::CompteurConges>,
    /// Le compteur de conges avant le mois (`conges::Avant`), que la validation ecrit avec le compteur du bulletin et que
    /// le mois suivant reprend ; `None` sans compteur.
    pub conges_avant: Option<crate::conges::Avant>,
    /// Le plafond d'un salarie a temps partiel (`plafond_temps_partiel`), tel que le calcul l'a applique : ce que la DSN
    /// declare en S21.G00.40.084.
    pub plafond_temps_partiel: PlafondTempsPartiel,
    /// CE QUE LE SALARIE COMPTE DANS LE MOIS, ses representations, que comptent les paliers
    /// des minima (`minima::compte_du_salarie`) : pose par `charger_donnees`, qui lit ses cartes validees du mois et celle de la paie ; `None`
    /// avant.
    pub compte_du_mois: Option<droit::minima::CompteDuMois>,
}

impl Paie {
    /// Les champs sans valeur par defaut ; les autres partent a zero ou vides.
    pub(crate) fn nouveau(
        engagement: Engagement, salarie: SalarieDuContrat, spectacle: Option<droit::fiche::Spectacle>, brut: Montant,
        base_csg: Montant, plafond: Montant, plafond_urssaf: Montant, part_abattue_csg: Montant, smic: MontantUnitaire, heures: Heures,
        plafond_temps_partiel: PlafondTempsPartiel,
    ) -> Paie {
        Paie(Contenu {
            compte_du_mois: None,
            engagement, salarie, spectacle, brut, base_csg, plafond, plafond_urssaf, part_abattue_csg, smic, heures,
            lignes: Vec::new(), total_pat: Montant::ZERO, total_sal: Montant::ZERO, net_a_payer: Montant::ZERO, net_social: Montant::ZERO,
            net_imposable: Montant::ZERO, cout_employeur: Montant::ZERO, numero_bulletin: None,
            bases: BTreeMap::new(), remuneration: Vec::new(), reduction_generale: None,
            deduction_forfaitaire: None, avertissements: Vec::new(), salaire_de_base: Montant::ZERO,
            salaire_retabli: Montant::ZERO, assiette_chomage: Montant::ZERO, heures_travaillees: Heures::ZERO, heures_de_la_reduction: Heures::ZERO,
            heures_absence: Heures::ZERO, periodes: Vec::new(), pas: None, conges: None, conges_avant: None, plafond_temps_partiel,
            rappels: Vec::new(), prevoyance_reintegree: Montant::ZERO,
        })
    }

    /// LA BASE DE CALCUL DES COTISATIONS DE SECURITE SOCIALE DE LA PAIE, avant toute deduction forfaitaire specifique :
    /// son assiette `Brut`, telle qu'elle la porte (le brut, et ce qu'elle reintegre de la prevoyance,
    /// `Contenu::prevoyance_reintegree`). Une paie ecrite avant qu'elle reintegre quoi que ce soit y porte son brut. Une paie qui ne la porte pas ne se lit pas.
    pub fn base_des_cotisations(&self) -> R<Montant> {
        let a = Assiette::Brut;
        self.bases.get(&a).ok_or_else(|| socle::echec::paie_illisible(a.nom()))?.en_euros(a)
    }

    /// LA MEME PAIE, ANNULEE : son contrat, sa fiche et son spectacle, sans aucune ligne, aucune activite ni aucun
    /// montant. Ce qu'est la paie d'un engagement qui n'est plus actif (`etats::NonActif`) : une correction qui la porte
    /// annule tout ce qui a ete declare, et ne declare rien a la place.
    pub fn annulee(&self) -> Paie {
        let mut engagement = self.engagement.clone();
        engagement.lignes.clear();
        (engagement.jours, engagement.cachets, engagement.heures) = (socle::grandeurs::Jours::ZERO, socle::grandeurs::Cachets::ZERO, None);
        let mut p = Paie::nouveau(engagement, self.salarie.clone(), self.spectacle.clone(), Montant::ZERO, Montant::ZERO, Montant::ZERO, self.plafond_urssaf, Montant::ZERO, self.smic, Heures::ZERO, self.plafond_temps_partiel);
        p.0.bases = self.bases.keys().map(|k| (*k, BaseDeCotisation::nulle(*k))).collect();
        p
    }

    /// Ce que la paie porte, a ecrire : le calcul, la relecture, la validation.
    pub(crate) fn ecrire(&mut self) -> &mut Contenu {
        &mut self.0
    }

    /// S21.G00.50.004, le montant net verse : « la remuneration nette fiscale (S21.G00.50.002), de laquelle sont
    /// deduits le montant de la CSG non deductible, le montant de la CRDS et le montant des contributions des employeurs
    /// destinees a financer des garanties « frais de sante » reintegrees dans la base fiscale » (norme DSN 2026.1,
    /// p. 244). Ce n'est PAS le net a payer : ni defraiement, ni acompte, ni indemnite non imposable n'y entrent. Le salaire
    /// non imposable d'un apprenti y est : « totalement non imposable, le montant net versé doit correspondre au montant brut
    /// [...] duquel sont déduits » ses cotisations (meme rubrique). La CSG d'une indemnite de rupture au-dela du du
    /// n'est deductible en rien (`calcul::cotisation::csg_non_admise_en_deduction`).
    pub fn net_verse(&self) -> R<Montant> {
        let au_dela = sans_abattement(&self.remuneration, |l| !l.imposable)?;
        Ok(self.net_imposable + self.non_imposable() - reintegrations(&self.lignes) - csg_non_admise_en_deduction(&self.lignes, au_dela)?)
    }

    /// Le salaire non imposable d'un apprenti, de la paie seule.
    pub fn non_imposable(&self) -> Montant {
        crate::apprentissage::non_imposable_de(&self.bases)
    }

    /// Le salaire non imposable d'un apprenti que verse la paie (S21.G00.50.011), ses rappels compris.
    pub fn non_imposable_verse(&self) -> Montant {
        self.non_imposable() + self.rappels.iter().map(|r| crate::apprentissage::non_imposable_de(&r.bases)).sum::<Montant>()
    }

    /// CE QUE VERSE LA PAIE, SES RAPPELS DE SALAIRE COMPRIS (`Contenu::rappels`) : son net imposable (S21.G00.50.002), son
    /// net verse (50.004), son net a payer et son montant net social (58 de type 03). Les rappels sont du versement du
    /// mois (BOI-IR-PAS-30-10-50, § 1) ; une correction de ce mois les redit (`dsn::bloc_regularisation`).
    pub fn net_imposable_verse(&self) -> Montant {
        self.net_imposable + crate::rappel::RappelCotise::net_imposable_de(&self.rappels)
    }

    pub fn net_verse_avec_les_rappels(&self) -> R<Montant> {
        Ok(self.net_verse()? + self.rappels.iter().map(crate::rappel::RappelCotise::net_verse).sum::<Montant>())
    }

    pub fn net_a_payer_verse(&self) -> Montant {
        self.net_a_payer + crate::rappel::RappelCotise::net_a_payer_de(&self.rappels)
    }

    /// LE NET A PAYER APRES IMPOT, « MONTANT NET À PAYER (en Euros) » du bulletin (`documents::bulletin`) : le net avant
    /// impot que la paie verse, rappels compris (`net_a_payer_verse`), moins l'impot que retient le prelevement `pas`
    /// imprime sur son bulletin (`documents::prelevement::des_paies`).
    pub fn net_paye(&self, pas: &droit::pas::Versement) -> Montant {
        self.net_a_payer_verse() - pas.impot_retenu()
    }

    pub fn net_social_verse(&self) -> Montant {
        self.net_social + crate::rappel::RappelCotise::net_social_de(&self.rappels)
    }

    /// UNE PAIE SANS PAIE : un mois du contrat sans aucune ligne (`Engagement::sans_paie`), et qui ne verse aucun rappel
    /// de salaire (`Contenu::rappels`) : DSN oui, bulletin non. Un mois dont la seule ligne est un rappel le verse, avec
    /// son bulletin et son prelevement.
    pub fn sans_paie(&self) -> bool {
        self.engagement.sans_paie() && self.rappels.is_empty()
    }

    /// Le contrat de cette paie est-il declare a la caisse des Conges Spectacles (`caisse_conges::affilie`, D. 7121-41).
    pub fn declaree_a_la_caisse_des_conges(&self) -> R<bool> {
        declaree_a_la_caisse_des_conges(self)
    }

    /// Les lignes saisies de cette paie, une par ligne de remuneration (`minima::saisies_de`).
    #[cfg(feature = "saisie")]
    pub fn saisies(&self) -> Vec<Option<&crate::LignePaie>> {
        crate::minima::saisies_de(self)
    }

    /// Le titre du spectacle, ou pour un permanent le libelle de sa nature de contrat.
    pub fn titre(&self) -> R<String> {
        match &self.spectacle {
            Some(s) => s.titre.ecrite(s, droit::fiche::CaseSpectacle::Titre).map(str::to_string),
            None => Ok(self.engagement.nat()?.libelle.clone()),
        }
    }

    /// LA GRATIFICATION D'UN STAGIAIRE DANS LA FRANCHISE, qui ne cotise pas (`gratification_exoneree`) ; `None` : cette paie
    /// n'en porte pas.
    pub fn gratification_exoneree(&self) -> Option<Montant> {
        gratification_exoneree(&self.remuneration)
    }

    /// Le taux AT/MP qu'elle applique (`taux_atmp_des_lignes`).
    pub fn taux_atmp(&self) -> Option<socle::grandeurs::Taux> {
        taux_atmp_des_lignes(&self.lignes)
    }

    /// Les paies que la DSN declare une par une : les periodes elementaires d'un mois decoupe, sinon la paie elle-meme.
    pub fn elementaires(&self) -> Vec<&Paie> {
        if self.periodes.is_empty() {
            vec![self]
        } else {
            self.periodes.iter().collect()
        }
    }

    /// La paie est-elle decoupee au jour `j` (une periode elementaire commence ce jour-la, apres le debut du mois) ?
    pub fn decoupee_le(&self, j: &Jour) -> R<bool> {
        for p in self.periodes.iter().skip(1) {
            if p.engagement.periode_payee()?.debut() == *j {
                return Ok(true);
            }
        }
        Ok(false)
    }

    pub fn ligne(&self, id: &IdDeCotisation) -> Option<&LigneCotisation> {
        self.lignes.iter().find(|l| l.est(id))
    }

    /// CE QUE LA PAIE DECLARE, en une ligne, au plus simple (Léandre, 28/11/2026 : « Les détails, ils sont écrits
    /// au-dessus ») : tous ses cachets, de représentation comme de répétition, puis ses heures, ceux que la DSN déclare en
    /// activité (`Engagement::cachets`, `Engagement::heures` : `crate::cachets_et_heures`) : « 3 cachets + 6 h ». Un repas,
    /// une nuitée ne se déclarent pas en activité ; un salaire mensuel s'y dit par ses heures, une absence en retire. Rien :
    /// la paie ne déclare ni cachet ni heure.
    pub fn paye_en_bref(&self) -> String {
        let e = &self.engagement;
        let cachets = (!e.cachets.est_nul()).then(|| match e.cachets == socle::grandeurs::Cachets::UN {
            true => "1 cachet".to_string(),
            false => format!("{} cachets", socle::texte::virgule(e.cachets)),
        });
        let heures = e.heures.filter(|h| !h.est_nul()).map(socle::texte::heures);
        cachets.into_iter().chain(heures).collect::<Vec<_>>().join(" + ")
    }
}

// ------------------------------------------------------ les allegements

/// LES SEULES CASES QUI DISENT SI LA DEDUCTION FORFAITAIRE SPECIFIQUE VAUT POUR UN SALARIE (`deduction_forfaitaire`) :
/// la profession et l'accord de sa fiche, l'option de l'employeur et ce qu'il fait des frais rembourses, et son nom, que
/// les refus disent (`None` : sa fiche ne le dit pas).
pub(crate) struct CasesDeLaDfs {
    pub(crate) profession: Option<droit::fiche::ProfessionDfs>,
    pub(crate) accord: Option<AccordDfs>,
    pub(crate) option: Option<OptionDfs>,
    pub(crate) cotise_sur_les_frais: bool,
    pub(crate) qui: Option<String>,
}

impl CasesDeLaDfs {
    /// Les cases de la fiche du salarie `sal` et de celle de l'employeur `ent`.
    pub(crate) fn des_fiches(sal: &ChampsSalarie, ent: &ChampsEntreprise) -> CasesDeLaDfs {
        CasesDeLaDfs {
            profession: sal.deduction_forfaitaire.dite().copied(),
            accord: sal.deduction_forfaitaire_accord.dite().copied(),
            option: ent.deduction_forfaitaire_option.dite().copied(),
            cotise_sur_les_frais: ent.cotiser_sur_les_frais.oui(),
            qui: sal.nomme(),
        }
    }
}

/// La DFS que la fiche exerce, ou `None`. La decision vit ici (regle 2) : la profession de la fiche salarie
/// (`deduction_forfaitaire`), l'option de l'employeur (fiche Employeur, `deduction_forfaitaire_option`) et, quand
/// l'option repose sur chaque salarie, son accord (`deduction_forfaitaire_accord`) : ses seules cases (`CasesDeLaDfs`).
/// Arrete du 4 septembre 2025, art. 9
/// (`atelier/reference/sources/dfs/arrete-2025-frais-professionnels/`) ; les professions, l'article 5 de l'annexe IV du
/// CGI dans sa redaction en vigueur au 31/12/2000 (`atelier/reference/sources/dfs/cgi-annexe4-art5/`) et l'annexe 1 de
/// l'arrete ; leur taux de l'annee, le bareme (art. 9, II ; BOSS, frais professionnels, § 2300, pour le
/// spectacle enregistre). Une section du bareme non marquee verifiee refuse.
pub(crate) fn deduction_forfaitaire(bar: &Pile, cases: &CasesDeLaDfs) -> R<Option<DfsDuSalarie>> {
    let Some(profession) = cases.profession else {
        return Ok(None);
    };
    let qui = cases.qui.clone().ok_or_else(|| socle::fichiers::absent("nom"))?;
    let annee = bar.annee;
    let dfs = &bar.deduction_forfaitaire;
    let connues = || {
        // Dans l'ordre de leurs noms, comme le bareme les ecrit (la cle se trie dans l'ordre de sa declaration).
        let mut noms: Vec<&str> = dfs.professions.keys().map(|k| k.as_str()).collect();
        noms.sort_unstable();
        noms.join(", ")
    };
    let Some(fiche_prof) = dfs.professions.get(&profession) else {
        return Err(socle::refus!(
            "Déduction forfaitaire spécifique de {} : la profession « {} » n'en a pas en {}. Choisissez la sienne ({}).",
            qui, profession, annee, connues()
        )
        .selon(&droit::avis::textes()?.deduction_d_une_profession));
    };
    // L'option de l'employeur, et l'accord qu'elle demande.
    match cases.option {
        None => {
            return Err(droit::fiche::CaseARemplir::de_l_entreprise(droit::fiche::CaseEntreprise::DeductionForfaitaireOption).refus(
                socle::echec::Classe::Manque,
                socle::mots!(
                    "Déduction forfaitaire spécifique de {} : sa fiche la demande ({}), et la compagnie n'a pas dit \
comment elle l'a choisie : par un accord collectif, avec l'accord du comité social et économique, ou salarié par salarié.",
                    qui, profession
                ),
            )
            .selon(&droit::avis::textes()?.deduction_choisie))
        }
        Some(OptionDfs::NonAppliquee) => return Ok(None),
        Some(OptionDfs::AccordCollectif | OptionDfs::AccordCse) => {}
        Some(OptionDfs::AccordIndividuel) => match cases.accord {
            Some(AccordDfs::Contrat | AccordDfs::ConsentementAnnuel) => {}
            Some(AccordDfs::Refus) => return Ok(None),
            None => {
                return Err(socle::refus!(
                    "Déduction forfaitaire spécifique de {} : la compagnie la choisit salarié par salarié. Dites sur sa fiche ({}) \
comment il l'accepte ({}, {}), ou son refus ({}).",
                    qui, droit::page!(Salaries), AccordDfs::Contrat, AccordDfs::ConsentementAnnuel, AccordDfs::Refus
                )
                .selon(&droit::avis::textes()?.deduction_choisie))
            }
        },
    }
    let categorie = fiche_prof.categorie.clone();
    // Le taux de l'annee (`DfsDuBareme::taux_de`).
    let taux = dfs.taux_de(fiche_prof, annee).ok_or_else(|| {
        socle::refus!(
            "Déduction forfaitaire spécifique de {} ({}) : le barème {} n'a pas de taux pour la catégorie << {} >>.",
            qui, profession, annee, categorie
        )
    })?;
    Ok(Some(DfsDuSalarie {
        profession,
        categorie,
        taux,
        rubriques: dfs.rubriques_abattues.rubriques.clone(),
        plafond_annuel: dfs.plafond_annuel.montant,
        frais_hors_assiette: dfs.frais_hors_assiette_de(profession),
        frais_non_cumules: dfs.frais_non_cumules.iter().map(|f| f.rubrique.clone()).collect(),
        cotise_sur_les_frais: cases.cotise_sur_les_frais,
        avantages_hors_assiette: dfs.avantages_hors_assiette.iter().map(|a| a.avantage).collect(),
    }))
}

/// Ce que le moteur sait calculer sous DFS, ce qu'il refuse en disant pourquoi, et LES REMBOURSEMENTS DE FRAIS QUE LA
/// DEDUCTION REINTEGRE dans l'assiette avant l'abattement (leur somme, rendue).
/// - un contrat paye au mois (permanent, CDD de droit commun) : l'assiette de son chomage (reglement general, art. 49,
///   << entrant dans l'assiette des cotisations de securite sociale >>, sans le << avant application de l'abattement >>
///   des annexes VIII et X), sa prevoyance conventionnelle (3090 : << servant de base aux cotisations de la securite
///   sociale >> ; 1285 : rien), ses tranches de retraite et son assiette minimum mensuelle ne sont pas portees : refus ;
/// - un cadre : l'Apec n'a pas de texte depose qui dise son assiette sous DFS : refus ;
/// - un remboursement de frais (une ligne hors assiette de nature `frais`, dans ses limites d'exoneration) reste hors de
///   l'assiette : le BOSS, Frais professionnels, § 2320, admet pour le spectacle que « l'ensemble des remboursements de
///   frais professionnels » se cumule avec la deduction, et l'integration « n'est pas obligatoire ». Trois se reintegrent
///   toujours (`DfsDuBareme::frais_non_cumules`) : le forfait mobilites durables (§ 1170), l'abonnement de transport
///   au-dela de sa part obligatoire (§ 760) et l'indemnite d'installation (§ 1740) ;
/// - LA COMPAGNIE QUI COCHE « COTISER AUSSI SUR LES FRAIS REMBOURSES » suit l'arrete seul : un remboursement que son
///   annexe 2 ne laisse pas hors de l'assiette pour la profession (`frais_hors_assiette`) se reintegre : l'article 9
///   (I, al. 4, `atelier/reference/sources/dfs/arrete-2025-frais-professionnels/articles-20261110.md`, l. 43) compose
///   l'assiette << y compris, le cas echeant, les indemnites versees [...] a titre de remboursement des frais
///   professionnels, a l'exception de celles >> de son annexe ; le BOSS, Frais professionnels, § 2240
///   (`atelier/reference/sources/boss/boss-frais-professionnels-20261013.txt`, l. 2794-2796) : ils << entrent
///   obligatoirement dans l'assiette des cotisations, prealablement a l'application de la deduction >> ; § 2250 (l. 2808) :
///   l'annexe 2 en est la << liste limitative >>.
/// - l'annexe 2, II (`atelier/reference/sources/dfs/annexes-2025/legi-arrete-20250904-frais-professionnels-annexe2-frais-hors-assiette-20250907.txt`),
///   laisse hors de l'assiette, pour toute profession, << La prise en charge obligatoire de 50 % du coût des titres de
///   transport des salariés ou la prime de transport de 4 euros >> (1°) et << La part contributive de l'employeur dans les
///   titres-restaurant dans les limites prévues au 19° de l'article 81 du code général des impôts >> (2°) : une ligne
///   dont la rubrique declare le type 18 (transports publics) ou 17 (titres-restaurant) reste dehors, ni reintegree ni
///   refusee (`DfsDuBareme::avantages_hors_assiette`). La part de l'abonnement au-dela de la prise en charge obligatoire
///   (`crate::abonnement_au_dela`), du meme type 18, n'est pas « obligatoire » : elle se reintegre.
///   INFERENCE, ecrite comme telle : la ligne hors assiette d'une autre rubrique de type 18 (une rubrique de la
///   compagnie) est la prise en charge obligatoire ; celle de type 17 est dans les limites du CGI, puisque la compagnie
///   l'a mise hors assiette.
///   La prime de transport de 4 euros (arrete du 28 septembre 1948, que l'annexe de 2005 nommait) n'a pas de type a
///   elle : le type 19 (transports personnels) porte aussi d'autres prises en charge, il n'en est pas.
/// Une ligne hors assiette se classe par ce qu'elle est, la nature de sa rubrique (`Rubrique::hors_assiette`), pas par
/// son code : un remboursement de frais d'une rubrique de la compagnie est un remboursement de frais.
/// - une ligne hors assiette qui n'est pas un remboursement de frais (une indemnite) : le rescrit BOSS-RES-000010 (meme
///   page, § 2325, l. 2923-2934) veut une indemnite de transport conventionnelle << dans l'assiette des cotisations et
///   contributions sociales des le 1er euro prealablement a l'application de l'abattement >> ; l'art. 9, I, al. 4 compose
///   l'assiette du << montant global des remunerations, indemnites, primes [...] >>. Aucun texte depose ne dit si une
///   autre indemnite hors assiette (une indemnite de rupture exoneree par sa propre regle) s'y reintegre : refus
///   (regle 1). Un acompte, un mouvement de tresorerie, n'est rien de tout cela.
fn dfs_applicable(
    eng: &Engagement, nat: &Nature, o: &DfsDuSalarie, lb: &[LigneBrut], sal: &ChampsSalarie, catalogues: &droit::catalogue::Catalogues,
    jour: &Jour,
) -> R<Montant> {
    let qui = eng.qui();
    if nat.mensuelle() {
        return Err(refus_detaille(format!("{} : la déduction forfaitaire spécifique ne se porte que sur un contrat d'usage, pas sur un contrat payé au mois.", qui), None, format!(
            "{} : une déduction forfaitaire spécifique sur un contrat payé au mois ({}). Le logiciel ne la porte que sur \
un contrat d'usage : pour un salarié au mois, l'assiette du chômage (règlement général d'assurance chômage, art. 49), sa \
prévoyance conventionnelle, ses tranches de retraite et son assiette minimum ne sont pas encore calculées sous déduction \
(atelier/reference/sources/dfs/LISEZ-MOI.md, << Ce qui manque >>). Rien n'est calculé.",
            qui, nat.libelle
        )));
    }
    // Un cadre (S21.G00.40.003 = 01) : la notion qui fait ajouter au bareme les lignes de l'Apec (`bareme_cadre`).
    if droit::bareme::est_cadre(sal) {
        return Err(refus_detaille(format!("{} : la déduction forfaitaire spécifique ne se porte pas sur la paie d'un cadre : aucun texte ne dit l'assiette de l'Apec sous déduction.", qui), None, format!(
            "{} : une déduction forfaitaire spécifique sur la paie d'un cadre (statut catégoriel 01, qui lui fait cotiser à \
l'Apec). L'assiette de l'Apec sous déduction n'est dans aucun texte déposé (atelier/reference/sources/dfs/LISEZ-MOI.md, \
<< Ce qui manque >>) : le logiciel ne la devine pas. Rien n'est calculé.",
            qui
        )));
    }
    let mut reintegres = Montant::ZERO;
    for l in lb.iter().filter(|l| !l.soumis && !l.montant.est_nul()) {
        let r = catalogues.rubrique(&l.code, jour)?;
        let (genre, reintegre) = (r.hors_assiette()?, o.reintegre(&r.regle()));
        // L'annexe 2, II, pour toute profession : la prise en charge des titres de transport, la part patronale des
        // titres-restaurant (`DfsDuBareme::avantages_hors_assiette`), reconnues au type que leur rubrique declare.
        if r.dsn_autres_bruts.is_some_and(|t| o.avantages_hors_assiette.contains(&t)) && !o.frais_non_cumules.contains(&r.regle()) {
            continue;
        }
        if genre == HorsAssiette::Revenu {
            return Err(refus_detaille(format!("{} : la ligne « {} » est hors assiette sans être un remboursement de frais, et il est sous déduction forfaitaire spécifique : la soumettre, ou en faire un remboursement de frais.", qui, l.libelle), None, format!(
                "{} : la ligne << {} >> est hors assiette et n'est pas un remboursement de frais, pour un salarié sous \
déduction forfaitaire spécifique ({}). L'arrêté du 4 septembre 2025 (art. 9, I, al. 4) compose l'assiette du << montant \
global des rémunérations, indemnités, primes [...] >> ; le rescrit BOSS-RES-000010 (§ 2325) veut une indemnité de \
transport conventionnelle dans l'assiette << dès le 1er euro préalablement à l'application de l'abattement >>, et aucun \
texte déposé ne dit ce que devient une autre indemnité hors assiette. Le logiciel ne le devine pas : si c'est un \
remboursement de frais, sa rubrique est de nature `frais` ; si elle entre dans l'assiette, elle est soumise. Rien n'est \
calculé.",
                qui, l.libelle, o.profession
            ))
            .selon(&droit::avis::textes()?.transport_dans_l_assiette));
        }
        if genre == HorsAssiette::Frais && reintegre {
            reintegres += l.montant;
        }
    }
    Ok(reintegres)
}

/// Ce que l'annee civile a deja deduit pour ce salarie avant ce contrat : les mois anterieurs de la meme annee
/// (`conges::dfs_des_mois_anterieurs` : leurs paies validees, et pour les mois d'un ancien logiciel la reprise des
/// cumuls de la fiche) et les contrats precedents du meme mois (`VariablesDUnePaie::du_mois`).
/// Arrete du 4 septembre 2025, art. 9, I, al. 1 : << dans la limite de 7 600 euros par annee civile >>. L'annee est
/// celle de la periode de paie, et les contrats d'un mois se suivent dans l'ordre de la saisie (le total de l'annee
/// n'en depend pas).
fn dfs_deja_deduite(ctx: &Contexte, eng: &Engagement, sal: &FicheSalarie, v: &VariablesDUnePaie) -> R<Montant> {
    let mut deja = crate::conges::dfs_des_mois_anterieurs(ctx, v, eng.periode_payee()?.fin().mois_civil())?;
    for p in v.du_mois() {
        let sienne = p.salarie.id == sal.id || p.engagement.salarie == eng.salarie;
        if sienne {
            if let Some(d) = &p.deduction_forfaitaire {
                deja += d.montant;
            }
        }
    }
    Ok(deja)
}

// ---------------------------------------------------------------- calculer

fn pss_du_contexte(ctx: &Contexte) -> impl Fn(socle::mois::Annee) -> socle::echec::R<droit::plafond::Pss> + '_ {
    move |a| ctx.plafond_securite_sociale(a)
}

/// La pile d'un salarie : `bareme_applique` sur le bareme du jour `fin` de la compagnie (son epoque,
/// `droit::contexte::EpoquesDuBareme`), pour sa nature, sa caisse de conges et son statut.
pub(crate) fn bareme_du_salarie(ctx: &Contexte, sal: &SalarieDuContrat, nat: &Nature, embauche: &Jour, fin: &Jour, caisse: bool, cpf_cdd: bool, majoration: bool, apprenti: bool) -> R<Arc<Pile>> {
    pile(ctx, sal, nat, embauche, fin, caisse, cpf_cdd, majoration, apprenti, false)
}

/// LE PLAFOND JOURNALIER DE LA BASE CONGES SPECTACLES d'un contrat (`droit::clauses::plafond_conges_spectacles`) : sur la
/// convention du contrat, celle que la DSN declare (S21.G00.40.017) et que le bulletin imprime
/// (`minima::idcc_du_contrat`), la case de la fiche Employeur et le metier de la fiche. La paie (`calculer_periode`) et le
/// certificat d'un mois importe (`routes::dossier_salarie`) le lisent ici.
pub fn plafond_conges_spectacles(ctx: &Contexte, spectacle: Option<&droit::fiche::Spectacle>, sal: &SalarieDuContrat) -> R<Option<socle::grandeurs::MontantUnitaire>> {
    let idcc_du_contrat = match ctx.entreprise.idcc.dite() {
        Some(i) => Some(crate::minima::idcc_du_contrat(i, spectacle, sal, sal.metier_de_la_paie()?.as_ref())?),
        None => None,
    };
    droit::clauses::plafond_conges_spectacles(idcc_du_contrat.as_ref(), ctx.entreprise.plafond_conges_spectacles, sal.code_emploi_ft.dite().filter(|c| !c.est_permanent()))
}

/// La pile d'une paie IMPORTEE, qui ne range que ses bases : ses taux se lisent sur ses pieces
/// (`bareme::EntrepriseLue::taux_lus`).
pub(crate) fn bareme_pour_ranger(ctx: &Contexte, sal: &SalarieDuContrat, nat: &Nature, embauche: &Jour, fin: &Jour, caisse: bool, majoration: bool) -> R<Arc<Pile>> {
    pile(ctx, sal, nat, embauche, fin, caisse, false, majoration, nat.cle == droit::natures::NatureDeContrat::Apprentissage, true)
}

fn pile(ctx: &Contexte, sal: &SalarieDuContrat, nat: &Nature, embauche: &Jour, fin: &Jour, caisse: bool, cpf_cdd: bool, majoration: bool, apprenti: bool, taux_lus: bool) -> R<Arc<Pile>> {
    let ent = droit::bareme::EntrepriseLue { taux_lus, ..ctx.entreprise_lue(fin)? };
    let partage = ctx.bareme_lu(fin, &ent)?;
    Ok(Arc::new(bareme_applique(&partage, &ent, sal, nat, embauche, fin, caisse, cpf_cdd, majoration, apprenti)?))
}

/// La fiche salarie telle qu'elle vaut pour l'engagement `eng`, emploi compris (`emplois::emploi_de`). Un contrat
/// d'usage la lit telle qu'au premier jour du contrat (un nouveau contrat est un nouveau contrat) ; un contrat paye au
/// mois, telle qu'a la fin de la periode payee (`emplois::emploi_du_mois`). La paie (`calculer`) et ce qui lit un contrat
/// sans le payer (`amorcage::embauche` : la DPAE, le signalement d'amorcage, les emplois multiples de la DSN) la
/// lisent ici, et pas autrement : deux lectures d'un meme contrat feraient deux emplois.
pub(crate) fn fiche_de_l_engagement(ctx: &Contexte, imprevus: &crate::imprevus::ImprevusLus, premier: R<Option<Jour>>, eng: &Engagement) -> R<SalarieDuContrat> {
    let nat = eng.nat()?;
    let cle = &eng.salarie;
    crate::fiche_du_salarie(ctx, cle)?;
    let emploi = &eng.emploi;
    // Le metier que la carte choisit, tel que l'engagement l'a choisi (`Engagement::metier`) : celui que la fiche de sa
    // paie porte (`droit::fiche::SalarieDuContrat::metier_de_la_paie`).
    let metier = eng.metier.clone();
    let fiche = if let Some(au_mois) = nat.au_mois() {
        // La fiche de la derniere periode elementaire : un mois decoupe declare la derniere valeur connue
        // (norme DSN 2026.1, § 2.1.2.4, p. 22) ; un mois d'un seul tenant, la periode de paie entiere. La dispense de
        // sante se lit sur ces memes bornes (`dispense_de_la_periode`).
        let derniere = *crate::periodes::bornes(ctx, eng)?.last().ok_or_else(|| socle::refus!("aucune période de paie"))?;
        let du_mois = droit::emplois::emploi_du_mois(ctx, cle, &derniere)?;
        let fiche = dispense_de_la_periode(emploi_de(&du_mois, emploi)?, &au_mois, &derniere)?;
        sante_de_la_suspension(ctx, imprevus, eng, &au_mois, convention_de_l_employeur(ctx, SalarieDuContrat::de_la_carte(fiche, metier)))?
    } else {
        convention_de_l_employeur(ctx, SalarieDuContrat::de_la_carte(emploi_de(&ctx.salarie_au(cle, &eng.contrat().debut())?, emploi)?, metier))
    };
    let mut fiche = etablissement_du_contrat(fiche, eng);
    // L'embauche que ce contrat est (`DebutDeLAnciennete::Embauche`) date l'anciennete que la fiche ne dit pas encore ;
    // une anciennete ni dite ni lue reste vide, et ce qui la lit refuse en la nommant.
    match DebutDeLAnciennete::de(&fiche.fiche.champs, eng.contrat().debut(), premier)? {
        DebutDeLAnciennete::Embauche(j) => fiche.fiche.champs.date_anciennete = Some(j),
        DebutDeLAnciennete::Dite(_) | DebutDeLAnciennete::NonDite => {}
    }
    // Un stagiaire cotise aux taux du cas general, quel que soit le metier qu'il apprend (Urssaf, « Accueillir un stagiaire
    // étudiant » : les CTP du cas general) : les taux reduits des artistes sont ceux de l'artiste du spectacle. Un stage qui
    // ne dit pas son metier le demande comme tout engagement (`statut_de`) : la DSN le declare.
    if nat.stage() && fiche.fiche.champs.statut.est_dite() {
        fiche.fiche.champs.statut = Some(Statut::Technicien);
    }
    Ok(fiche)
}

/// LA CONVENTION DE L'EMPLOYEUR sur la fiche que la paie lit (`droit::caisse_conges::IDCC_DE_L_EMPLOYEUR`) : l'IDCC de
/// l'entreprise, telle que `ctx` la lit. Le domaine d'activite de l'annexe 8 se lit a cette convention
/// (`droit::caisse_conges::intermittent`).
pub(crate) fn convention_de_l_employeur(ctx: &Contexte, mut fiche: SalarieDuContrat) -> SalarieDuContrat {
    fiche.idcc_de_l_employeur = ctx.entreprise.idcc.dite().filter(|i| !i.is_empty()).cloned();
    fiche
}

/// L'ETABLISSEMENT DE RATTACHEMENT du salarie pour ce contrat (S21.G00.11.001, « l'etablissement de rattachement
/// administratif du salarie », `norme-dsn/texte/bloc-S21.G00.11.txt`) : celui que l'engagement dit, quand la compagnie en a
/// plusieurs ; sinon le principal. La fiche le porte en `etablissement`, que la DSN, les signalements et le bareme lisent
/// (`droit::bareme::etablissement_du_salarie`).
pub fn etablissement_du_contrat(mut fiche: SalarieDuContrat, eng: &Engagement) -> SalarieDuContrat {
    fiche.etablissement = eng.etablissement.clone();
    fiche
}

/// LE JOUR D'OU PART L'ANCIENNETE DANS L'ENTREPRISE d'un salarie pour un contrat (S21.G00.86.003, « l'anciennete dans l'entreprise » :
/// `norme-dsn/texte/bloc-S21.G00.86.txt` ; la 3090, annexe I, art. 3.11, compte des « ans de presence » :
/// `kali-3090-titres-vii-x-xi-annexes-20260924.md`). Seule la compagnie la connait (la case « Dans la compagnie depuis »,
/// `date_anciennete`), sauf un fait que le moteur lit : un salarie qu'aucun engagement anterieur ne nomme chez la
/// compagnie, saisi ou importe, entre chez elle par ce contrat, et son anciennete part de son premier jour. INFERENCE :
/// l'anciennete dans l'entreprise commence a l'entree dans l'entreprise. La validation et le calcul la lisent ici
/// (`routes::fiches::anciennete_a_l_embauche`, `fiche_de_l_engagement`), et nulle part ailleurs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DebutDeLAnciennete {
    /// La date que la fiche dit.
    Dite(Jour),
    /// Aucun engagement anterieur : ce contrat est l'embauche, qui commence ce jour-la.
    Embauche(Jour),
    /// Ni dite, ni lue : un engagement anterieur nomme le salarie, la fiche ne dit pas depuis quand il est la.
    NonDite,
}

impl DebutDeLAnciennete {
    /// D'ou part l'anciennete de `fiche` pour un contrat qui commence le `debut`. `premier` : le premier jour ou un
    /// engagement de la compagnie nomme le salarie (`variables::VariablesDeLaCompagnie::premier_engagement`), ou son
    /// refus, qui ne compte que si la fiche ne la dit pas.
    pub fn de(fiche: &ChampsSalarie, debut: Jour, premier: R<Option<Jour>>) -> R<DebutDeLAnciennete> {
        if let Some(d) = fiche.date_anciennete.dite() {
            return Ok(DebutDeLAnciennete::Dite(*d));
        }
        Ok(if premier?.is_some_and(|p| p < debut) { DebutDeLAnciennete::NonDite } else { DebutDeLAnciennete::Embauche(debut) })
    }

    /// Le jour d'ou elle part ; non dite, le calcul qui la lit refuse en nommant la case de la fiche `fiche`.
    pub fn jour(self, fiche: &droit::fiche::FicheSalarie) -> R<Jour> {
        match self {
            DebutDeLAnciennete::Dite(j) | DebutDeLAnciennete::Embauche(j) => Ok(j),
            DebutDeLAnciennete::NonDite => Err(droit::fiche::QuiSeRemplit::a_remplir(fiche, droit::fiche::CaseSalarie::DateAnciennete).manque()),
        }
    }
}

/// LE STATUT DU SALARIE, artiste ou technicien : celui du metier de l'engagement, pose par-dessus la fiche
/// (`fiche_de_l_engagement`), ou a defaut celui du metier habituel de la fiche. Il choisit la section du bareme
/// (l'abattement de l'arrete du 24/01/1975 ne vise que les artistes), le plafond, la regle d'un mois incomplet. Ni
/// l'un ni l'autre ne le dit : refus, rien ne le devine ; le metier se choisit a l'engagement, c'est la qu'on le demande.
pub(crate) fn statut_de(sal: &ChampsSalarie) -> R<Statut> {
    sal.statut.dite().copied().ok_or_else(|| {
        socle::echec::cle("Cet engagement ne dit pas le métier du salarié, artiste ou technicien : le choisir sur la carte de l'engagement.", "metier")
            .reclasser(socle::echec::Classe::SaisieIncomplete)
    })
}

/// La paie d'un engagement, ses variables en main (`variables::VariablesDUnePaie`, son panier, que `engagement::charger_donnees`
/// remplit), dont les paies deja calculees des cartes valides du meme mois, dans l'ordre de la saisie (`du_mois`) : le calcul ne
/// relit rien de son salarie. La deduction forfaitaire specifique d'un salarie se plafonne par annee civile, contrats precedents du mois
/// compris (`dfs_deja_deduite`). Un mois d'un seul tenant se calcule en une fois (`calculer_periode`) ; un mois ou
/// le statut, la categorie ou la quotite d'un contrat paye au mois change en cours de periode se decoupe en periodes
/// elementaires (`periodes::bornes`), chacune calculee de meme, les periodes deja calculees comptant parmi les
/// precedentes, et la paie du mois en est la somme (`periodes::assembler`).
///
/// Un maintien de salaire garanti en net (`maintien::au_net`) se reconstitue par ce meme calcul, refait sur les lignes du
/// mois jusqu'a ce que le net garanti soit atteint au centime ; la paie est alors celle de ce montant. Les jours de ses
/// suites reduisent le plafond tant que son complement net n'est pas connu (`maintien::AuNet::jours`) : quand la
/// reconstitution le trouve positif, ils sont maintenus (BOSS, assiette generale, § 820), le plafond les rend, et la
/// reconstitution se refait sur ce plafond. Sa garantie, calculee sur le mois sans les jours d'arret parmi les jours sans
/// remuneration (`maintien::Reconstitution::arrets`), est la meme aux deux passages ; les jours rendus le restent.
///
/// Une valeur que cette paie lit et qui ne se lit plus la ferme, et elle seule (`Contexte::exiger_lisible`).
pub(crate) fn calculer_apres(ctx: &Contexte, eng: &Engagement, v: &VariablesDUnePaie) -> R<Paie> {
    ctx.exiger_lisible(droit::fiche::CeQueRegleUneCase::LaPaie, Some(eng.contrat().debut()), [&eng.salarie], &eng.spectacle)?;
    // Ce qui manque a son indemnite kilometrique ferme sa paie, et elle seule (`crate::kilometres_au_bareme`).
    if let Some(manque) = &eng.kilometres_a_dire {
        return Err(manque.clone());
    }
    // Une paie, un compte : ses periodes et les tours d'un maintien au net sont sous ce seul garde.
    let _calcul = socle::compteurs::calcul_d_une_paie();
    calculer_du_mois(ctx, eng, v)
}

/// La paie d'une periode de `eng` (le mois d'un seul tenant, ou une periode elementaire), son maintien garanti en net
/// reconstitue (`maintien::au_net`), et l'avis qui le dit. Le net garanti d'un mois decoupe se reconstitue dans chacune de
/// ses periodes, sur les jours d'arret qu'elle porte et au salaire de ses termes : ce que le salarie aurait recu ces
/// jours-la.
fn calculer_d_un_tenant(ctx: &Contexte, eng: &Engagement, v: &VariablesDUnePaie) -> R<(Paie, Option<AnneeDeLaPeriode>, Option<Avis>)> {
    let reconstituer = |e: &Engagement| {
        let mut paie_des = |lignes: Vec<crate::LignePaie>, hors: &std::collections::BTreeSet<socle::date::Jour>| {
            let mut x = e.clone();
            x.lignes = lignes;
            if !hors.is_empty() {
                let sans = x.sans_remuneration.as_ref().ok_or_else(|| socle::fichiers::absent("sans_remuneration"))?;
                x.sans_remuneration = Some(sans.hors(hors));
            }
            Ok(calculer_periode(ctx, &x, v)?.0)
        };
        crate::maintien::au_net(&e.lignes, &mut paie_des)
    };
    let Some(mut r) = reconstituer(eng)? else {
        let (p, annee) = calculer_periode(ctx, eng, v)?;
        return Ok((p, annee, None));
    };
    let mut e = eng.clone();
    if !r.maintenus.is_empty() {
        let sans = e.sans_remuneration.as_ref().ok_or_else(|| socle::fichiers::absent("sans_remuneration"))?;
        e.sans_remuneration = Some(sans.hors(&r.maintenus));
        r = reconstituer(&e)?.ok_or_else(|| socle::refus!("{} : la ligne du maintien à reconstituer en net a disparu entre deux calculs de la paie.", eng.qui()))?;
    }
    e.lignes = crate::maintien::avec_le_montant(&e.lignes, r.montant);
    let (p, annee) = calculer_periode(ctx, &e, v)?;
    Ok((p, annee, Some(r.avis)))
}

/// La paie d'un mois, d'un seul tenant ou en periodes elementaires (`calculer_d_un_tenant`).
fn calculer_du_mois(ctx: &Contexte, eng: &Engagement, v: &VariablesDUnePaie) -> R<Paie> {
    let bornes = crate::periodes::bornes(ctx, eng)?;
    if bornes.len() <= 1 {
        let (mut p, annee, reconstitue) = calculer_d_un_tenant(ctx, eng, v)?;
        let avis = avis_du_mois(ctx, &p, annee.as_slice())?;
        p.ecrire().avertissements.extend(avis.into_iter().chain(reconstitue));
        return Ok(p);
    }
    let mut parts: Vec<Paie> = Vec::new();
    // L'avis de la bascule de la CET va a la paie du mois, une fois, net de ses periodes (`avis_du_mois`).
    let mut annees: Vec<AnneeDeLaPeriode> = Vec::new();
    let mut reconstitues: Vec<Avis> = Vec::new();
    for e in crate::periodes::engagements_des_periodes(ctx, eng, &bornes, v.premier_engagement())? {
        let avant: Vec<Paie> = v.du_mois().iter().chain(parts.iter()).cloned().collect();
        let (p, annee, reconstitue) = calculer_d_un_tenant(ctx, &e, &v.clone().apres(&avant))?;
        parts.push(p);
        annees.extend(annee);
        reconstitues.extend(reconstitue);
    }
    let mut p = crate::periodes::assembler(ctx, eng, parts)?;
    let avis = avis_du_mois(ctx, &p, &annees)?;
    p.ecrire().avertissements.extend(avis.into_iter().chain(reconstitues));
    Ok(p)
}

/// La pile de bareme sur laquelle se calcule la paie `p` (celle de `calculer_periode`, du meme cache) : le bulletin en clair
/// y lit le texte qui fonde chaque ligne (`Rubrique::source`), et l'annexe du bulletin les contributions qu'elle regroupe.
pub fn pile_de_la_paie(ctx: &Contexte, p: &Paie) -> R<Arc<Pile>> {
    let eng = &p.engagement;
    let nat = eng.nat()?;
    let caisse = droit::caisse_conges::affilie(&nat, &p.salarie, &eng.contrat())?;
    let cpf_cdd = droit::cpf_cdd::ouvre_cpf_cdd(
        eng.nature,
        eng.motif_recours,
        &crate::numeros::le_contrat(eng.numero.as_ref(), &eng.salarie),
        droit::cpf_cdd::OuSeDitLeMotif::SurLaCarte,
    )?;
    let majoration = droit::majoration_chomage::due(&nat, eng.motif_recours, &eng.contrat())?;
    bareme_du_salarie(ctx, &p.salarie, &nat, &eng.contrat().debut(), &eng.periode_payee()?.fin(), caisse, cpf_cdd, majoration, eng.en_apprentissage()?)
}

/// Les garanties de prevoyance de la paie `p` : celles de sa pile de bareme (`Pile::garanties_de_prevoyance`).
pub fn garanties_de_prevoyance(ctx: &Contexte, p: &Paie) -> R<Vec<IdDeCotisation>> {
    Ok(pile_de_la_paie(ctx, p)?.garanties_de_prevoyance())
}

/// LA DISPENSE DE SANTE A DES BORNES. Les accords de branche deposes en
/// donnent : la dispense de l'assure individuel « ne peut jouer que jusqu'a l'echeance du contrat individuel », celle
/// d'une couverture collective se justifie chaque annee, et le salarie « cessant de justifier » de son cas adhere
/// (CCN 3090, art. 9.2 et 9.2.2 b et d, `atelier/reference/sources/kali-3090-accord-sante-permanents-20240719-20261011.md` ;
/// CCNEAC XII.2.1.8.1 b, `kali-1285-accord-frais-de-sante-20260130-20261011.md` l. 78). La fiche porte le motif (`sante_dispense`) et, s'il y a lieu, `sante_dispense_depuis` et
/// `sante_dispense_jusqu_au` ; hors de ces bornes, le salarie est affilie : la fiche que la paie lit perd le motif, et
/// le bareme (`bareme_sante`) comme la DSN (`dsn::affiliations_du_permanent`) le traitent en affilie.
///
/// La periode payee entiere dans la dispense : dispense ; entiere dehors : affilie. Une borne en cours de periode
/// (une dispense qui commence avec le contrat n'en est pas une) refuse : le partage de la cotisation du mois entre
/// dispense et affiliation n'est dit par aucun texte depose (regle 1).
pub(crate) fn dispense_de_la_periode(mut fiche: FicheSalarie, au_mois: &AuMois, payee: &Periode) -> R<FicheSalarie> {
    let sienne = fiche.permanent.ouvrir(au_mois);
    if sienne.sante_dispense.remplie().is_none() {
        return Ok(fiche);
    }
    let depuis = sienne.sante_dispense_depuis.dite().copied();
    let jusqu_au = sienne.sante_dispense_jusqu_au.dite().copied();
    if depuis.is_some_and(|d| d > payee.fin()) || jusqu_au.is_some_and(|j| j < payee.debut()) {
        fiche.champs.permanent.ouvrir_mut(au_mois).sante_dispense = None;
        return Ok(fiche);
    }
    let borne = match (depuis.filter(|d| *d > payee.debut()), jusqu_au.filter(|j| *j < payee.fin())) {
        (Some(d), _) => Some(format!("commence le {}", d.jj_mm_aaaa())),
        (None, Some(j)) => Some(format!("finit le {}", j.jj_mm_aaaa())),
        (None, None) => None,
    };
    if let Some(borne) = borne {
        let qui = [fiche.prenom.portee(), fiche.nom.portee()].into_iter().flatten().filter(|v| !v.is_empty()).collect::<Vec<_>>().join(" ");
        return Err(socle::refus!(
            "{} : sa dispense de complémentaire santé {}, en cours de période payée (du {} au {}). Le logiciel ne partage \
pas la cotisation santé d'un mois entre dispense et affiliation : aucun texte déposé ne dit comment. Dater la borne de \
la dispense au premier jour d'un mois (fiche salarié, « Dispense depuis ») ou au dernier jour d'un mois (« Dispense \
jusqu'au »), si l'organisme et la convention le permettent ; sinon c'est à trancher. Rien n'est calculé.",
            if qui.is_empty() { "Ce salarié".to_string() } else { qui },
            borne,
            payee.debut().jj_mm_aaaa(),
            payee.fin().jj_mm_aaaa()
        ));
    }
    Ok(fiche)
}

/// LA COMPLEMENTAIRE SANTE D'UN MOIS ENTIEREMENT SUSPENDU SANS INDEMNISATION. Un permanent dont toute la
/// periode payee est couverte par des suspensions non remunerees (conge parental 632, sabbatique 639, sans solde 501... :
/// `imprevus::suspendu_sans_remuneration` ; un arret de travail n'en est pas une) :
///
/// - **3090** : « Le benefice des garanties [...] est suspendu pour les salaries permanents dont le contrat de travail est
///   suspendu et ne donne lieu a aucune indemnisation » ; le salarie qui veut rester affilie paie « integralement » les
///   deux parts, que « l'organisme assureur preleve [...] directement aupres du salarie » (accord du 19/07/2024, etendu,
///   art. 4.2 et 15, `atelier/reference/sources/kali-3090-accord-sante-permanents-20240719-20261011.md`). Ni cotisation ni
///   part patronale sur la paie de ce mois, donc rien a reintegrer au net fiscal : la fiche porte `sante_suspendue`.
/// - **toute autre convention** (1285 : l'accord du 30/01/2026 ne parle que de la suspension « indemnisee » ; un contrat
///   d'entreprise) : AUCUN TEXTE DEPOSE ne dit ce que devient la sante ; le droit commun laisse le maintien facultatif
///   (instruction DSS/3C/5B/2021/127, II.B, `atelier/reference/sources/suspension-non-remuneree/dss-instruction-3c5b-2021-
///   127-suspension-contrat-prevoyance-20210617.txt`) et c'est le contrat d'adhesion de la compagnie qui tranche. La fiche
///   Employeur le dit (`SANTE_SUSPENSION`) : « suspendue », comme la 3090 ; « maintenue », la paie cotise comme un mois
///   ordinaire (la part patronale se reintegre alors au net fiscal, CGI 83, 1° quater, et le montant soumis au PAS reste a
///   0.00 : `pas::du_versement`). Sans reponse, refus (regle 1).
///
/// La prevoyance n'a rien a suspendre ici : 3090 et 1285 l'assoient sur la remuneration (tranche A, tranche 1 ;
/// `legifrance-3090-prevoyance-titre12-20260919.md`, `legifrance-1285-prevoyance-titre12-20260919.md`), nulle ce mois-la.
fn sante_de_la_suspension(ctx: &Contexte, imprevus: &crate::imprevus::ImprevusLus, eng: &Engagement, au_mois: &AuMois, mut fiche: SalarieDuContrat) -> R<SalarieDuContrat> {
    if fiche.permanent.ouvrir(au_mois).sante_dispense.remplie().is_some() {
        return Ok(fiche);
    }
    let cle = fiche.id.to_string();
    // Le mois du contrat, pas une de ses periodes elementaires : la suspension se juge sur toute la periode de paie.
    let payee = eng.contrat_du_mois()?;
    let fin = payee.fin();
    let suspensions = crate::imprevus::suspendu_sans_remuneration(imprevus, &fiche.id, eng.numero.as_ref(), &eng.contrat().debut(), &payee)?;
    if suspensions.is_empty() {
        return Ok(fiche);
    }
    let motifs: Vec<&str> = suspensions.iter().filter_map(|s| s.suspension()).map(|s| s.motif.code()).collect();
    let ent = ctx.entreprise_au(&fin);
    let idcc = ent.idcc.dite();
    let pourquoi = if idcc == Some(&droit::fiche::IDCC_3090) {
        format!(
            "contrat suspendu sans indemnisation tout le mois (motif {}) : les garanties de santé sont suspendues",
            motifs.join(", ")
        )
    } else {
        match ent.permanent.ouvrir(au_mois).sante_suspension_non_indemnisee.dite() {
            Some(droit::fiche::SanteSuspension::Suspendue) => format!(
                "contrat suspendu sans indemnisation tout le mois (motif {}) : les garanties de santé sont suspendues (fiche \
Employeur, « {} »)",
                motifs.join(", "),
                SANTE_SUSPENSION_SUSPENDUE
            ),
            Some(droit::fiche::SanteSuspension::Maintenue) => return Ok(fiche),
            None => {
                let qui = [fiche.prenom.portee(), fiche.nom.portee()].into_iter().flatten().filter(|v| !v.is_empty()).collect::<Vec<_>>().join(" ");
                return Err(droit::fiche::CaseARemplir::de_l_entreprise(SANTE_SUSPENSION).refus(
                    socle::echec::Classe::CaseExigee,
                    format!(concat!("{} : son contrat est suspendu sans indemnisation, et la fiche Employeur ne dit pas ce que devient sa complémentaire santé : le dire dans ", droit::page!(Employeur), ", « Santé d'un permanent suspendu sans indemnisation »."), if qui.is_empty() { cle.clone() } else { qui }),
                ));
            }
        }
    };
    fiche.sante_suspendue = Some(pourquoi);
    Ok(fiche)
}

/// Le contrat de cette paie est-il declare a la caisse des Conges Spectacles (`caisse_conges::affilie`, D. 7121-41) :
/// son contrat et la fiche qu'elle a lue.
pub(crate) fn declaree_a_la_caisse_des_conges(p: &Paie) -> R<bool> {
    let e = &p.engagement;
    droit::caisse_conges::affilie(&*e.nat()?, &p.salarie, &e.contrat())
}

/// La meme question pour la saisie `e` d'un contrat paye au mois, avant que son engagement ne soit construit (le solde de
/// tout compte de `conges::lignes_du_mois`) : sa fiche telle que sa paie la lira au dernier jour du contrat, le metier que
/// la saisie dit l'emportant (`fiche_de_l_engagement`, `emploi_de`). `emploi` : celui que l'engagement resout
/// (`emploi_de_la_carte`), qui passe avant la fiche.
pub(crate) fn saisie_declaree_a_la_caisse_des_conges(ctx: &Contexte, e: &crate::saisie::Carte, emploi: &droit::emplois::EmploiEngagement, fin: &Jour) -> R<bool> {
    let nat = e.nature_lue()?;
    // Le solde lit le debut que la carte ecrit (`conges::debut_de`) : sans lui, il refuse, meme quand un jour est joue.
    let contrat = match e.debut {
        Some(_) => e.contrat()?,
        None => None,
    }
    .ok_or_else(|| crate::carte::manque(crate::saisie::Champ::Debut))?;
    let cle = e.salarie.as_ref().ok_or_else(|| crate::carte::manque(crate::saisie::Champ::Salarie))?;
    // Le metier de la paie, par le meme chemin (`SalarieDuContrat::metier_de_la_paie`) : celui que la carte choisit.
    let metier = e.metier_lu(&ctx.lu)?;
    let fiche = convention_de_l_employeur(ctx, SalarieDuContrat::de_la_carte(emploi_de(&ctx.salarie_au(cle, fin)?, emploi)?, metier));
    droit::caisse_conges::affilie(&nat, &fiche, &contrat)
}

/// LA PERIODE D'ESSAI QUE L'ENGAGEMENT STIPULE, plus longue que la duree maximale de son contrat (`droit::essai::au_dela`,`droit::essai` : C. trav.
/// L. 1242-10 pour un CDD, L. 1221-19 pour un CDI, la convention 3090 art. 7.4 pour un artiste en CDI). Sa categorie se lit
/// sur la fiche du salarie telle que l'engagement la voit (`fiche_de_l_engagement`).
pub(crate) fn essai_trop_long(ctx: &Contexte, eng: &Engagement, nat: &Nature, sal: &droit::fiche::FicheSalarie) -> R<Option<Avis>> {
    let Some(jours) = eng.ecrit.periode_essai_jours else { return Ok(None) };
    // Rompu avant son terme, un contrat a duree determinee ne dit plus la duree prevue sur laquelle la loi compte.
    if !nat.duree_indeterminee && nat.rompu_avant_terme(eng.motif_rupture) {
        return Ok(None);
    }
    let artiste = statut_de(sal)? == Statut::Artiste;
    let plafond = droit::essai::plafond(nat, &eng.contrat(), sal.statut_conventionnel.dite().copied(), artiste, ctx.entreprise.idcc.dite())?;
    Ok(droit::essai::au_dela(jours, plafond.as_ref()))
}

/// La paie d'un engagement sur sa periode (la periode de paie, ou une periode elementaire), dans l'ordre du §7. La
/// configuration de la compagnie se lit a la fin de cette periode (`Contexte::au`).
pub(crate) fn calculer_periode(ctx: &Contexte, eng: &Engagement, v: &VariablesDUnePaie) -> R<(Paie, Option<AnneeDeLaPeriode>)> {
    let nat = eng.nat()?;
    let fin_periode = eng.periode_payee()?.fin();
    let ctx = &ctx.au(&fin_periode)?;
    let sal = fiche_de_l_engagement(ctx, v.imprevus(), v.premier_engagement(), eng)?;
    // Un contrat paye au mois n'a pas de spectacle ; un CDDU joue le sien, sauf la paie importee que la comparaison refait
    // sans lui (`Engagement::sans_spectacle`) : elle n'en lit que la convention de la compagnie (`minima::idcc_du_contrat`).
    let spec = match (nat.mensuelle(), &eng.spectacle, eng.sans_spectacle) {
        (true, _, _) | (false, None, Some(_)) => None,
        (false, Some(s), _) => Some(crate::fiche_du_spectacle(ctx, s)?),
        (false, None, None) => return Err(crate::carte::manque(crate::saisie::Champ::Spectacle)),
    };
    // Le contrat est-il declare a la caisse des Conges Spectacles ? (`caisse_conges::affilie` : un CDDU de moins de
    // douze mois, un CDD de droit commun de moins de douze mois d'un artiste.)
    let caisse = droit::caisse_conges::affilie(&nat, &sal, &eng.contrat())?;
    // Le contrat ouvre-t-il la contribution CPF-CDD (C. trav. L. 6331-6) ? Un CDD de droit commun, ni saisonnier,
    // ni contrat aide (`droit::cpf_cdd`, la regle du bloc 44).
    let cpf_cdd = droit::cpf_cdd::ouvre_cpf_cdd(
        eng.nature,
        eng.motif_recours,
        &crate::numeros::le_contrat(eng.numero.as_ref(), &eng.salarie),
        droit::cpf_cdd::OuSeDitLeMotif::SurLaCarte,
    )?;
    let majoration = droit::majoration_chomage::due(&nat, eng.motif_recours, &eng.contrat())?;
    let bar = bareme_du_salarie(ctx, &sal, &nat, &eng.contrat().debut(), &fin_periode, caisse, cpf_cdd, majoration, eng.en_apprentissage()?)?;

    // 7.2 : les lignes de remuneration.
    let lb = lignes_brut(eng, ctx)?;
    if caisse {
        // La caisse paie ses conges (D. 7121-41) : l'employeur ne les paie pas en plus.
        let conges = |c: &droit::catalogue::CodeDeRubrique| matches!(c.as_str(), "absence_conges_payes" | "indemnite_compensatrice_conges") || droit::catalogue::RubriqueDuMois::IndemniteCongesPayes.nomme(c);
        if let Some(l) = lb.iter().find(|l| conges(&l.code)) {
            return Err(refus_detaille("Cette ligne paie des congés à un salarié déclaré à la caisse des Congés Spectacles : c'est la caisse qui les lui verse ; retirer la ligne.", None, format!(
                "{} : la ligne << {} >> paie des congés à un salarié que l'employeur déclare à la caisse des \
Congés Spectacles (code du travail D. 7121-41 ; `caisse_conges::affilie`) : c'est la caisse qui les lui verse. Les payer aussi au bulletin serait les payer deux fois. Refus.",
                eng.qui(),
                l.code
            ))
            .selon(&droit::regles::regles()?.conges_a_la_caisse.source));
        }
    }
    // CE QUE LE CALCUL LIT, une variable typee par fait (`Entrees`) : le contexte s'arrete ici.
    let remuneration = remunerations(ctx, eng, &lb, &bar.contribution_de_rupture)?;
    // Le plafond de la paie, le meme partout (`plafond_de_l_engagement`) : corrige a la quotite d'un temps partiel, sauf
    // renonciation de l'etablissement ou artiste (`plafond_temps_partiel`). Les assiettes plafonnees qu'il donne se
    // calculent a un seul endroit (`droit::plafond::assiettes_plafonnees`), regularisees sur l'annee civile pour une paie
    // qui se regularise (`plafonnement`).
    let plafond_urssaf = plafond_de_l_engagement(ctx, eng, &sal)?;
    // La deduction forfaitaire specifique que la fiche exerce (`deduction_forfaitaire`), et les remboursements de frais
    // qu'elle reintegre dans l'assiette avant l'abattement (`dfs_applicable`) : l'abattement porte sur eux (7.5 bis), et
    // l'assiette du chomage, prise avant l'abattement, les compte (7.6).
    let deduction = match deduction_forfaitaire(&bar, &CasesDeLaDfs::des_fiches(&sal, &ctx.entreprise))? {
        Some(dfs) => {
            let reintegres = dfs_applicable(eng, &nat, &dfs, &lb, &sal, ctx.lu.catalogues()?, &ctx.lue_au)?;
            Some(DeductionDuSalarie { dfs, reintegres, deja: dfs_deja_deduite(ctx, eng, &sal, v)? })
        }
        None => None,
    };
    let plafonnement = plafonnement(ctx, eng, &sal, v)?;
    let smic = ctx.smic(&fin_periode)?;
    let mois_paye = fin_periode.mois_civil();
    let exoneration = crate::apprentissage::exoneration(eng, smic)?;
    if exoneration.is_some() && sal.statut.dite() == Some(&droit::fiche::Statut::Artiste) {
        return Err(socle::refus!("PuppetPaie ne fait pas la paie d'un apprenti artiste : aucun texte ne dit quels taux l'Urssaf attend. Si c'est votre cas, écrivez-nous avec « Un problème, une idée ? ». Sinon, choisissez un métier de technicien ou d'administratif, ou une autre nature de contrat."));
    }
    let entrees = Entrees {
        nature: &nat,
        jours: eng.jours,
        caisse_des_conges: caisse,
        qui: eng.qui(),
        salarie: SalarieDeLaPaie { statut: sal.statut.dite().copied(), domicile: sal.champs.domicile_fiscal(), cadre: droit::bareme::est_cadre(&sal) },
        remuneration: &remuneration,
        bareme: &bar,
        smic,
        plafond_urssaf,
        plafond_sante: if nat.mensuelle() { Some(plafond_de_la_sante(ctx, eng, v)?) } else { None },
        plafond_des_conges: plafond_conges_spectacles(ctx, spec.as_ref(), &sal)?,
        plafonnement,
        deja_dans_le_mois: if nat.mensuelle() { DejaDansLeMois::RIEN } else { deja_dans_le_mois(eng, &sal, v)? },
        prevoyance_d_avant: prevoyance_de_l_annee(ctx, eng, &sal, v, &garanties_collectives(&bar)),
        retraite_d_avant: match ::calcul::assiettes::retraite_sur_l_annee(&bar) {
            true => {
                Some(annee_de_la_retraite(ctx, eng, &sal, bar.plafond_securite_sociale.annuel(), v)?)
            }
            false => None,
        },
        deduction,
        apprenti: match exoneration {
            Some(exoneration) => Some(Apprenti { exoneration, moins_de_onze: !ctx.effectif()?.doit_la_taxe_d_un_apprenti(fin_periode.annee())? }),
            None => None,
        },
        heures_en_plus: crate::heures_en_plus::de_la_paie(ctx, &lb, ::calcul::entrees::brut(&remuneration), || crate::conges::exonere_des_mois_anterieurs(ctx, v, mois_paye))?,
        // CGI 81 bis : la meme limite annuelle pour un apprenti et pour un stagiaire (`apprentissage::reste_non_imposable`).
        reste_non_imposable: (exoneration.is_some() || nat.stage()).then(|| crate::apprentissage::reste_non_imposable(ctx, mois_paye, || crate::conges::non_imposable_des_mois_anterieurs(ctx, v, mois_paye))),
    };
    let c = ::calcul::calculer(&entrees)?;
    let retraite_d_avant = entrees.retraite_d_avant;

    let tp = plafond_temps_partiel(&ctx.entreprise, eng, &sal)?;
    let mut paie = Paie::nouveau(eng.clone(), sal, spec, c.brut, c.base_csg, c.plafond, plafond_urssaf, c.part_abattue_csg, smic, c.heures, tp);
    let p = paie.ecrire();
    p.heures_absence = c.heures_absence;
    p.lignes = c.lignes;
    p.total_pat = c.total_pat;
    p.total_sal = c.total_sal;
    p.net_a_payer = c.net_a_payer;
    p.net_social = c.net_social;
    p.net_imposable = c.net_imposable;
    p.cout_employeur = c.cout_employeur;
    p.bases = c.bases;
    p.reduction_generale = c.reduction_generale;
    p.deduction_forfaitaire = c.deduction_forfaitaire;
    p.avertissements.extend(c.avis_de_la_deduction);
    p.avertissements.extend(c.avis_des_heures);
    p.salaire_de_base = c.salaire_de_base;
    p.salaire_retabli = c.salaire_retabli;
    p.assiette_chomage = c.assiette_chomage;
    p.prevoyance_reintegree = c.prevoyance_reintegree;
    p.heures_travaillees = c.heures_travaillees;
    p.heures_de_la_reduction = c.heures_de_la_reduction;
    p.remuneration = lb;
    // L'annee de part et d'autre de la periode, quand elle se regularise, ou celle de la retraite d'un intermittent : la
    // bascule de la CET s'en juge (`AnneeDeLaPeriode`).
    // La CET d'un intermittent est sur l'annee de sa retraite (7.5 ter), qu'il se regularise ou non pour le plafond de la
    // Securite sociale : c'est elle que son avis juge ; celle d'un salarie au mois, sur sa regularisation. Un cadre
    // intermittent, qui cotise sur ses tranches journalieres, n'a pas d'annee de la CET.
    let annee = match (retraite_d_avant, plafonnement) {
        (Some(avant), _) => {
            let mut apres = avant;
            ajouter_a_la_retraite_de_l_annee(&mut apres, &paie)?;
            Some(AnneeDeLaPeriode { avant, apres })
        }
        (None, droit::plafond::Plafonnement::Regularise(avant)) if nat.mensuelle() => {
            let mut apres = avant;
            ajouter_a_l_annee(&mut apres, &paie)?;
            Some(AnneeDeLaPeriode { avant, apres })
        }
        (None, _) => None,
    };
    Ok((paie, annee))
}

/// CE QUE LE CALCUL LIT DE CHAQUE LIGNE `lb` de la paie de `eng` (`Remuneration`) : son montant, ses heures, et ce que sa
/// rubrique en fait. La nature d'une ligne hors assiette dit si elle est un revenu ; une nature qui ne le dit pas refuse
/// (`Rubrique::hors_assiette`).
fn remunerations(ctx: &Contexte, eng: &Engagement, lb: &[LigneBrut], contribution: &droit::forme_bareme::ContributionDeRupture) -> R<Vec<Remuneration>> {
    let catalogues = ctx.lu.catalogues()?;
    let rupture_qui_contribue = eng.motif_rupture.is_some_and(|m| contribution.motifs.contains(&m));
    eng.lignes
        .iter()
        .zip(lb)
        .map(|(l, b)| {
            let r = catalogues.rubrique(&b.code, &ctx.lue_au)?;
            Ok(Remuneration {
                montant: b.montant,
                heures_annexes: b.heures_annexes,
                au_cachet: b.unite == droit::catalogue::Unite::Cachet,
                soumis: b.soumis,
                imposable: b.imposable,
                aux_conges_spectacles: match r.part_perdue_aux_conges {
                    // L'assiette garde cette part du salaire perdu : la ligne n'en retire que le reste.
                    Some(part) => b.montant - (b.montant * part).au_centime(),
                    None if b.conges_spectacles => b.montant,
                    None => Montant::ZERO,
                },
                salaire_de_base: b.salaire_de_base,
                retabli: b.retabli,
                prime_declaree: b.dsn_bloc52.is_some(),
                en_nature: r.nature == droit::catalogue::NatureDeRubrique::AvantageNature,
                revenu_hors_du_brut: !b.soumis && r.hors_assiette()? == HorsAssiette::Revenu,
                revenu_de_remplacement: crate::activite_partielle::INDEMNITE.nomme(&b.code),
                gratification: droit::catalogue::RubriqueDuMois::dans_la_franchise(&b.code),
                ij_subrogees: match droit::catalogue::RubriqueDuMois::IjssNettes.nomme(&b.code) {
                    true => Some(l.assiette_pas().ok_or_else(|| socle::fichiers::absent("assiette_pas"))?),
                    false => None,
                },
                csg_sans_abattement: droit::catalogue::RubriqueDuMois::csg_sans_abattement(&b.code)?,
                contribution_de_rupture: rupture_qui_contribue && !b.soumis && b.dsn_bloc52.is_some_and(droit::type_de_prime::TypeDePrime::de_la_rupture_ou_de_la_retraite),
            })
        })
        .collect()
}

/// Ce que paient les lignes `lignes` dont la CSG se prend sans abattement (`RubriqueDuMois::csg_sans_abattement`), celles que
/// `garde` retient.
pub(crate) fn sans_abattement(lignes: &[LigneBrut], garde: impl Fn(&LigneBrut) -> bool) -> R<Montant> {
    let mut somme = Montant::ZERO;
    for l in lignes.iter().filter(|l| garde(l)) {
        if droit::catalogue::RubriqueDuMois::csg_sans_abattement(&l.code)? {
            somme += l.montant;
        }
    }
    Ok(somme)
}

/// CE QUE LES CONTRATS D'INTERMITTENT PRECEDENTS DU MEME MOIS DU SALARIE DE `eng` ONT COTISE dans chaque tranche du plafond
/// journalier (`VariablesDUnePaie::du_mois`, dans l'ordre de la saisie). Une paie sans tranche journaliere est celle d'un
/// contrat au mois : elle n'en consomme pas ; un non-cadre n'a cotise que dans sa tranche 1.
fn deja_dans_le_mois(eng: &Engagement, sal: &SalarieDuContrat, v: &VariablesDUnePaie) -> R<DejaDansLeMois> {
    let mut d = DejaDansLeMois::RIEN;
    for p in v.du_mois().iter().filter(|p| p.salarie.id == sal.id || p.engagement.salarie == eng.salarie) {
        let base = |a: Assiette| p.bases.get(&a).map(|b| b.en_euros(a)).transpose();
        let Some(t1) = base(Assiette::T1Journaliere)? else { continue };
        d.t1 += t1;
        d.t1_et_t2 += t1 + base(Assiette::T2Journaliere)?.into_iter().sum::<Montant>();
        d.apec += match base(Assiette::Apec)? {
            Some(a) => a,
            None => t1,
        };
        d.t1_et_tranche_b += t1 + base(Assiette::T2PrevoyanceJournaliere)?.into_iter().sum::<Montant>();
    }
    Ok(d)
}

/// La gratification d'un stagiaire dans la franchise, en argent ou en nature, des lignes `lb` (`RubriqueDuMois::dans_la_franchise`) ;
/// `None` : aucune n'en est une.
fn gratification_exoneree(lb: &[LigneBrut]) -> Option<Montant> {
    lb.iter().filter(|l| droit::catalogue::RubriqueDuMois::dans_la_franchise(&l.code)).map(|l| l.montant).reduce(|a, b| a + b)
}

/// L'ANNEE DE PART ET D'AUTRE D'UNE PERIODE (`calculer_periode`), quand elle se regularise ou que sa retraite se compte
/// sur le plafond de l'annee : ce qui la precede (`avant`), l'annee jusqu'a elle comprise (`apres`). La paie du mois en
/// tire la bascule de la CET (`droit::plafond::BasculeDeLaCet::entre`) : entre l'annee avant sa premiere periode et
/// l'annee apres sa derniere.
pub(crate) struct AnneeDeLaPeriode {
    avant: droit::plafond::AnneeAnterieure,
    apres: droit::plafond::AnneeAnterieure,
}

/// L'avis de la bascule de la CET de la paie du mois `p` (`avis_de_la_bascule`), entre l'annee avant sa premiere
/// periode qui se regularise et l'annee apres sa derniere : aucun quand le critere ne change pas sur le mois (deux
/// bascules d'un mois decoupe qui s'annulent), ni quand la paie ne porte pas de ligne de la CET.
fn avis_du_mois(ctx: &Contexte, p: &Paie, annees: &[AnneeDeLaPeriode]) -> R<Option<Avis>> {
    let (Some(premiere), Some(derniere)) = (annees.first(), annees.last()) else { return Ok(None) };
    let Some(bascule) = droit::plafond::BasculeDeLaCet::entre(&premiere.avant, &derniere.apres) else { return Ok(None) };
    let Some(cet) = p.lignes.iter().find(|l| l.est(&droit::forme_bareme::CET)) else { return Ok(None) };
    // Le texte de la ligne que la paie porte, dans la pile qui l'a calculee.
    let pile = pile_de_la_paie(ctx, p)?;
    let source = pile.rubriques_bulletin.iter().find(|r| r.id == droit::forme_bareme::CET).and_then(|r| r.fondement());
    let source = source.ok_or_else(|| socle::echec::livree(&droit::contexte::BAREME, "rubriques_bulletin.cet"))?;
    Ok(Some(avis_de_la_bascule(bascule, cet, &source)))
}

/// L'AVIS DE LA PAIE OU LA CONTRIBUTION D'EQUILIBRE TECHNIQUE DE L'ANNEE BASCULE (`droit::plafond::BasculeDeLaCet`), avec
/// ce que sa ligne `cet` en tire ce mois : toute celle de l'annee quand elle devient due, sa restitution quand elle se rend.
/// La phrase dit ce que la paie porte, pas comment la bascule se juge : celle-ci vit dans `droit::plafond`.
fn avis_de_la_bascule(bascule: droit::plafond::BasculeDeLaCet, cet: &LigneCotisation, source: &droit::source::Fondement) -> Avis {
    let euros = socle::texte::euros;
    let (salariale, patronale) = (cet.montant_sal.abs(), cet.montant_pat.abs());
    let phrase = match bascule {
        droit::plafond::BasculeDeLaCet::Due => dit!("La contribution d'équilibre technique de l'année est due sur cette paie : {}.", euros(salariale + patronale)),
        droit::plafond::BasculeDeLaCet::Rendue => dit!("La contribution d'équilibre technique de l'année n'est plus due, cette paie la rembourse : {}.", euros(salariale + patronale)),
    };
    Avis::info(phrase, source).en_detail(detail!("La part du salarié est de {}, celle de la compagnie de {}.", euros(salariale), euros(patronale)))
}

/// Le plafond de securite sociale d'un engagement (`plafond::plafond_de_la_periode`, `plafond::pour_paie`) : celui que le bas du bulletin imprime, et
/// celui sur lequel s'assoient la vieillesse plafonnee, le FNAL et le chomage d'un intermittent (`calculer`, 7.6).
/// `sal` : la fiche du salarie telle que la paie la lit (`emploi_de`), pour son statut : l'arrete du 24/01/1975 ne
/// vise que les artistes ; un technicien, comme un artiste engage cinq jours ou plus, a le prorata calendaire de la part
/// du contrat que couvre la periode de paie (CSS R. 242-2, I, al. 3 ; BOSS, assiette generale, § 700, 740 et 1090,
/// `atelier/reference/sources/boss/`). Textes :
/// atelier/reference/sources/plafond-intermittents/LISEZ-MOI.md.
pub(crate) fn plafond_de_l_engagement(ctx: &Contexte, e: &Engagement, sal: &ChampsSalarie) -> R<Montant> {
    let nat = e.nat()?;
    // Le plafond d'un salarie au mois ne depend pas de son statut.
    if nat.mensuelle() {
        let tp = match plafond_temps_partiel(&ctx.entreprise, e, sal)? {
            PlafondTempsPartiel::Proratise => Some(duree_du_temps_partiel(ctx, e)?),
            _ => None,
        };
        // Les jours d'absence que l'employeur ne remunere pas reduisent le plafond (CSS R. 242-2, I, al. 4 ; BOSS § 820-920) :
        // ceux que la deduction du mois a dits (`conges::lignes_du_mois`).
        let sans_remuneration = e.sans_remuneration.as_ref().ok_or_else(|| socle::fichiers::absent("sans_remuneration"))?;
        return plafond_de_la_periode(&e.periode_payee()?, sans_remuneration, tp, &pss_du_contexte(ctx));
    }
    // Le plafond d'un intermittent depend de son statut (artiste : arrete du 24/01/1975, art. 3 ; technicien : R. 242-2
    // CSS).
    let artiste = statut_de(sal)? == Statut::Artiste;
    let ep = EngagementPlafond {
        artiste,
        periode: e.periode_payee()?,
        // Un contrat paye a l'engagement a son terme (`Engagement::contrat` : sans fin seulement pour un permanent ouvert).
        contrat: e.contrat().fermee().ok_or_else(|| crate::carte::manque(crate::saisie::Champ::Fin))?,
        dates_travail: e.dates_travail.clone(),
        jours: e.jours,
    };
    pour_paie(&ep, &pss_du_contexte(ctx))
}

/// COMMENT LE PLAFOND DE LA PAIE DE `eng` TIENT COMPTE DE L'ANNEE (`droit::plafond::Plafonnement`) : une paie qui se
/// regularise (`droit::plafond::se_regularise` : toute paie qui n'est pas celle d'un artiste) lit ce qui la precede dans
/// l'annee civile chez la compagnie : les paies de son salarie des mois d'avant (`conges::plafonds_des_mois_anterieurs`),
/// puis celles des contrats precedents du meme mois (`VariablesDUnePaie::du_mois`), « a chaque echeance de paie » (BOSS, assiette
/// generale, § 1230), tous contrats confondus ; les contrats d'un mois se suivent dans l'ordre de la saisie (le total
/// du mois n'en depend pas).
fn plafonnement(ctx: &Contexte, eng: &Engagement, sal: &SalarieDuContrat, v: &VariablesDUnePaie) -> R<droit::plafond::Plafonnement> {
    if !droit::plafond::se_regularise(statut_de(sal)? == Statut::Artiste) {
        return Ok(droit::plafond::Plafonnement::ParPaie);
    }
    let mois = eng.periode_payee()?.fin().mois_civil();
    let mut annee = crate::conges::plafonds_des_mois_anterieurs(ctx, v, mois)?;
    for p in v.du_mois().iter().filter(|p| p.salarie.id == sal.id || p.engagement.salarie == eng.salarie) {
        ajouter_a_l_annee(&mut annee, p)?;
    }
    Ok(droit::plafond::Plafonnement::Regularise(annee))
}

/// LA PAIE `p`, D'AVANT DANS L'ANNEE, AJOUTEE A CE QUI PRECEDE UNE PAIE (`droit::plafond::AnneeAnterieure`) quand elle se
/// regularise (`droit::plafond::se_regularise`) : les remunerations qu'elle compte, son plafond et les assiettes
/// plafonnees qu'elle a ecrites, dans celles qu'elle porte (`droit::plafond::PorteesParLaPaie`) ; une paie decoupee,
/// periode par periode (chacune sa fiche et sa nature). Une paie d'artiste n'y entre pas.
///
/// Une paie au mois porte toutes les assiettes regularisees, sur son brut (la deduction forfaitaire specifique refuse un
/// contrat au mois : `dfs_applicable`) : sa tranche 1 (`t1_mensuelle`), ses tranches au-dela et sa part abattue de la CSG.
/// Une paie de technicien intermittent ne porte que la tranche 1 de la securite sociale, sur sa base de calcul des
/// cotisations (`brut_plafonne` ; sous deduction forfaitaire specifique, le brut abattu et `brut_plafonne_dfs`, ceux que
/// la DSN declare en base 02 : `dsn::cle_abattue`), et sa part abattue de la CSG, sur son brut. Une paie ecrite se relit
/// avec ce qu'elle a applique, quel qu'il soit, et la paie suivante rattrape l'ecart (§ 1230). La paie d'un apprenti n'y compte,
/// pour la CSG, que son brut soumis a la CSG (`apprentissage::brut_de_la_csg`).
pub(crate) fn ajouter_a_l_annee(annee: &mut droit::plafond::AnneeAnterieure, p: &Paie) -> R<()> {
    // LES RAPPELS DE SALAIRE VERSES AVEC LA PAIE, d'un mois de la meme annee, entrent dans la masse au mois de leur
    // versement : « L'employeur fait masse, à chaque échéance de cotisations, des sommes dues au titre des périodes de
    // travail comprises entre cette échéance et le premier jour de l'année » et « La différence éventuelle […] fait l'objet
    // d'un versement complémentaire » (CSS R. 242-2, II, `atelier/reference/sources/legi-entrepot/articles.jsonl.gz`, cle
    // `securite-sociale` `R242-2`) : les mois d'entre le mois rappele et le versement ne se rouvrent pas, l'echeance
    // suivante rattrape. Chacun pour sa difference (`rappel::RappelCotise::en_paie`), qui n'ouvre aucun plafond. Un
    // rappel d'une annee close n'entre pas dans la masse de celle-ci.
    for r in p.rappels.iter().filter(|r| r.mois_rappele.annee() == p.engagement.mois.annee()) {
        ajouter_a_l_annee(annee, &r.en_paie(p))?;
    }
    if !p.periodes.is_empty() {
        for part in &p.periodes {
            ajouter_a_l_annee(annee, part)?;
        }
        return Ok(());
    }
    if !droit::plafond::se_regularise(statut_de(&p.salarie)? == Statut::Artiste) {
        return Ok(());
    }
    let lue = |a: Assiette| assiette_de_l_annee(p, a, "la régularisation du plafond sur l'année lit");
    if p.engagement.nat()?.mensuelle() {
        let appliquees = droit::plafond::Regularisees {
            t1: lue(Assiette::T1Mensuelle)?,
            t2: lue(Assiette::T2Mensuelle)?,
            t2_conventionnelle: lue(Assiette::T2Conventionnelle)?,
            t1_t2: lue(Assiette::T1T2Mensuelle)?,
            cet: lue(Assiette::CetMensuelle)?,
            abattue_csg: p.part_abattue_csg,
        };
        // La base de calcul des cotisations que la paie porte (`Paie::base_des_cotisations`) ; le brut, que compte la part
        // abattue de la CSG.
        let remunerations = droit::plafond::RemunerationsRegularisees { cotisations: p.base_des_cotisations()?, brut: crate::apprentissage::brut_de_la_csg(p)? };
        annee.ajouter(droit::plafond::PorteesParLaPaie::Toutes, remunerations, p.plafond_urssaf, appliquees);
        return Ok(());
    }
    let (cotisations, t1) = if p.deduction_forfaitaire.is_some() {
        (lue(Assiette::BrutDfs)?, lue(Assiette::BrutPlafonneDfs)?)
    } else {
        (p.base_des_cotisations()?, lue(Assiette::BrutPlafonne)?)
    };
    let appliquees = droit::plafond::Regularisees { t1, abattue_csg: p.part_abattue_csg, ..droit::plafond::Regularisees::ZERO };
    let remunerations = droit::plafond::RemunerationsRegularisees { cotisations, brut: crate::apprentissage::brut_de_la_csg(p)? };
    annee.ajouter(droit::plafond::PorteesParLaPaie::SecuriteSociale, remunerations, p.plafond_urssaf, appliquees);
    Ok(())
}

/// CE QUI PRECEDE LA PAIE DE `eng` DANS L'ANNEE POUR LA LIMITE DE LA PREVOYANCE, pour ses garanties collectives
/// `garanties` : les paies validees de son salarie des mois d'avant (`conges::prevoyance_des_mois_anterieurs`), puis
/// celles des contrats precedents du meme mois (`VariablesDUnePaie::du_mois`), dans l'ordre de la saisie, comme
/// `plafonnement`, chacune pour ce qu'elle a ecrit (`annee::EcritALaLimite`).
fn prevoyance_de_l_annee(
    ctx: &Contexte, eng: &Engagement, sal: &SalarieDuContrat, v: &VariablesDUnePaie, garanties: &[droit::forme_bareme::IdDeCotisation],
) -> R<droit::plafond::CumulDeLaPrevoyance> {
    let mois = eng.periode_payee()?.fin().mois_civil();
    let mut cumul = crate::conges::prevoyance_des_mois_anterieurs(ctx, v, mois, garanties)?;
    for p in v.du_mois().iter().filter(|p| p.salarie.id == sal.id || p.engagement.salarie == eng.salarie) {
        cumul.joindre(&crate::annee::EcritALaLimite::de_la_paie(p)?.dans_le_cumul(garanties));
    }
    Ok(cumul)
}

/// L'assiette `a` qu'une paie d'avant dans l'annee a ecrite, que `lue_par` lit ; une paie qui ne la dit pas refuse.
fn assiette_de_l_annee(p: &Paie, a: Assiette, lue_par: &str) -> R<Montant> {
    let periode = p.engagement.periode_payee()?;
    let b = p.bases.get(&a).ok_or_else(|| {
        socle::refus!(
            socle::du_logiciel!("{} : sa paie du {} au {} ne dit pas son assiette « {} », que {}."),
            p.engagement.qui(),
            periode.debut().jj_mm_aaaa(),
            periode.fin().jj_mm_aaaa(),
            a.nom(),
            lue_par
        )
    })?;
    b.en_euros(a)
}

/// CE QUI PRECEDE LA PAIE D'INTERMITTENT DE `eng` DANS L'ANNEE, POUR SA RETRAITE COMPLEMENTAIRE, sous le plafond annuel
/// `plafond_annuel` : les paies d'intermittent de son salarie des mois d'avant (`conges::retraite_des_mois_anterieurs`),
/// puis celles des contrats precedents du meme mois (`VariablesDUnePaie::du_mois`), dans l'ordre de la saisie, comme `plafonnement`.
fn annee_de_la_retraite(
    ctx: &Contexte, eng: &Engagement, sal: &SalarieDuContrat, plafond_annuel: Montant, v: &VariablesDUnePaie,
) -> R<droit::plafond::AnneeAnterieure> {
    let mois = eng.periode_payee()?.fin().mois_civil();
    let mut annee = crate::conges::retraite_des_mois_anterieurs(ctx, v, mois, plafond_annuel)?;
    for p in v.du_mois().iter().filter(|p| p.salarie.id == sal.id || p.engagement.salarie == eng.salarie) {
        ajouter_a_la_retraite_de_l_annee(&mut annee, p)?;
    }
    Ok(annee)
}

/// LA PAIE `p`, D'AVANT DANS L'ANNEE, AJOUTEE A L'ANNEE DE LA RETRAITE COMPLEMENTAIRE D'UN INTERMITTENT
/// (`droit::plafond::tranches_sous_le_plafond_annuel`) : la remuneration que la retraite compte
/// (`remuneration_de_la_retraite`), sans plafond (celui de l'annee est deja pose), et les tranches qu'elle a appliquees
/// telles qu'elle les a ecrites (7.5 ter : `t1_annuelle`, `t2_annuelle`, `cet_annuelle` ; la tranche 1 + 2 est leur somme,
/// et ni la prevoyance ni la CSG n'y ont de tranche). Une paie decoupee, periode par periode. Une paie qui ne cotise pas
/// sur l'annee (un cadre intermittent, sur ses tranches journalieres ; une paie au mois, sur ses tranches du mois) n'y
/// entre pas.
pub(crate) fn ajouter_a_la_retraite_de_l_annee(annee: &mut droit::plafond::AnneeAnterieure, p: &Paie) -> R<()> {
    // LES RAPPELS DE SALAIRE VERSES AVEC LA PAIE, d'un mois de la meme annee, comme dans la masse du plafond
    // (`ajouter_a_l_annee`) : « les remunerations versees dans l'annee » (circulaire Agirc-Arrco 2018-09-DC, annexe A,
    // art. 1), chacun pour sa difference et les tranches qu'il a ajoutees (`rappel::RappelCotise::en_paie`).
    for r in p.rappels.iter().filter(|r| r.mois_rappele.annee() == p.engagement.mois.annee()) {
        ajouter_a_la_retraite_de_l_annee(annee, &r.en_paie(p))?;
    }
    if !p.periodes.is_empty() {
        for part in &p.periodes {
            ajouter_a_la_retraite_de_l_annee(annee, part)?;
        }
        return Ok(());
    }
    let Some((t1, t2, cet)) = tranches_de_l_annee_appliquees(p)? else { return Ok(()) };
    let appliquees = droit::plafond::Regularisees {
        t1,
        t2,
        t2_conventionnelle: Montant::ZERO,
        t1_t2: t1 + t2,
        cet,
        abattue_csg: Montant::ZERO,
    };
    let abattu = p.bases.get(&Assiette::BrutDfs).map(|b| b.en_euros(Assiette::BrutDfs)).transpose()?;
    let remuneration = remuneration_de_la_retraite(p.base_des_cotisations()?, abattu, p.deduction_forfaitaire.as_ref())?;
    let remunerations = droit::plafond::RemunerationsRegularisees::la_meme(remuneration);
    annee.ajouter(droit::plafond::PorteesParLaPaie::Toutes, remunerations, Montant::ZERO, appliquees);
    Ok(())
}

/// LES TRANCHES DE L'ANNEE QU'UNE PAIE D'INTERMITTENT `p` A APPLIQUEES a sa retraite complementaire (tranche 1, tranche 2,
/// CET) : celles qu'elle a ecrites (7.5 ter : `t1_annuelle`, `t2_annuelle`, `cet_annuelle`). Seule une paie qui cotise
/// sur l'annee les ecrit (`retraite_sur_l_annee`, 7.5 ter) ; `None` : elle n'y cotise pas.
fn tranches_de_l_annee_appliquees(p: &Paie) -> R<Option<(Montant, Montant, Montant)>> {
    const LUE_PAR: &str = "la retraite complémentaire de l'année d'un intermittent lit (Audiens, Paramètres : les plafonds annuels)";
    if !p.bases.contains_key(&Assiette::T1Annuelle) {
        return Ok(None);
    }
    let lue = |a: Assiette| assiette_de_l_annee(p, a, LUE_PAR);
    Ok(Some((lue(Assiette::T1Annuelle)?, lue(Assiette::T2Annuelle)?, lue(Assiette::CetAnnuelle)?)))
}

/// UN NET A PAYER NEGATIF S'AVERTIT, rien ne le refuse (Leandre, 21/11/2026) : la carte dit ce qui s'est retire du brut,
/// comme `calculer` compose le net (7.10) : les cotisations salariales, les avantages recus en nature, et les lignes hors
/// assiette qui retiennent (un acompte retenu).
pub(crate) fn net_negatif(ctx: &Contexte, p: &Paie) -> R<Option<Avis>> {
    if p.net_a_payer >= Montant::ZERO {
        return Ok(None);
    }
    let mut retires = vec![format!("les cotisations salariales ({})", euros(p.total_sal))];
    let mut en_nature = Montant::ZERO;
    for l in &p.remuneration {
        if ctx.lu.catalogues()?.rubrique(&l.code, &ctx.lue_au)?.nature == droit::catalogue::NatureDeRubrique::AvantageNature {
            en_nature += l.montant;
        }
    }
    if en_nature > Montant::ZERO {
        retires.push(format!("les avantages reçus en nature ({})", euros(en_nature)));
    }
    for l in p.remuneration.iter().filter(|l| !l.soumis && l.montant < Montant::ZERO) {
        retires.push(format!("{} ({})", l.designation(), euros(l.montant.abs())));
    }
    Ok(Some(
        Avis::avertir(dit!("Le net à payer est négatif : {}.", euros(p.net_a_payer)), &textes()?.cotisation_precomptee)
            .en_detail(detail!("Du brut ({}) se retirent {}.", euros(p.brut), retires.join(", "))),
    ))
}

/// Le plafond sur lequel se pose le forfait de sante d'un salarie au mois (`pss_periode`, la rubrique `mutuelle` et la
/// base 18 du bloc 79) : celui de la periode de paie, reduit au prorata des jours quand le contrat ne la couvre pas
/// (`plafond::plafond_de_la_periode`), mais SANS la correction du temps partiel.
///
/// LES TEXTES. Les accords de sante fixent une cotisation « au titre de la couverture du seul salarie » en pourcentage
/// du « plafond mensuel de la securite sociale » (IDCC 1285, accord du 30/01/2026, art. 6 ; IDCC 3090, accord du
/// 19/07/2024, art. 13 : `atelier/reference/sources/kali-1285-accord-frais-de-sante-20260130-20261011.md`,
/// `kali-3090-accord-sante-permanents-20240719-20261011.md`) : c'est la valeur mensuelle que l'arrete fixe chaque annee
/// (CSS L. 241-3, D. 242-17, D. 242-18). La correction du temps partiel est autre chose : R. 242-2, I, dernier alinea,
/// corrige « le plafond » retenu pour le calcul des cotisations plafonnees du salarie, a la duree de son contrat ; un
/// forfait n'est pas plafonne. Et les memes accords, apres CSS R. 242-1-6, 2°, c, ouvrent une dispense aux « salaries a
/// temps partiel [...] dont l'adhesion au systeme de garanties les conduirait a s'acquitter d'une cotisation au moins
/// egale a 10 % de leur remuneration brute » : la cotisation d'un temps partiel ne baisse donc pas avec son temps de
/// travail. Pour un contrat qui ne couvre pas le mois, aucun de ces textes ne tranche : la compagnie dit ce que son
/// organisme demande (`fiche::MutuelleDUnMoisCommence`), les jours du contrat ou le mois entier, une fois par mois, meme
/// quand deux contrats s'y suivent ; tant qu'elle ne le dit pas, les jours (INFERENCE), et la paie le signale
/// (`mutuelle_d_un_mois_commence`). La prevoyance, elle, porte sur des tranches : « la tranche 1 porte sur la remuneration egale
/// au plafond de la securite sociale vise a l'article L. 241-3 » (IDCC 1285, titre XII, `kali-1285-titres-ii-iii-x-xi-
/// xii-20260923.md`, l. 73), le plafond que R. 242-2 corrige ; elle suit le plafond corrige, comme la retraite
/// complementaire (`plafond_de_l_engagement`). Textes : `atelier/reference/sources/plafond-temps-partiel/LISEZ-MOI.md`.
pub(crate) fn plafond_de_la_sante(ctx: &Contexte, e: &Engagement, v: &VariablesDUnePaie) -> R<Montant> {
    let des_jours = |p: &Periode| plafond_de_la_periode(p, &droit::plafond::JoursSansRemuneration::aucun(), None, &pss_du_contexte(ctx));
    let payee = e.periode_payee()?;
    if mois_commence(ctx, e)? != Some(droit::fiche::MutuelleDUnMoisCommence::MoisEntier) {
        return des_jours(&payee);
    }
    // Ce qu'un contrat precedent du meme mois a deja compte du mois entier : un stage, ou une dispense, n'en paie rien.
    let mut deja = Montant::ZERO;
    let avec_mutuelle = |p: &&Paie| p.lignes.iter().any(|l| l.est(&droit::forme_bareme::MUTUELLE));
    for p in v.du_mois().iter().filter(avec_mutuelle).filter(|p| p.engagement.salarie == e.salarie && p.engagement.contrat().debut() != e.contrat().debut()) {
        deja += p.bases.get(&Assiette::PssPeriode).map(|b| b.en_euros(Assiette::PssPeriode)).transpose()?.into_iter().sum::<Montant>();
    }
    let reste = (des_jours(&Periode::du_mois(e.mois))? - deja).max(Montant::ZERO);
    let jours = |p: &Periode| socle::grandeurs::Jours::de_dates(socle::compte::Compte::de(p.jours()));
    Ok(reste.prorata(jours(&payee), jours(&e.contrat_du_mois()?)).au_centime())
}

/// Ce que la fiche Employeur dit de la mutuelle d'un mois commence, pour l'engagement `e` au mois ; `None` : rien.
fn mois_commence(ctx: &Contexte, e: &Engagement) -> R<Option<droit::fiche::MutuelleDUnMoisCommence>> {
    let nat = e.nat()?;
    Ok(nat.au_mois().and_then(|m| ctx.entreprise.permanent.ouvrir(&m).sante_permanents.dite().and_then(|s| s.mois_commence.dite().copied())))
}

/// LA MUTUELLE DE LA PAIE `p`, COMPTEE AUX JOURS SANS QUE LA COMPAGNIE L'AIT DIT, quand son contrat ne couvre pas le mois
/// (`plafond_de_la_sante`) ; `None` : elle l'a dit, le mois est entier, ou la paie n'a pas de mutuelle.
pub(crate) fn mutuelle_d_un_mois_commence(ctx: &Contexte, p: &Paie) -> R<Option<Avis>> {
    let eng = &p.engagement;
    if !p.lignes.iter().any(|l| l.est(&droit::forme_bareme::MUTUELLE)) || mois_commence(ctx, eng)?.is_some() {
        return Ok(None);
    }
    let (sien, mois) = (eng.contrat_du_mois()?.jours().count(), Periode::du_mois(eng.mois).jours().count());
    if sien >= mois {
        return Ok(None);
    }
    Ok(Some(
        Avis::avertir(dit!("La mutuelle est comptée sur {} jours de contrat, pas sur le mois entier.", sien), &textes()?.plafond_d_un_mois_commence)
            .en_detail(detail!("Son prix est un pourcentage du plafond, que ce texte réduit aux jours du contrat. Votre organisme demande peut-être le mois entier : dites-le dans la fiche Employeur, « Santé des permanents », « Un mois commencé ».")),
    ))
}

/// LE PLAFOND DE L'ANNEE COMPTE DEPUIS LE PREMIER MOIS PAYE ICI (`conges::plafonds_des_mois_anterieurs`), dit sur la paie
/// `p` qui se regularise quand l'annee a commence dans un ancien logiciel et que son salaire, ou celui d'un mois repris,
/// depasse un plafond : c'est la seulement que la regularisation change quelque chose.
pub(crate) fn plafond_compte_depuis_l_arrivee(ctx: &Contexte, p: &Paie, v: &VariablesDUnePaie) -> R<Option<Avis>> {
    if !droit::plafond::se_regularise(statut_de(&p.salarie)? == Statut::Artiste) {
        return Ok(None);
    }
    let mois = p.engagement.mois;
    let mensuel = plafond_de_la_periode(&Periode::du_mois(mois), &droit::plafond::JoursSansRemuneration::aucun(), None, &pss_du_contexte(ctx))?;
    let (mut premier, mut repris, mut au_dela) = (mois, false, p.base_des_cotisations()? > p.plafond_urssaf);
    for m in mois.annee().les_mois().into_iter().filter(|m| *m < mois) {
        if !v.masse_du_plafond(m)?.is_empty() {
            premier = premier.min(m);
        }
        for x in v.versees_dans_l_annee(m)? {
            if let crate::annee::VerseeDansLAnnee::Reprise(r) = x {
                repris = true;
                au_dela |= r.paie.brut.is_some_and(|b| b > mensuel);
            }
        }
    }
    if !(repris && au_dela) {
        return Ok(None);
    }
    Ok(Some(
        Avis::avertir(dit!("Le plafond de l'année est compté depuis {}, son premier mois payé ici.", premier.nom(socle::mois::Graphie::Accentuee)), &textes()?.plafond_sur_l_annee)
            .en_detail(detail!("Les pièces de votre ancien logiciel ne disent pas les plafonds qu'il a appliqués : ses mois n'entrent pas dans le rattrapage de l'année.")),
    ))
}

/// Le plafond d'un salarie a temps partiel, et ce que S21.G00.40.084 en declare.
///
/// LA PRORATISATION EST LA REGLE, Y RENONCER EST LE CHOIX.
/// - CSS L. 242-8 : pour un salarie a temps partiel (L. 3123-1 C. trav.), « il est opere un abattement d'assiette »
///   destine a compenser l'ecart avec un temps complet -- un imperatif ; R. 242-2, I, dernier alinea, en donne la
///   mesure (`plafond::plafond_de_la_periode`) ;
/// - fiche net-entreprises 3369 (03/04/2026) : « Par defaut, le salarie a temps partiel cotise uniquement a hauteur de
///   la quotite de travail de son contrat. L'employeur peut choisir de ne pas proratiser le plafond de Securite sociale
///   pour tous les salaries a temps partiel de son etablissement » ; BOSS, assiette generale, § 760 : « Le salarie a
///   temps partiel et l'employeur ont la possibilite de renoncer a cet ajustement » ;
/// - L. 242-10, 1° : L. 242-8 « n'est pas applicable » aux salaries dont l'emploi donne lieu a des taux, assiettes ou
///   montants specifiques ; BOSS § 1090 : ils « ne sont pas eligibles a la reduction du plafond », et « sont notamment
///   vises les artistes du spectacle ».
/// Textes : `atelier/reference/sources/plafond-temps-partiel/LISEZ-MOI.md`.
///
/// Sa forme ecrite dans une paie (`paie_ecrite::FormeDePaie::plafond_temps_partiel`) : `non_concerne`, `proratise`,
/// `entier`, `exclu` ; une autre valeur rend la paie illisible.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlafondTempsPartiel {
    /// Un intermittent (contrat d'usage, sans duree du travail : 40.014 = 99), ou un temps plein : la question ne se
    /// pose pas, le plafond n'est pas corrige a la quotite, et 40.084 ne s'ecrit pas (norme 2027.1.2 : conditionnelle).
    NonConcerne,
    /// Temps partiel : le plafond se corrige a la duree du contrat (la regle).
    Proratise,
    /// Temps partiel, et l'etablissement a renonce a la proratisation (la fiche Employeur le dit) : le plafond entier.
    Entier,
    /// Temps partiel d'un artiste du spectacle : exclu de la proratisation (L. 242-10, 1° ; BOSS § 1090), le plafond
    /// entier quel que soit le choix de l'etablissement.
    Exclu,
}

/// Le plafond du salarie `sal` (sa fiche telle que la paie la lit, pour son statut) a temps partiel de l'engagement `e`,
/// d'apres la fiche Employeur `ent` (`plafond_temps_partiel`). Le temps partiel est celui que la DSN declare en
/// S21.G00.40.014 (20) : une duree du contrat inferieure a la duree de reference (L. 3123-1 du code du travail,
/// `engagement::modalite_temps_travail`). Sans reponse dans la fiche, la regle : proratise (L. 242-8, fiche 3369). Un
/// artiste est exclu (L. 242-10, 1° ; BOSS § 1090) : la reponse de la fiche ne le concerne pas. Le calcul l'ecrit dans
/// la paie (`Contenu::plafond_temps_partiel`), que la DSN lit.
pub(crate) fn plafond_temps_partiel(ent: &ChampsEntreprise, e: &Engagement, sal: &ChampsSalarie) -> R<PlafondTempsPartiel> {
    let Some(au_mois) = e.nat()?.au_mois() else {
        return Ok(PlafondTempsPartiel::NonConcerne);
    };
    if e.modalite_temps_travail()? != droit::natures::ModaliteDuTempsDeTravail::TempsPartiel {
        return Ok(PlafondTempsPartiel::NonConcerne);
    }
    // « Entier » : l'etablissement renonce a la proratisation pour tous ses salaries a temps partiel (fiche 3369 ; BOSS,
    // assiette generale, § 760).
    let renonce = ent.permanent.ouvrir(&au_mois).plafond_temps_partiel.dite() == Some(&droit::fiche::PlafondTempsPartiel::Entier);
    if statut_de(sal)? == Statut::Artiste {
        return Ok(PlafondTempsPartiel::Exclu);
    }
    Ok(if renonce { PlafondTempsPartiel::Entier } else { PlafondTempsPartiel::Proratise })
}

/// (duree du contrat, duree de reference) de la correction du plafond d'un temps partiel (R. 242-2, I, dernier alinea) :
/// la duree inscrite au contrat (S21.G00.40.013), rapportee a « la plus courte des durees mentionnees au 1° de
/// l'article L. 3123-1 du code du travail » -- la duree legale (151,67 h, `contrats-base.json`, L. 3121-27) ou, si
/// elle est plus courte, la duree collective de l'entreprise (S21.G00.40.012). Le texte ajoute a la duree du contrat
/// « le nombre d'heures complementaires » du mois : celles que le moteur compose du fait de la carte (`heures_en_plus`) ;
/// une ligne d'heures tapee a la main ne dit pas si elle en est, et refuse plutot que de le deviner.
pub(crate) fn duree_du_temps_partiel(ctx: &Contexte, e: &Engagement) -> R<(socle::grandeurs::Heures, socle::grandeurs::Heures)> {
    let nat = e.nat()?;
    let regles = ctx.lu.regles()?;
    if let Some(l) = e.lignes.iter().find(|l| regles.de(l.rubrique()) == droit::catalogue::HEURE) {
        return Err(socle::refus!(
            "{} : le plafond de Sécurité sociale de ce salarié à temps partiel compte ses heures complémentaires. La ligne \
de {} h en plus de son salaire ne dit pas si elle en est : saisissez-la en heures complémentaires.",
            e.qui(),
            heures_de(ctx, l)?.iter().map(|h| socle::grandeurs::ecrit::texte::dit(*h)).collect::<String>()
        )
        .selon(&droit::avis::textes()?.plafond_d_un_temps_partiel));
    }
    let legale = nat.quotite_reference_defaut().ok_or_else(|| socle::echec::livree(&droit::natures::BASE, &format!("{}.quotite_reference_defaut", nat.libelle)))?;
    let reference = match e.quotite_reference()? {
        Some(r) => legale.min(r.heures("La durée collective du travail")?),
        None => legale,
    };
    // « majoree du nombre d'heures complementaires » : celles que le moteur compose du fait du mois (`heures_en_plus`).
    let hc = crate::heures_en_plus::HEURE_COMPLEMENTAIRE;
    let unite = ctx.lu.catalogues()?.rubrique(hc.code(), &ctx.lue_au)?.unite;
    let complementaires = crate::heures_en_plus::payees(&hc, &regles, e.lignes.iter().map(|l| (l.rubrique(), l.quantite(unite))))?;
    Ok((e.quotite()?.heures("La durée d'un temps partiel")? + complementaires, reference))
}

/// Les heures d'une ligne d'heures normales, dans l'unite de sa rubrique (`rubriques-base.json`, `heure` : des heures),
/// que dit le refus du plafond d'un temps partiel ; `None` : la case n'est pas remplie, ou sa rubrique ne compte pas des
/// heures.
fn heures_de(ctx: &Contexte, l: &crate::LignePaie) -> R<Option<socle::grandeurs::Heures>> {
    let unite = ctx.lu.catalogues()?.rubrique(l.rubrique(), &ctx.lue_au)?.unite;
    Ok(match l.quantite(unite) {
        Some(QuantiteDeLigne::Heures(h)) => Some(h),
        _ => None,
    })
}

impl Paie {
    /// La forme canonique d'une paie, ecriture stable pour les empreintes : chaque avis par son seul texte.
    pub fn canon(&self) -> R<FormeDePaie<String>> {
        self.forme(&|a: &Avis| a.texte().to_string(), false)
    }

    /// Sa forme (`paie_ecrite::FormeDePaie`), chaque avis par `avis` ; `ecrite` : celle que la validation ecrit
    /// (`relire::ecrire`), les lignes de l'engagement telles quelles et le plafond d'un temps partiel.
    pub(crate) fn forme<A>(&self, avis: &dyn Fn(&Avis) -> A, ecrite: bool) -> R<FormeDePaie<A>> {
        let mut engagement = self.engagement.canon()?;
        // Le jour du versement que la paie declare et imprime (`Engagement::versement_dit`) : le contrat le dit ; une paie
        // importee dont les pieces ne le disent pas l'ecrit vide.
        engagement.date_paiement = self.engagement.versement_dit()?;
        if ecrite {
            // Telles qu'elles s'ecrivent : sans ce que le moteur pose pour l'ecran (`ligne::Marques`), qui ne s'ecrit pas.
            engagement.lignes = self.engagement.lignes.iter().map(crate::LignePaie::sans_marques).collect();
        }
        Ok(FormeDePaie {
            assiette_chomage: self.assiette_chomage,
            avertissements: self.avertissements.iter().map(avis).collect(),
            base_csg: self.base_csg,
            bases: self.bases.clone(),
            brut: self.brut,
            cout_employeur: self.cout_employeur,
            deduction_forfaitaire: self.deduction_forfaitaire.clone(),
            engagement,
            heures: self.heures,
            heures_absence: self.heures_absence,
            heures_travaillees: self.heures_travaillees,
            lignes: self.lignes.clone(),
            net_a_payer: self.net_a_payer,
            net_imposable: self.net_imposable,
            net_social: self.net_social,
            numero_bulletin: self.numero_bulletin.clone(),
            reduction_generale: self.reduction_generale.clone(),
            remuneration: self.remuneration.clone(),
            salaire_de_base: self.salaire_de_base,
            salaire_retabli: self.salaire_retabli,
            salarie: Cle { cle: self.salarie.id.clone() },
            smic: socle::grandeurs::courte(self.smic),
            spectacle: self.spectacle.as_ref().map(|s| Cle { cle: s.cle.clone() }),
            total_pat: self.total_pat,
            total_sal: self.total_sal,
            plafond: self.plafond,
            plafond_urssaf: self.plafond_urssaf,
            part_abattue_csg: Some(self.part_abattue_csg),
            prevoyance_reintegree: (!self.prevoyance_reintegree.est_nul()).then_some(self.prevoyance_reintegree),
            periodes: self.periodes.iter().map(|p| p.forme(avis, ecrite)).collect::<R<_>>()?,
            plafond_temps_partiel: ecrite.then_some(self.plafond_temps_partiel),
            rappels: self.rappels.clone(),
        })
    }
}

/// LE TAUX AT/MP QU'UNE PAIE APPLIQUE, lu sur sa ligne ecrite `lignes` (`droit::bareme::bareme_atmp`) ;
/// aucun : elle n'a pas cette ligne, ou sa ligne ne le dit pas.
pub fn taux_atmp_des_lignes(lignes: &[LigneCotisation]) -> Option<socle::grandeurs::Taux> {
    lignes.iter().find(|l| l.est(&droit::forme_bareme::ATMP)).and_then(|l| l.taux_pat)
}
