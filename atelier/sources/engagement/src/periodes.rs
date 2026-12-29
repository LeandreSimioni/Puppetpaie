//! La paie d'un mois decoupee en periodes elementaires (`droit::periodes`, qui cite les textes) : chaque periode est une
//! paie calculee par `calcul::calculer_periode`, sur un engagement borne (`Engagement::periode`) ; elle lit sa fiche sur
//! ses bornes, sa pile de bareme (rien n'est empile ailleurs que dans `bareme_applique`), son plafond
//! (`plafond::plafond_de_la_periode` : le prorata calendaire de R. 242-2, sur les bornes de la periode), son salaire (la part
//! du mois de ses heures, `droit::periodes::part_du_mois`). La paie du mois est leur somme (`assembler`).

use std::collections::BTreeMap;

use droit::avis::Avis;
use droit::{detail, dit};
use droit::assiette::Assiette;
use droit::fiche::Lue;


use crate::calcul::{ligne_de_reduction, pile_de_la_paie, BaseDeCotisation, LigneCotisation, Paie, ReductionGenerale};
use droit::reduction::{reduction_au_coefficient, reduction_generale};
use droit::contexte::Contexte;
use socle::date::{Jour, Periode};
use crate::{Engagement, LignePaie};
use socle::echec::R;
use socle::grandeurs::{courte, Heures, Montant, NombreDeMois, Par};


/// CE QUI PEUT COUPER LE MOIS D'UN CONTRAT PAYE AU MOIS : sa fiche (`jours_de_la_fiche`), l'avenant que la saisie date
/// avec ses termes d'avant (`droit::periodes::jour_de_l_avenant`), et la fin de l'apprentissage par lequel commence un CDI.
/// La carte et l'engagement qu'elle fait le disent de meme : le mois se coupe aux memes jours pour ses lignes
/// (`conges::lignes_du_mois`) et pour son calcul (`bornes`).
pub(crate) struct CeQuiCoupe<'a> {
    pub salarie: &'a droit::contexte::IdSalarie,
    pub avant: Option<&'a crate::saisie::Avant>,
    pub date_modification: Option<Jour>,
    pub fin_d_apprentissage: Option<Jour>,
    pub qui: &'a str,
}

impl CeQuiCoupe<'_> {
    /// Le jour ou l'avenant coupe la periode `payee`.
    pub fn avenant(&self, payee: &Periode) -> R<Option<Jour>> {
        let avant = self.avant.map(|a| droit::periodes::TermesDAvant { salaire_mensuel: a.salaire_mensuel.is_some(), quotite_contrat: a.quotite_contrat.is_some() });
        droit::periodes::jour_de_l_avenant(avant, self.date_modification, payee, self.qui)
    }

    /// Les periodes elementaires de `payee` : une seule quand rien ne la coupe.
    pub fn bornes(&self, ctx: &Contexte, payee: &Periode) -> R<Vec<Periode>> {
        let mut jours = jours_de_la_fiche(ctx, self.salarie, payee)?;
        jours.extend(self.avenant(payee)?);
        // La fin de l'apprentissage d'un CDI (C. trav. L. 6222-7) : le lendemain, il cotise comme un autre.
        if let Some(fin) = self.fin_d_apprentissage {
            jours.push(fin.lendemain()?);
        }
        droit::periodes::decouper(*payee, jours)
    }
}

/// Ce qui peut couper le mois de l'engagement `eng`.
fn ce_qui_coupe<'a>(eng: &'a Engagement, qui: &'a str) -> CeQuiCoupe<'a> {
    let fin_d_apprentissage = match eng.alternance {
        Some(droit::alternance::Alternance { contrat: droit::alternance::ContratDAlternance::Apprentissage(_), jusqu_au }) => jusqu_au,
        _ => None,
    };
    CeQuiCoupe { salarie: &eng.salarie, avant: eng.avant.as_ref(), date_modification: eng.date_modification, fin_d_apprentissage, qui }
}

/// Les bornes des periodes elementaires de la paie de `eng` : une seule (la periode payee) pour un mois d'un seul
/// tenant, un contrat d'usage, un stage (rien de sa fiche ne choisit sa pile), ou un calcul qui est deja une periode elementaire. Un contrat paye au mois se coupe aux
/// jours ou sa fiche change une valeur qui choisit la pile ou que le bloc 40 porte avec une rubrique en bloc 41
/// (`emplois::jours_de_changement`), et au jour de l'avenant que la saisie date en cours de mois avec ses termes
/// d'avant, et au lendemain de l'apprentissage par lequel commence un CDI (`CeQuiCoupe` ; une
/// professionnalisation cotise comme un autre contrat : sa fin ne coupe rien).
pub(crate) fn bornes(ctx: &Contexte, eng: &Engagement) -> R<Vec<Periode>> {
    let payee = eng.periode_payee()?;
    let nat = eng.nat()?;
    if eng.periode.is_some() || !nat.mensuelle() || nat.stage() {
        return Ok(vec![payee]);
    }
    let bornes = ce_qui_coupe(eng, &eng.qui()).bornes(ctx, &payee)?;
    // Une ligne rangee dans une periode que le calcul ne coupe pas serait perdue : la paie se refuse plutot.
    if eng.lignes_des_periodes.iter().any(|(p, _)| !bornes.contains(p)) {
        return Err(socle::refus!(socle::du_logiciel!("{} : ses lignes et son calcul ne coupent pas le mois aux mêmes jours."), eng.qui()));
    }
    Ok(bornes)
}

/// LES JOURS OU LA FICHE DU SALARIE `salarie` CHANGE, dans la periode `payee` d'un contrat paye au mois, une valeur qui
/// choisit la pile ou que le bloc 40 porte (`emplois::jours_de_changement`) : la paie s'y coupe (`bornes`), et sa fiche
/// se lit au debut de chaque periode, qu'on la calcule ou qu'on en lise le statut d'avance
/// (`etats::se_regularise_d_avance`).
pub(crate) fn jours_de_la_fiche(ctx: &Contexte, salarie: &droit::contexte::IdSalarie, payee: &Periode) -> R<Vec<Jour>> {
    crate::fiche_du_salarie(ctx, salarie)?;
    droit::emplois::jours_de_changement(ctx, salarie, payee)
}

/// CE QU'UNE PERIODE ELEMENTAIRE PAIE : ses jours, le salaire mensuel et la duree du travail du contrat ces jours-la, et
/// la part du mois de ses heures (`droit::periodes::part_du_mois`). Un mois d'un seul tenant en a une.
pub(crate) struct TermesDUnePeriode {
    pub periode: Periode,
    pub salaire: Par<Montant, NombreDeMois>,
    pub quotite: Par<Heures, NombreDeMois>,
    pub part: droit::periodes::DecompteDuMois,
    pub heures_par_jour: socle::grandeurs::Par<socle::grandeurs::Heures, socle::grandeurs::Jours>,
}

impl TermesDUnePeriode {
    /// Sa ligne de salaire. `heures` est par unite (`QuantiteDeLigne::heures`) : un mois vaut la duree du contrat, et la
    /// fraction, en quantite, en fait la part ; `precision` la dit sur le bulletin.
    pub fn ligne_du_mois(&self) -> LignePaie {
        LignePaie::Composee(crate::ligne::Composee {
            rubrique: crate::conges::MOIS_PAYE.code().clone(),
            paiement: crate::ligne::PaiementDeLigne::PartDuMois(courte(self.part.fraction), courte(self.salaire)),
            heures: Some(courte(self.quotite.au_centieme()).dans_sa_case()),
            precision: self.part.sur_le_bulletin(self.heures_par_jour),
            libelle: None,
            dates: Vec::new(),
        })
    }

    /// Le salaire que cette ligne paie, au centime (`calcul::lignes_brut`).
    pub fn salaire_paye(&self) -> Montant {
        (courte(self.part.fraction) * courte(self.salaire)).au_centime()
    }
}

/// LES TERMES DES PERIODES `bornes` d'un contrat paye au mois : ceux d'avant l'avenant (`avant`) jusqu'a sa veille
/// (`avenant`), ceux de la saisie (`salaire`, `quotite`) ensuite ; chaque periode a la part du mois de ses heures, par la
/// regle d'un mois incomplet (la regle de la ligne « mois » de `conges::lignes_du_mois`) ; le plafond, lui, se coupe aux
/// jours calendaires (FAQ Agirc-Arrco, exemples 1 et 2 ; CSS R. 242-2, I).
#[allow(clippy::too_many_arguments)]
pub(crate) fn termes_des_periodes(
    bornes: &[Periode], avenant: Option<Jour>, avant: Option<&crate::saisie::Avant>, salaire: Par<Montant, NombreDeMois>, quotite: Par<Heures, NombreDeMois>, mois: socle::mois::Mois,
    regle: droit::periodes::RegleDuMoisIncomplet, horaire: &droit::periodes::Horaire,
) -> R<Vec<TermesDUnePeriode>> {
    fn terme<G: Copy>(x: &Option<G>, cle: &str) -> R<G> {
        x.ok_or_else(|| socle::fichiers::absent(cle))
    }
    // Les termes d'avant l'avenant : le salaire ; la duree, en heures.
    let d_avant: Option<(Par<Montant, NombreDeMois>, Par<Heures, NombreDeMois>)> = avant.map(|a| -> R<_> { Ok((terme(&a.salaire_mensuel, "salaire_mensuel")?, terme(&a.quotite_contrat, "quotite_contrat")?)) }).transpose()?;
    bornes
        .iter()
        .map(|p| {
            let (salaire, quotite) = match (avenant, d_avant) {
                (Some(jour), Some(d)) if p.debut() < jour => d,
                _ => (salaire, quotite),
            };
            let part = droit::periodes::part_du_mois(p, mois, regle, horaire)?;
            Ok(TermesDUnePeriode { periode: *p, salaire, quotite, part, heures_par_jour: droit::conges::heures_par_jour(quotite, &horaire.jours)? })
        })
        .collect()
}

/// Les engagements des periodes elementaires `bornes` de `eng` : chacun borne a sa periode, sur les termes du contrat
/// de la periode (`termes_des_periodes`), avec sa ligne de salaire, les absences, les conges et les heures en plus qui y
/// tombent (`Engagement::lignes_des_periodes`), et les autres lignes, chacune a une seule periode (`periode_d_une_ligne`).
pub(crate) fn engagements_des_periodes(ctx: &Contexte, eng: &Engagement, bornes: &[Periode], premier: R<Option<socle::date::Jour>>) -> R<Vec<Engagement>> {
    // Le salaire mensuel, une ligne : la part du mois, a son salaire (`conges::lignes_du_mois`). Les autres, chacune a sa
    // periode, par le rang de celle-ci.
    let regles = ctx.lu.regles()?;
    let mut salaire_apres = None;
    let mut autres: Vec<(usize, LignePaie)> = Vec::new();
    for l in &eng.lignes {
        match l {
            LignePaie::Composee(crate::ligne::Composee { rubrique, paiement: crate::ligne::PaiementDeLigne::PartDuMois(_, salaire), .. })
                if salaire_apres.is_none() && regles.de(rubrique) == crate::conges::MOIS_PAYE => salaire_apres = Some(*salaire),
            _ => autres.push((periode_d_une_ligne(ctx, eng, bornes, &regles, l)?, l.clone())),
        }
    }
    let Some(salaire_apres) = salaire_apres else {
        return Err(socle::refus!(socle::du_logiciel!("{} : la paie de ce mois se découpe en périodes et n'a pas de salaire mensuel."), eng.qui()));
    };
    let quotite_apres = eng.quotite()?.heures("La durée du contrat d'un salarié au mois")?;
    let payee = eng.periode_payee()?;
    let mois = eng.mois;
    // Le contrat borne au mois : la regle d'un premier ou d'un dernier mois incomplet le regarde, pas la coupure.
    let regle = crate::conges::regle_du_mois_incomplet(ctx, &eng.salarie, &payee, mois)?;
    let au = eng.nat()?.au_mois().ok_or_else(|| socle::refus!(socle::du_logiciel!("{} : ses périodes élémentaires sont celles d'un contrat payé au mois, et le sien ne l'est pas."), eng.qui()))?;
    let horaire = crate::conges::horaire_du_mois(ctx, &au, &eng.salarie, &eng.contrat().debut(), premier, mois)?;
    let avenant = ce_qui_coupe(eng, &eng.qui()).avenant(&payee)?;
    let termes = termes_des_periodes(bornes, avenant, eng.avant.as_ref(), salaire_apres, quotite_apres, mois, regle, &horaire)?;
    let mut out = Vec::new();
    for (rang, t) in termes.iter().enumerate() {
        let mut e = eng.clone();
        e.periode = Some(t.periode);
        e.quotite_contrat = Some(courte(t.quotite));
        e.lignes = vec![t.ligne_du_mois()];
        e.lignes.extend(eng.lignes_des_periodes.iter().filter(|(p, _)| *p == t.periode).map(|(_, l)| l.clone()));
        e.lignes_des_periodes = Vec::new();
        e.lignes.extend(autres.iter().filter(|(de, _)| *de == rang).map(|(_, l)| l.clone()));
        // Les heures que la DSN mesure (S21.G00.53, « heures » d'un contrat paye au mois) : celles des lignes de la
        // periode, comme `Engagement::nouveau` les tire des lignes du mois (`cachets_et_heures`).
        let mut comptes = Vec::new();
        for l in &e.lignes {
            let r = ctx.lu.catalogues()?.rubrique(l.rubrique(), &ctx.lue_au)?;
            comptes.push((l.quantite(r.unite), r.sens.de(l.heures_comptees(r.unite, r.heures_par_unite(l.heures()))?)));
        }
        (_, e.heures) = crate::cachets_et_heures(comptes, true);
        out.push(e);
    }
    Ok(out)
}

/// LA PERIODE, par son rang dans `bornes`, D'UNE LIGNE `l` QUI N'EST PAS LE SALAIRE MENSUEL, dans la paie decoupee de
/// `eng` :
///
/// - une ligne qui dit ses jours, tous dans une meme periode : celle-la ;
/// - une autre (une prime, un frais, un avantage en nature, un acompte, une prime d'anciennete, un solde de tout compte) :
///   la periode de son versement. « Si l'élément de rémunération est versé en application d'une convention ou d'un accord
///   collectif ou encore du contrat de travail, il rattache cet élément de rémunération à la période de versement » (BOSS,
///   assiette generale, § 920, `atelier/reference/sources/boss/boss-assiette-generale-20260801.txt`, l. 1226-1227).
///   Le texte le dit d'un mois, et vaut de la periode elementaire ou tombe le versement ; versee apres le mois,
///   la derniere. Une ligne qui ne cotise pas y va de meme : sa periode ne change aucune cotisation.
///
/// Les absences, les conges et les heures en plus que le moteur compose ont deja la leur (`Engagement::lignes_des_periodes`).
/// Se refuse, en nommant la ligne, ce qui changerait la paie sans que rien le dise : une telle ligne saisie a la main, qui
/// n'a pas de jour, et des jours a cheval sur le changement d'une ligne qui cotise (elle se saisit en deux lignes).
fn periode_d_une_ligne(ctx: &Contexte, eng: &Engagement, bornes: &[Periode], regles: &droit::catalogue::Regles, l: &LignePaie) -> R<usize> {
    let r = ctx.lu.catalogues()?.rubrique(l.rubrique(), &ctx.lue_au)?;
    let changement = || bornes.iter().skip(1).map(|b| b.debut().jj_mm_aaaa()).collect::<Vec<_>>().join(", ");
    let mut siens: Vec<usize> = l.dates().iter().filter_map(|d| bornes.iter().position(|b| b.contient(&d.jour()))).collect();
    siens.sort_unstable();
    siens.dedup();
    match siens.as_slice() {
        [seule] => return Ok(*seule),
        [_, _, ..] if r.soumis => {
            return Err(socle::refus!(
                "{} : son contrat change le {}, et « {} » a des jours avant et après. Saisissez deux lignes : une pour les jours d'avant, une pour les autres.",
                eng.qui(),
                changement(),
                r.libelle
            ));
        }
        _ => {}
    }
    use crate::heures_en_plus as en_plus;
    let heures_en_plus = [en_plus::HEURE_SUPPLEMENTAIRE, en_plus::HEURE_COMPLEMENTAIRE].contains(&regles.de(l.rubrique()));
    if heures_en_plus || r.retabli || r.conges_pris || droit::catalogue::RubriqueDuMois::IndemniteCongesPayes.nomme(l.rubrique()) {
        return Err(socle::refus!(
            "{} : son contrat change le {}, et la ligne « {} » ne dit pas si elle est d'avant ou d'après. Retirez-la, et dites-la dans la case de sa carte ou par « Imprévu… ».",
            eng.qui(),
            changement(),
            r.libelle
        ));
    }
    let versement = eng.date_du_versement()?;
    let derniere = bornes.len() - 1;
    Ok(bornes.iter().position(|b| b.contient(&versement)).into_iter().chain([derniere]).fold(derniere, usize::min))
}

/// Ajoute `x` a l'assiette `a` de `m` (`BaseDeCotisation::plus`).
fn cumuler(m: &mut BTreeMap<Assiette, BaseDeCotisation>, a: Assiette, x: BaseDeCotisation) -> R<()> {
    let somme = match m.get(&a) {
        Some(b) => b.plus(x)?,
        None => x,
    };
    m.insert(a, somme);
    Ok(())
}

/// Remplace la reduction generale de la periode `p` par `rg` : sa ligne, le total patronal et le cout employeur.
fn poser_reduction(p: &mut Paie, rg: Option<ReductionGenerale>) {
    let p = p.ecrire();
    if let Some(i) = p.lignes.iter().position(|l| l.est(&droit::forme_bareme::REDUCTION_GENERALE)) {
        let l = p.lignes.remove(i);
        p.total_pat -= l.montant_pat;
    }
    if let Some(r) = rg.as_ref().filter(|r| !r.montant.est_nul()) {
        p.lignes.push(ligne_de_reduction(r, p.brut));
        p.total_pat -= r.montant;
    }
    p.cout_employeur = p.brut + p.total_pat;
    p.reduction_generale = rg;
}

/// Le statut (artiste, technicien) d'une periode, tel que la fiche le dit ; `None` : la fiche n'en dit pas (le bareme
/// lit alors sa section de base, `droit::bareme::bareme_du_statut`).
fn statut(p: &Paie) -> Option<droit::fiche::Statut> {
    p.salarie.statut.dite().copied()
}

/// Le statut d'une periode, tel qu'un refus le nomme.
fn statut_dit(s: Option<droit::fiche::Statut>) -> &'static str {
    match s {
        Some(s) => s.as_str(),
        None => "sans statut",
    }
}

/// La paie du mois de `eng`, somme de ses periodes elementaires `parts` (dans l'ordre des jours), qu'elle garde
/// (`Paie::periodes`) pour la DSN.
///
/// LA REDUCTION GENERALE : une par mois, comme pour toute paie du moteur -- son coefficient se determine sur le brut et
/// les heures du mois entier, une absence corrigee dans la periode ou elle tombe (`reduction_generale`) ; chaque periode en recoit la part de son brut, a ce coefficient
/// (`reduction_au_coefficient`), et sa base 03 porte le SMIC de reference de ses heures (S21.G00.79.004). La somme des parts
/// est la reduction du mois, a l'arrondi de chaque periode pres (`droit::en_attente::ReductionDuMoisDecoupe`).
///
/// Refus : un statut artiste / technicien qui change en cours de mois (deux regimes d'assiette, L. 242-10 ; pas un cas
/// que le lot porte).
pub(crate) fn assembler(ctx: &Contexte, eng: &Engagement, mut parts: Vec<Paie>) -> R<Paie> {
    let derniere = parts.last().ok_or_else(|| socle::refus!("assembler : aucune période"))?;
    let statut_du_mois = statut(derniere);
    if let Some(p) = parts.iter().find(|p| statut(p) != statut_du_mois) {
        return Err(socle::refus!(
            "{} : son statut passe de « {} » à « {} » en cours de mois, et un artiste ne cotise pas comme un technicien. Datez ce \
changement du premier jour d'un mois, sur sa fiche ({}).",
            eng.qui(),
            statut_dit(statut(p)),
            statut_dit(statut_du_mois),
            droit::page!(Salaries)
        )
        .selon(&droit::regles::regles()?.plafond_d_un_artiste.source));
    }
    // Sous deduction forfaitaire specifique, la reduction se calcule sur le brut abattu et se borne a 130 % de
    // celle du brut entier, et le plafond de 7 600 EUR se suit contrat par contrat : le partage d'un tel mois entre
    // periodes n'est porte par aucun texte depose. `calcul::dfs_applicable` refuse deja la DFS d'un contrat paye au
    // mois ; ce refus-ci la garde si cela changeait.
    if let Some(p) = parts.iter().find(|p| p.deduction_forfaitaire.is_some()) {
        return Err(socle::refus!(
            "{} : la paie de ce mois se découpe en périodes, et celle du {} porte une déduction forfaitaire \
spécifique. Aucun texte ne dit comment la réduction générale et le plafond annuel de la déduction se partagent alors. Rien \
n'est calculé.",
            eng.qui(),
            p.engagement.periode_payee()?.debut().jj_mm_aaaa()
        ));
    }
    // La reduction generale du mois, puis sa part dans chaque periode.
    let brut_mois = parts.iter().fold(Montant::ZERO, |a, p| a + p.brut);
    let heures_mois = parts.iter().fold(Heures::ZERO, |a, p| a + p.heures_travaillees);
    let brut_cs = parts.iter().filter_map(|p| p.bases.get(&Assiette::BrutCs)).map(|b| b.en_euros(Assiette::BrutCs)).collect::<R<Vec<Montant>>>()?;
    // Les heures du SMIC de reference : ce qu'une absence en laisse dans sa periode (`Contenu::heures_de_la_reduction`).
    let heures_de_la_reduction = parts.iter().fold(Heures::ZERO, |a, p| a + p.heures_de_la_reduction);
    let caisse = brut_cs.iter().any(|b| *b > Montant::ZERO);
    // La remuneration de la reduction est la base de calcul des cotisations de chaque periode, comme celle d'une paie
    // d'un seul tenant (`calcul`, 7.9 ; `Paie::base_des_cotisations`) : ce qu'elle reintegre de la prevoyance compris.
    let mut base_mois = Montant::ZERO;
    for p in &parts {
        base_mois += p.base_des_cotisations()?;
    }
    let pile = pile_de_la_paie(ctx, derniere)?;
    let du_mois = reduction_generale(&pile, base_mois, heures_de_la_reduction, caisse)?;
    let partage = droit::regles::regles()?.en_attente.reduction_du_mois_decoupe.coefficient;
    for p in parts.iter_mut() {
        let base = p.base_des_cotisations()?;
        let rg = match &du_mois {
            Some(m) if base > Montant::ZERO => {
                let coefficient = partage.fait(|c| match c {
                    droit::en_attente::CoefficientDuMoisDecoupe::LeMemePartout => m.coefficient,
                });
                let mut r = reduction_au_coefficient(&*pile_de_la_paie(ctx, p)?, coefficient, base, p.heures_de_la_reduction)?;
                // Celles qu'une absence corrige se disent au centieme, comme dans une paie d'un seul tenant (`calcul::reduction`).
                if p.bases.contains_key(&Assiette::RemunerationPercueHorsEna) {
                    r.heures = r.heures.a_deux_decimales();
                }
                Some(r)
            }
            _ => None,
        };
        poser_reduction(p, rg);
    }

    let derniere = parts.last().ok_or_else(|| socle::refus!("assembler : aucune période"))?;
    let mut e = eng.clone();
    e.lignes = parts.iter().flat_map(|p| p.engagement.lignes.iter().cloned()).collect();
    // Les heures du mois, celles de ses periodes (`cachets_et_heures`).
    (_, e.heures) = crate::cachets_et_heures(parts.iter().filter_map(|p| p.engagement.heures).map(|h| (None, h)), true);
    let mut paie = Paie::nouveau(
        e,
        derniere.salarie.clone(),
        derniere.spectacle.clone(),
        brut_mois,
        parts.iter().fold(Montant::ZERO, |a, p| a + p.base_csg),
        parts.iter().fold(Montant::ZERO, |a, p| a + p.plafond),
        // Un mois decoupe : la somme des plafonds de ses periodes (BOSS, assiette generale, § 730 : « les differentes
        // regles d'ajustement du plafond sont cumulables »).
        parts.iter().fold(Montant::ZERO, |a, p| a + p.plafond_urssaf),
        parts.iter().fold(Montant::ZERO, |a, p| a + p.part_abattue_csg),
        derniere.smic,
        parts.iter().fold(Heures::ZERO, |a, p| a + p.heures),
        derniere.plafond_temps_partiel,
    );
    let m = paie.ecrire();
    // Les lignes de cotisation : une par identifiant et par taux, dans l'ordre ou elles paraissent ; deux periodes au
    // meme taux font une ligne (base et montants ajoutes), un taux qui change en fait deux (le bulletin dit les deux).
    // Une ligne qu'une periode est seule a porter se range apres celle de meme identifiant, sinon apres celle qui la
    // precede dans cette periode ; la reduction
    // generale reste la derniere, comme dans toute paie.
    let mut lignes: Vec<LigneCotisation> = Vec::new();
    for p in &parts {
        let mut precedente: Option<usize> = None;
        for l in &p.lignes {
            let meme = |x: &LigneCotisation| {
                x.id == l.id && x.taux_pat == l.taux_pat && x.taux_sal == l.taux_sal && x.masquer_base_et_taux == l.masquer_base_et_taux
            };
            match lignes.iter().position(meme) {
                Some(i) => {
                    let x = &mut lignes[i];
                    x.base = x.base.plus(l.base)?;
                    x.montant_pat += l.montant_pat;
                    x.montant_sal += l.montant_sal;
                    precedente = Some(i);
                }
                None => {
                    // Apres la ligne de meme identifiant a un autre taux s'il y en a une, sinon apres la precedente.
                    let i: usize = lignes.iter().rposition(|x| x.id == l.id).or(precedente).into_iter().map(|i| i + 1).sum();
                    lignes.insert(i, l.clone());
                    precedente = Some(i);
                }
            }
        }
    }
    if let Some(i) = lignes.iter().position(|l| l.est(&droit::forme_bareme::REDUCTION_GENERALE)) {
        let l = lignes.remove(i);
        lignes.push(l);
    }
    m.lignes = lignes;
    let montants = |f: &dyn Fn(&Paie) -> Montant| parts.iter().fold(Montant::ZERO, |a, p| a + f(p));
    m.total_pat = montants(&|p| p.total_pat);
    m.total_sal = montants(&|p| p.total_sal);
    m.net_a_payer = montants(&|p| p.net_a_payer);
    m.net_social = montants(&|p| p.net_social);
    m.net_imposable = montants(&|p| p.net_imposable);
    m.cout_employeur = montants(&|p| p.cout_employeur);
    let mut bases = BTreeMap::new();
    for p in &parts {
        for (k, v) in &p.bases {
            cumuler(&mut bases, *k, *v)?;
        }
    }
    m.bases = bases;
    m.remuneration = parts.iter().flat_map(|p| p.remuneration.iter().cloned()).collect();
    m.reduction_generale = du_mois.map(|d| {
        let rgs: Vec<&ReductionGenerale> = parts.iter().filter_map(|p| p.reduction_generale.as_ref()).collect();
        let somme = |f: &dyn Fn(&ReductionGenerale) -> Montant| rgs.iter().fold(Montant::ZERO, |a, r| a + f(r));
        ReductionGenerale {
            coefficient: d.coefficient,
            montant: somme(&|r| r.montant),
            smic_reference: somme(&|r| r.smic_reference),
            heures: rgs.iter().fold(Heures::ZERO, |a, r| a + r.heures),
            urssaf: somme(&|r| r.urssaf),
            chomage: somme(&|r| r.chomage),
            agirc_arrco: somme(&|r| r.agirc_arrco),
        }
    });
    m.deduction_forfaitaire = derniere.deduction_forfaitaire.clone();
    m.salaire_de_base = montants(&|p| p.salaire_de_base);
    m.salaire_retabli = montants(&|p| p.salaire_retabli);
    m.assiette_chomage = montants(&|p| p.assiette_chomage);
    m.prevoyance_reintegree = montants(&|p| p.prevoyance_reintegree);
    m.heures_travaillees = heures_mois;
    m.heures_de_la_reduction = heures_de_la_reduction;
    m.heures_absence = parts.iter().fold(Heures::ZERO, |a, p| a + p.heures_absence);
    m.periodes = parts;
    Ok(paie)
}

/// CE QUE LA CARTE DIT D'UNE PAIE DECOUPEE (`Paie::periodes`) : le contrat change en cours de mois, et chaque
/// periode elementaire est payee pour ses heures (Cass. soc., 20/01/1999, n° 96-45.042), sur ses cotisations et sa part
/// du plafond ; la DSN declare les remunerations et les bases de chacune (norme DSN, § 2.1.3.2). `None` pour un mois
/// d'un seul tenant.
pub fn decoupage_dit(paie: &Paie) -> R<Option<Avis>> {
    if paie.periodes.is_empty() {
        return Ok(None);
    }
    let decrites: Vec<String> = paie
        .periodes
        .iter()
        .filter_map(|p| p.engagement.periode.map(|b| (p, b)))
        .map(|(p, b)| {
            let cadre = if droit::bareme::est_cadre(&p.salarie) { "cadre" } else { "non cadre" };
            Ok(format!(
                "du {} au {} ({}, {} h, brut {})",
                b.debut().jj_mm_aaaa(),
                b.fin().jj_mm_aaaa(),
                cadre,
                socle::texte::virgule(p.engagement.quotite()?.heures("La durée d'une période élémentaire")?),
                socle::texte::euros(p.brut)
            ))
        })
        .collect::<R<_>>()?;
    let textes = droit::avis::textes()?;
    Ok(Some(
        Avis::info(dit!("Le contrat change en cours de mois : sa paie se calcule en {} périodes.", paie.periodes.len()), &textes.mois_en_plusieurs_periodes)
            .et_selon(&textes.mois_incomplet)
            .en_detail(detail!("Chacune est payée pour ses heures, avec ses cotisations et sa part du plafond : {}.", decrites.join(" ; "))),
    ))
}
