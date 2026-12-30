//! LA DEDUCTION FORFAITAIRE SPECIFIQUE d'une paie : ce qu'elle abat, et ce qu'elle laisse a chaque rubrique de salaire.

use alloc::format;
use alloc::vec::Vec;
use droit::assiette::Assiette;
use droit::forme_bareme::IdDeCotisation;
use droit::avis::{textes, Avis};
use droit::{detail, dit};
use socle::echec::R;
use socle::grandeurs::{Coefficient, Montant, Taux};
use socle::texte::euros;

use crate::entrees::Entrees;

/// Les bases de l'option de l'employeur (fiche Employeur, `deduction_forfaitaire_option`) : arrete du 4 septembre 2025
/// relatif aux frais professionnels, art. 9, I, al. 2 et 3 (`atelier/reference/sources/dfs/`). « L'employeur peut opter
/// pour la deduction forfaitaire specifique lorsqu'une convention ou un accord collectif l'a explicitement prevu ou
/// lorsque le comite d'entreprise, le comite social et economique ou les delegues du personnel ont donne leur accord. A
/// defaut, il appartient a chaque salarie d'accepter ou non cette option. » (`droit::fiche::OptionDfs`.)
///
/// L'accord du salarie, quand l'option repose sur lui (fiche salarie, `deduction_forfaitaire_accord`) : art. 9, I,
/// al. 3, « Celle-ci peut alors figurer soit dans le contrat de travail ou soit dans un avenant au contrat de travail. A
/// defaut, l'employeur informe et recueille le consentement annuel du salarie par tout moyen. Lorsque le travailleur
/// salarie et assimile ne repond pas dans un delai raisonnable a cette consultation, son silence vaut accord. Le salarie
/// peut toutefois demander a tout moment a son employeur a beneficier ou ne plus beneficier de la deduction, avec
/// application au 1er janvier de l'annee suivante. » Le consentement est annuel : la fiche le date (son historique),
/// `droit::fiche::AccordDfs`.
///
/// LA DFS QUI VAUT POUR CE SALARIE : sa profession, son taux de l'annee, les lignes abattues, le plafond annuel et les
/// remboursements de frais que l'annexe 2 de l'arrete laisse hors de l'assiette. Une autre notion que l'option de l'employeur (`droit::fiche::OptionDfs`, la case de sa fiche), qui n'en est
/// qu'une condition.
#[derive(Debug, Clone, PartialEq)]
pub struct DfsDuSalarie {
    pub profession: droit::fiche::ProfessionDfs,
    pub categorie: droit::forme_bareme::CategorieDfs,
    pub taux: Taux,
    pub rubriques: Vec<IdDeCotisation>,
    pub plafond_annuel: Montant,
    /// Les rubriques de frais (`defraiement_forfait`, `repas`, `nuitee`, `defraiement_reel`) que l'annexe 2 de l'arrete (I, 2° et 5°) laisse
    /// hors de l'assiette pour cette profession.
    pub frais_hors_assiette: Vec<droit::catalogue::RegleDeRubrique>,
    /// Les rubriques de frais qui cotisent toujours avec la deduction (`DfsDuBareme::frais_non_cumules`).
    pub frais_non_cumules: Vec<droit::catalogue::RegleDeRubrique>,
    /// La compagnie cotise aussi sur les autres frais rembourses (la case `cotiser_sur_les_frais` ; art. 9, I, al. 4) ; sinon
    /// ils restent hors de l'assiette (BOSS, Frais professionnels, § 2320).
    pub cotise_sur_les_frais: bool,
    /// Les avantages que l'annexe 2, II, laisse hors de l'assiette pour toute profession, par le type d'autre element de
    /// revenu brut de leur rubrique (`DfsDuBareme::avantages_hors_assiette`).
    pub avantages_hors_assiette: Vec<droit::autre_revenu_brut::AutreElementDeRevenuBrut>,
}

impl DfsDuSalarie {
    /// LE REMBOURSEMENT DE FRAIS DE LA REGLE `regle` ENTRE DANS L'ASSIETTE avant l'abattement.
    pub fn reintegre(&self, regle: &droit::catalogue::RegleDeRubrique) -> bool {
        self.frais_non_cumules.contains(regle) || (self.cotise_sur_les_frais && !self.frais_hors_assiette.contains(regle))
    }
}

/// La deduction forfaitaire specifique (DFS) appliquee a un contrat : arrete du 4 septembre 2025
/// relatif aux frais professionnels, art. 9 (`atelier/reference/sources/dfs/LISEZ-MOI.md`). La paie ecrite la garde
/// telle quelle (`paie_ecrite::FormeDePaie`), ses grandeurs en texte normalise (`socle::grandeurs::ecrit::nombre`).
///
/// Déduction forfaitaire spécifique d'une paie : sa catégorie, sa profession, son taux, ses lignes abattues, ce qu'elle
/// retient, les frais qu'elle réintègre, ce que l'année avait déjà déduit ; ce que le calcul d'un contrat abat
/// (`calcul::abattement_dfs`, en montants : le taux de l'année, les remboursements de frais que
/// l'annexe 2 de l'arrêté ne laisse pas dehors réintégrés avant l'abattement, le plafond annuel, l'assiette minimum),
/// et ce que la paie écrite garde telle quelle (sa forme est la sienne, ses grandeurs en texte normalisé ;
/// `frais_reintegres`, absent quand elle n'en réintègre aucun) ; le bulletin en imprime le taux et le montant, la DSN
/// le taux (40.023), le montant (54 de type 10) et les frais réintégrés (54 de type 35), sans le recomposer. Ce que
/// l'année avait déjà déduit (`deja`) est le cumul de l'année des paies validées (`conges::dfs_des_mois_anterieurs`) et
/// des contrats précédents du mois ; un cumul de l'année est la grandeur de ce qu'il somme, pas une notion. La règle de
/// l'année est la section du barème (`forme_bareme::DfsDuBareme`, une forme), dont `calcul::deduction_forfaitaire` tire
/// la DFS d'un salarié (`DfsDuSalarie`).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeductionForfaitaire {
    /// « 20 » ou « 25 » : le taux de l'article 5 de l'annexe IV du CGI (redaction du 31/12/2000) que la profession porte.
    pub categorie: droit::forme_bareme::CategorieDfs,
    /// La profession de la fiche (`deduction_forfaitaire.professions` du bareme).
    pub profession: droit::fiche::ProfessionDfs,
    /// Le taux de l'annee (bareme), en pourcent.
    #[serde(with = "socle::grandeurs::ecrit::nombre")]
    pub taux: Taux,
    /// Les lignes du bulletin dont l'assiette est abattue.
    pub rubriques: Vec<IdDeCotisation>,
    /// La deduction retenue sur ce contrat : l'assiette avant l'abattement (le brut et les frais reintegres) moins
    /// l'assiette abattue, apres le plafond annuel et l'assiette minimum. C'est ce que la DSN declare en bloc 54 de type 10.
    #[serde(with = "socle::grandeurs::ecrit::nombre")]
    pub montant: Montant,
    /// Les remboursements de frais que la deduction a reintegres dans l'assiette avant l'abattement (`dfs_applicable` :
    /// arrete du 4 septembre 2025, art. 9, I, al. 4 ; BOSS, Frais professionnels, § 2240) ; absent, la paie n'en a
    /// reintegre aucun. La DSN les declare en bloc 54 de type 35 (`dsn::autre_revenu`).
    #[serde(default, with = "socle::grandeurs::ecrit::nombre::option", skip_serializing_if = "Option::is_none")]
    pub frais_reintegres: Option<Montant>,
    /// Ce que l'annee civile a deja deduit pour ce salarie avant ce contrat (les mois anterieurs, les contrats
    /// precedents du mois).
    #[serde(with = "socle::grandeurs::ecrit::nombre")]
    pub deja: Montant,
}

/// La deduction d'un contrat, et son brut abattu ; ce qu'elle a a en dire (le plafond annuel, l'assiette minimum) s'ajoute a
/// `avis`. Le brut et les frais reintegres `reintegres` (`dfs_applicable` ; arrete du 4 septembre 2025, art. 9, I, al. 4 ;
/// BOSS, Frais professionnels, § 2240 ; l'exemple de l'Urssaf,
/// `atelier/reference/sources/urssaf-frais-professionnels/urssaf-frais-professionnels-20261030.txt`, l. 1146-1157 :
/// << 29 000 € + 6 000 € = 35 000 € ; 35 000 - (35 000 × 25 % : 8 750) = 26 250 € >>) s'abattent ensemble du taux de l'annee,
/// puis
/// - le plafond annuel : << dans la limite de 7 600 euros par annee civile >> (arrete du 4 septembre 2025, art. 9, I,
///   al. 1) ;
///   `deja` est ce que l'annee a deja deduit ;
/// - l'assiette minimum : << L'application de ces dispositions s'entend sans prejudice du sixieme alinea de l'article
///   R. 242-1 du code de la securite sociale >> (art. 9, I, dernier alinea) ; R. 242-1, al. 6 : la base << ne peut etre inferieure,
///   en aucun cas, au montant cumule [...] du salaire minimum de croissance >> ; BOSS, assiette generale, § 410 : le
///   SMIC, sans les elements conventionnels. `assiette_minimale` est le SMIC des heures payees ; un cachet n'en a pas
///   (`Entrees::heures_hors_cachets` ; BOSS, frais professionnels, § 2230).
pub fn abattement_dfs(
    o: &DfsDuSalarie, brut: Montant, reintegres: Montant, deja: Montant, assiette_minimale: Montant, avis: &mut Vec<Avis>,
) -> R<(DeductionForfaitaire, Montant)> {
    let brut = brut + reintegres;
    let Retenue { pleine, dans_l_annee, retenue } = retenue(o.taux, o.plafond_annuel, brut, deja, assiette_minimale);
    if dans_l_annee < pleine {
        avis.push(
            Avis::info(dit!("Déduction pour frais : {} au lieu de {}, le plafond de l'année est atteint.", euros(dans_l_annee), euros(pleine)), &textes()?.deduction_par_annee)
                .en_detail(detail!("{} au plus par année civile, {} déjà déduits cette année.", euros(o.plafond_annuel), euros(deja))),
        );
    }
    if retenue < dans_l_annee {
        avis.push(
            Avis::info(dit!("Déduction pour frais : {} au lieu de {}, les cotisations portent au moins sur le SMIC.", euros(retenue), euros(dans_l_annee)), &textes()?.deduction_et_smic)
                .en_detail(detail!("Le SMIC de ses heures payées, sans ses cachets : {}.", euros(assiette_minimale))),
        );
    }
    let deduction = DeductionForfaitaire {
        categorie: o.categorie.clone(),
        profession: o.profession,
        taux: o.taux,
        rubriques: o.rubriques.clone(),
        montant: retenue,
        frais_reintegres: (!reintegres.est_nul()).then_some(reintegres),
        deja,
    };
    Ok((deduction, brut - retenue))
}

/// CE QU'UNE DEDUCTION FORFAITAIRE SPECIFIQUE OTE D'UNE PAIE (`retenue`), et ce qui l'a bornee.
pub struct Retenue {
    /// Au taux seul.
    pub pleine: Montant,
    /// Sous la limite de l'annee.
    pub dans_l_annee: Montant,
    /// Sous elle, et sans descendre sous l'assiette minimale : ce qui s'ote.
    pub retenue: Montant,
}

/// LA DEDUCTION AU TAUX `taux` D'UN BRUT `brut`, frais reintegres compris : au plus ce que l'annee laisse de
/// `plafond_annuel` apres `deja`, sans laisser moins que `assiette_minimale`. La paie d'ici (`abattement_dfs`) et la paie
/// reprise d'un ancien logiciel (`engagement::importe::PaieVersee::brut_abattu`) la prennent ici.
pub fn retenue(taux: Taux, plafond_annuel: Montant, brut: Montant, deja: Montant, assiette_minimale: Montant) -> Retenue {
    let zero = Montant::ZERO;
    // Ce que l'abattement laisse : un moins le taux de l'annee.
    let pleine = brut - (brut * (Coefficient::UN - taux.en_coefficient())).au_centime();
    let dans_l_annee = pleine.min(zero.max(plafond_annuel - deja));
    Retenue { pleine, dans_l_annee, retenue: dans_l_annee.min(zero.max(brut - assiette_minimale)) }
}

/// LA DEDUCTION FORFAITAIRE SPECIFIQUE `dfs` ABAT-ELLE LA RETRAITE COMPLEMENTAIRE ? Quand elle abat sa ligne de tranche 1
/// (`rubriques_abattues` du bareme : cahier Agirc-Arrco CT2026, « La solution ainsi retenue pour le regime general de la
/// Securite sociale s'applique en principe au regime AGIRC-ARRCO »).
pub fn retraite_abattue(dfs: Option<&DeductionForfaitaire>) -> bool {
    dfs.is_some_and(|d| d.rubriques.contains(&droit::forme_bareme::RETRAITE_T1))
}

/// LA REMUNERATION QUE LA RETRAITE COMPLEMENTAIRE D'UN INTERMITTENT COMPTE SUR L'ANNEE : son brut soumis `brut`, ou le
/// brut abattu `abattu` quand la deduction forfaitaire specifique `dfs` abat la retraite (`retraite_abattue`). Le calcul
/// (7.5 ter) et la relecture d'une paie d'avant (`ajouter_a_la_retraite_de_l_annee`) la prennent ici.
pub fn remuneration_de_la_retraite(brut: Montant, abattu: Option<Montant>, dfs: Option<&DeductionForfaitaire>) -> R<Montant> {
    if retraite_abattue(dfs) {
        return abattu.ok_or_else(|| socle::fichiers::absent(Assiette::BrutDfs.nom()));
    }
    Ok(brut)
}

/// Ce que la deduction laisse d'une paie.
pub(crate) struct Abattue {
    pub deduction: DeductionForfaitaire,
    /// Le brut abattu, sur lequel se calcule la reduction generale.
    pub brut: Montant,
    pub avis: Vec<Avis>,
}

/// 7.5 bis : la deduction forfaitaire specifique (arrete du 4 septembre 2025, art. 9 ; `abattement_dfs`). Elle abat
/// l'assiette des lignes que le bareme nomme, apres le plafond annuel et sans descendre sous l'assiette minimum (`plancher`, le
/// SMIC des heures payees), les frais reintegres compris, ceux d'une paie sans salaire aussi. `None` : le salarie n'a pas la
/// deduction.
pub(crate) fn abattre(e: &Entrees, brut: Montant, plancher: Montant) -> R<Option<Abattue>> {
    let Some(d) = e.deduction.as_ref() else { return Ok(None) };
    let mut avis = Vec::new();
    let (deduction, brut) = abattement_dfs(&d.dfs, brut, d.reintegres, d.deja, plancher, &mut avis)?;
    Ok(Some(Abattue { deduction, brut, avis }))
}
