use std::sync::{Arc, OnceLock};

use crate::cumul::{Declare, NatureDeLaPeriode, PeriodeIndemnisee};
use crate::source::{regles, Fondement};
use socle::date::{Duree, EnJours, EnMois, Jour, Periode};
use socle::echec::R;
use socle::grandeurs::{Cachets, Heures, Jours, Montant, NombreDeMois, NonNul, Par, Taux};
use socle::mois::{Annee, Mois};
use socle::valeur_de_texte::{Borne, Diviseur, Fois, JourDUneAnnee, Rang};

regles! {
    /// Les textes de `maternite-intermittents.json`.
    pub struct TextesDeLaMaternite {
        pub ouverture: Fondement,
        pub cachets: Fondement,
        pub heures_d_un_cachet: Fondement,
        pub affiliation: Fondement,
        pub examen: Fondement,
        pub gain: Fondement,
        pub salaires_retenus: Fondement,
        pub diviseur: Fondement,
        pub maximum: Fondement,
        pub duree: Fondement,
    }
}

/// CE QUE SES TEXTES DISENT DE L'INDEMNITE DE MATERNITE ; l'ouverture et le diviseur sont aussi ceux de la maladie.
#[derive(Debug, Clone)]
pub struct Maternite {
    pub courte: SeuilsDOuverture,
    pub longue: SeuilsDOuverture,
    /// Les premiers mois d'un arret, que la courte periode ouvre.
    pub mois_d_arret: Duree<EnMois>,
    pub heures_d_un_cachet: Par<Heures, Cachets>,
    pub affiliation: Duree<EnMois>,
    pub examen: Rang<EnMois>,
    pub mois_du_gain: Duree<EnMois>,
    pub diviseur: Diviseur<Jours>,
    pub duree: DureeDuConge,
}

#[derive(Debug, Clone, Copy)]
pub struct SeuilsDOuverture {
    pub salaire: SalaireQuiOuvre,
    pub heures: HeuresQuiOuvrent,
    pub cachets: Borne<Cachets>,
}

/// LE JOUR DONT UN SEUIL PREND LE SMIC : le premier de la periode, ou ce jour-la, le dernier qui n'est pas apres son debut.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum JourDuSmic {
    PremierDeLaPeriode,
    AvantLaPeriode(JourDUneAnnee),
}

#[derive(Debug, Clone, Copy)]
pub struct SalaireQuiOuvre {
    pub mois_civils: Duree<EnMois>,
    pub fois_le_smic: Borne<Fois>,
    pub smic_du: JourDuSmic,
}

#[derive(Debug, Clone, Copy)]
pub struct HeuresQuiOuvrent {
    pub heures: Borne<Heures>,
    pub mois_civils: Duree<EnMois>,
    pub jours: Duree<EnJours>,
}

#[derive(Debug, Clone, Copy)]
pub struct DureeDuConge {
    pub avant: Duree<EnJours>,
    pub apres: Duree<EnJours>,
}

/// LES TEXTES DE L'INDEMNITE DE MATERNITE, lus une fois par processus.
pub(crate) fn textes_livres() -> R<Arc<TextesDeLaMaternite>> {
    static CACHE: OnceLock<Arc<TextesDeLaMaternite>> = OnceLock::new();
    socle::forme::livree(&CACHE, crate::donnee!("maternite-intermittents.json"), socle::du_logiciel!("La table livrée de l'indemnité de maternité ne se lit pas."), Ok)
}

/// L'INDEMNITE DE MATERNITE QUE LA GRAMMAIRE A LUE.
pub fn maternite() -> R<Arc<Maternite>> {
    Ok(crate::grammaire::calculs()?.mesures.maternite.clone())
}

/// LA PERIODE D'OUVERTURE dont une condition se compte : la courte (R. 313-3, 1°) ou la longue (R. 313-7).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LongueurDOuverture {
    Courte,
    Longue,
}

/// CE QU'UNE CONDITION D'OUVERTURE COMPTE, et ce qu'il y faut : des cachets, des heures (chaque cachet pour ses heures),
/// ou le salaire brut.
#[derive(Debug, Clone, Copy)]
pub enum CompteDOuverture {
    Cachets { fait: Cachets, exige: Borne<Cachets> },
    Heures { fait: Heures, exige: Borne<Heures> },
    Salaire { fait: Montant, exige: Borne<Montant> },
}

/// UNE CONDITION D'OUVERTURE, comptee sur sa periode : en mois civils (`en_mois_civils`) ou en jours avant le conge,
/// celle des deux qui compte le plus.
#[derive(Debug, Clone, Copy)]
pub struct ConditionDOuverture {
    pub longueur: LongueurDOuverture,
    pub compte: CompteDOuverture,
    pub sur: Periode,
    pub en_mois_civils: bool,
}

impl ConditionDOuverture {
    /// Est-elle remplie ?
    pub fn remplie(&self) -> bool {
        match self.compte {
            CompteDOuverture::Cachets { fait, exige } => exige.retient(fait),
            CompteDOuverture::Heures { fait, exige } => exige.retient(fait),
            CompteDOuverture::Salaire { fait, exige } => exige.retient(fait),
        }
    }
}

/// UNE PAIE DU GAIN : sa fin, son brut, et ce qui en compte sous le plafond.
#[derive(Debug, Clone, Copy)]
pub struct PaieDuGain {
    pub fin: Jour,
    pub brut: Montant,
    pub retenu: Montant,
}

#[derive(Debug, Clone)]
pub struct GainJournalier {
    pub reference: Periode,
    pub plafond: Montant,
    pub paies: Vec<PaieDuGain>,
    pub sans_brut: usize,
    pub total: Montant,
    pub abattement: Taux,
    pub diminue: Montant,
    pub jours: JoursDuGain,
    /// Les plafonds mensuels du maximum (douze).
    pub plafonds_du_maximum: socle::compte::Compte,
    pub par_jour: Option<Par<Montant, Jours>>,
    pub maximum: Par<Montant, Jours>,
    pub indemnite: Option<Par<Montant, Jours>>,
}

/// LES JOURS QUI DIVISENT LE GAIN d'une indemnite journaliere, maladie ou maternite (R. 323-4, 3° ; R. 323-8 ; la circulaire
/// de 2017) : ceux de l'annee (365), ceux qu'on en retire (payes par France Travail, indemnises par la Securite sociale) et
/// ce qui reste, `diviseur` (nul ou negatif : rien ne se divise).
#[derive(Debug, Clone, Copy)]
pub struct JoursDuGain {
    pub annee: Jours,
    pub france_travail: Jours,
    pub securite_sociale: Jours,
    /// Les periodes de maladie, d'affection de longue duree, d'accident du travail ou d'arret pendant un contrat qui
    /// touchent la reference : leurs jours indemnises ne se lisent pas de leurs dates (le delai de carence, R. 323-1).
    pub periodes_non_comptees: usize,
    pub diviseur: Jours,
}

#[derive(Debug, Clone)]
pub struct IndemniteDeMaternite {
    pub conditions: Vec<ConditionDOuverture>,
    pub gain: Result<GainJournalier, ManqueDuGain>,
    pub duree: Jours,
    pub semaines: socle::compte::Compte,
    pub affiliation: Duree<EnMois>,
    pub examen: Rang<EnMois>,
}

impl IndemniteDeMaternite {
    /// La premiere condition remplie, s'il y en a une.
    pub fn ouvre(&self) -> Option<&ConditionDOuverture> {
        self.conditions.iter().find(|c| c.remplie())
    }
}

/// CE QUI MANQUE AU GAIN : les jours payes par France Travail (une case vide n'est pas zero) ; ou, que le bareme ne livre
/// pas, le plafond de la Securite sociale de l'annee (maternite), le SMIC du jour (maladie).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ManqueDuGain {
    JoursFranceTravail,
    Plafond(Annee),
    Smic(Jour),
}

/// LES MOIS CIVILS DONT LES PAIES FONT LE GAIN d'un arret ou d'un conge commence `debut` (R. 323-4, 3°).
pub fn mois_du_gain(debut: &Jour) -> R<Periode> {
    mois_civils_avant(debut, maternite()?.mois_du_gain)
}

/// LES TEXTES DU DIVISEUR DU GAIN : ceux qui en retirent les jours payes par France Travail, pour la maladie comme pour la
/// maternite.
pub fn texte_du_diviseur() -> R<crate::avis::Selon> {
    let t = textes_livres()?;
    Ok(crate::avis::Selon::from(&t.gain).avec(&t.diviseur))
}

/// LES TEXTES DE L'OUVERTURE DU DROIT, que la maladie et la maternite partagent.
pub(crate) fn textes_de_l_ouverture(t: &TextesDeLaMaternite) -> impl Iterator<Item = &crate::source::Source> {
    [&t.ouverture, &t.cachets, &t.heures_d_un_cachet].into_iter().flat_map(Fondement::sources)
}

/// LES TEXTES DU CALCUL D'UNE INDEMNITE DE MATERNITE, dans son ordre.
pub fn textes() -> R<Vec<crate::source::PassageALire>> {
    let t = textes_livres()?;
    let net = &crate::grammaire::calculs()?.mesures.indemnites_journalieres.principe_accident.taux_forfaitaire;
    let du_montant = [&t.affiliation, &t.examen, &t.gain, &t.salaires_retenus, &net.source, &t.diviseur, &t.maximum, &t.duree];
    Ok(crate::source::passages_a_lire(textes_de_l_ouverture(&t).chain(du_montant.into_iter().flat_map(Fondement::sources))))
}

/// Les mois civils `n` qui precedent le mois du jour `debut`, en une periode.
pub(crate) fn mois_civils_avant(debut: &Jour, n: Duree<EnMois>) -> R<Periode> {
    let m = Mois::du_jour(debut);
    Periode::du_au(m.avant(n)?.premier_jour(), m.precedent().dernier_jour())
}

/// Les `n` jours qui precedent `debut`, en une periode.
fn jours_avant(debut: &Jour, n: Duree<EnJours>) -> R<Periode> {
    Periode::du_au(debut.avant(n)?, debut.veille()?)
}

pub(crate) fn dans<'a>(paies: &'a [Declare], p: &'a Periode) -> impl Iterator<Item = &'a Declare> + 'a {
    paies.iter().filter(move |d| p.contient(&d.fin))
}

/// Le SMIC horaire en vigueur le jour `j`, du bareme livre ; aucun : le bareme n'a pas encore de valeur ce jour-la.
fn smic(j: &Jour) -> R<Option<Par<Montant, Heures>>> {
    Ok(crate::contexte::socle_livre_au(j)?.ok().and_then(|p| crate::contexte::smic_en_vigueur(&p.smic_horaire, j)).map(|(_, v)| v))
}

/// LES CONDITIONS D'OUVERTURE D'UNE PERIODE `o` : les cachets, les heures, le salaire (quand le SMIC de la date est
/// livre), chacun sur la fenetre, en mois civils ou en jours, qui compte le plus.
fn conditions_de(o: &SeuilsDOuverture, longueur: LongueurDOuverture, debut: &Jour, paies: &[Declare], heures_d_un_cachet: Par<Heures, Cachets>) -> R<[Option<ConditionDOuverture>; 3]> {
    let fenetres = [(mois_civils_avant(debut, o.heures.mois_civils)?, true), (jours_avant(debut, o.heures.jours)?, false)];
    let cachets = |p: &Periode| -> Cachets { dans(paies, p).map(|d| d.cachets).sum() };
    let heures = |p: &Periode| -> Heures { dans(paies, p).map(|d| d.heures + heures_d_un_cachet * d.cachets).sum() };
    let (pc, mc) = if cachets(&fenetres[1].0) > cachets(&fenetres[0].0) { (fenetres[1].0, false) } else { (fenetres[0].0, true) };
    let (ph, mh) = if heures(&fenetres[1].0) > heures(&fenetres[0].0) { (fenetres[1].0, false) } else { (fenetres[0].0, true) };
    let c = ConditionDOuverture { longueur, compte: CompteDOuverture::Cachets { fait: cachets(&pc), exige: o.cachets }, sur: pc, en_mois_civils: mc };
    let h = ConditionDOuverture { longueur, compte: CompteDOuverture::Heures { fait: heures(&ph), exige: o.heures.heures }, sur: ph, en_mois_civils: mh };
    let ps = mois_civils_avant(debut, o.salaire.mois_civils)?;
    let jour_du_smic = match o.salaire.smic_du {
        JourDuSmic::PremierDeLaPeriode => ps.debut(),
        JourDuSmic::AvantLaPeriode(jour) => jour.le_dernier_au(ps.debut())?,
    };
    let s = smic(&jour_du_smic)?.map(|smic| {
        let fait: Montant = dans(paies, &ps).filter_map(|d| d.brut).sum();
        ConditionDOuverture { longueur, compte: CompteDOuverture::Salaire { fait, exige: o.salaire.fois_le_smic.reportee(|n| n.le_prix(smic)) }, sur: ps, en_mois_civils: true }
    });
    Ok([Some(c), Some(h), s])
}

/// LES CONDITIONS D'OUVERTURE au jour `debut` (R. 313-3, 1° ; R. 313-7), celles de la maladie et de la maternite, dans l'ordre
/// ou elles se disent : les cachets, les heures, puis le salaire ; la longue periode d'abord.
pub(crate) fn conditions(debut: &Jour, paies: &[Declare]) -> R<Vec<ConditionDOuverture>> {
    let t = maternite()?;
    let [cl, hl, sl] = conditions_de(&t.longue, LongueurDOuverture::Longue, debut, paies, t.heures_d_un_cachet)?;
    let [cc, hc, sc] = conditions_de(&t.courte, LongueurDOuverture::Courte, debut, paies, t.heures_d_un_cachet)?;
    Ok([cl, cc, hl, hc, sl, sc].into_iter().flatten().collect())
}

pub(crate) fn jours_du_gain(t: &Maternite, periodes: &[PeriodeIndemnisee], reference: &Periode, jft: Jours) -> JoursDuGain {
    let (mut securite_sociale, mut periodes_non_comptees) = (Jours::ZERO, 0);
    for p in periodes {
        let Some(commun) = p.periode.croise(reference) else { continue };
        match p.nature {
            NatureDeLaPeriode::Maternite | NatureDeLaPeriode::Paternite | NatureDeLaPeriode::Adoption => securite_sociale += commun.duree().en_jours_comptes(),
            NatureDeLaPeriode::Maladie | NatureDeLaPeriode::AffectionDeLongueDuree | NatureDeLaPeriode::AccidentDuTravail | NatureDeLaPeriode::ArretPendantUnContrat => periodes_non_comptees += 1,
        }
    }
    let annee = t.diviseur.nombre().grandeur();
    let diviseur = annee - jft - securite_sociale;
    JoursDuGain { annee, france_travail: jft, securite_sociale, periodes_non_comptees, diviseur }
}

/// L'INDEMNITE DE MATERNITE d'un conge qui commence `debut`, depuis les paies `paies` de la personne, ses periodes
/// indemnisees `periodes` et les jours payes par France Travail dans l'annee avant (`None` : pas dits).
pub fn indemnite(debut: &Jour, paies: &[Declare], periodes: &[PeriodeIndemnisee], jours_france_travail: Option<Jours>) -> R<IndemniteDeMaternite> {
    let t = maternite()?;
    let conditions = conditions(debut, paies)?;
    let duree = t.duree.avant.plus(t.duree.apres);
    let gain = match jours_france_travail {
        None => Err(ManqueDuGain::JoursFranceTravail),
        Some(jft) => gain(&t, debut, paies, periodes, jft)?,
    };
    Ok(IndemniteDeMaternite { conditions, gain, duree: duree.en_jours_comptes(), semaines: duree.en_semaines(), affiliation: t.affiliation, examen: t.examen })
}

/// LE GAIN JOURNALIER (voir `GainJournalier`) ; `Err` : le plafond de l'annee n'est pas livre.
fn gain(t: &Maternite, debut: &Jour, paies: &[Declare], periodes: &[PeriodeIndemnisee], jft: Jours) -> R<Result<GainJournalier, ManqueDuGain>> {
    let reference = mois_civils_avant(debut, t.mois_du_gain)?;
    // Le plafond en vigueur le dernier jour du mois civil qui precede le conge (R. 331-5, al. 2).
    let veille = Mois::du_jour(debut).precedent().dernier_jour();
    let an = Annee::du_jour(&veille);
    let Some(plafond) = crate::contexte::socle_livre_au(&veille)?.ok().map(|p| p.plafond_securite_sociale.mensuel()) else {
        return Ok(Err(ManqueDuGain::Plafond(an)));
    };
    let mut retenues = Vec::new();
    let mut sans_brut = 0;
    for d in dans(paies, &reference) {
        match d.brut {
            Some(brut) => retenues.push(PaieDuGain { fin: d.fin, brut, retenu: brut.min(plafond) }),
            None => sans_brut += 1,
        }
    }
    retenues.sort_by_key(|p| p.fin);
    let total: Montant = retenues.iter().map(|p| p.retenu).sum();
    let abattement = crate::grammaire::calculs()?.mesures.indemnites_journalieres.principe_accident.taux_forfaitaire.taux;
    let diminue = total - total.fois_taux(abattement);
    let jours = jours_du_gain(t, periodes, &reference, jft);
    let par_jour = NonNul::de(jours.diviseur).filter(|_| jours.diviseur > Jours::ZERO).map(|n| diminue.par(n));
    let plafonds = t.mois_du_gain.compte();
    let douze = plafond.par(NonNul::<NombreDeMois>::une()) * t.mois_du_gain.en_nombre();
    let maximum = (douze - douze.fois_taux(abattement)).par(t.diviseur.nombre());
    let indemnite = par_jour.map(|g| g.min(maximum).au_centime());
    Ok(Ok(GainJournalier {
        reference,
        plafond,
        paies: retenues,
        sans_brut,
        total,
        abattement,
        diminue,
        jours,
        plafonds_du_maximum: plafonds,
        par_jour,
        maximum,
        indemnite,
    }))
}
