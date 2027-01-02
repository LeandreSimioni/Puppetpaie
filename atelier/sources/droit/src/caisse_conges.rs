//! Qui l'employeur declare a la caisse des Conges Spectacles.
//!
//! Les textes (deposes ; `atelier/reference/sources/caisse-conges-affiliation/LISEZ-MOI.md` dit ou, et ce qu'on en lit) :
//! - code du travail D. 7121-40 : les employeurs du spectacle « s'affilient, pour le personnel artistique et technique
//!   qu'ils emploient, a la caisse de conges payes » ; D. 7121-41 : ils lui « declarent [...] le personnel artistique
//!   et technique qu'ils n'ont pas employe de facon continue pendant les douze mois precedant la demande de conge »
//!   (releve LEGI du 10/10/2026, `code-du-travail/articles-20261010.md`) ;
//! - la fiche pratique Audiens « Les Conges Spectacles » (fevrier 2023) : la caisse sert les artistes et techniciens
//!   « quelle que soit [...] la nature du contrat de travail (CDD de droit commun, CDD d'usage, etc) », et la cotisation
//!   se calcule « sur chaque bulletin de paie d'artiste ou de technicien embauche sous contrat a duree determinee de
//!   moins de 12 mois » (`majoration-caisses-conges/audiens-fiche-pratique-conges-spectacles-202302.txt`, l. 15-31) ;
//! - CCN 3090, art. 10.1.1 (etendu) : le droit commun s'applique au CDD d'usage « occupe[] de maniere continue, dans
//!   le cadre d'un meme contrat de travail, pendant les 12 mois » ; CCNEAC (1285), art. IX.1 : D. 7121-41 repris.
//!
//! Ce que le moteur en fait : un CDDU de moins de douze mois (du debut au terme signes) est declare a la caisse, un
//! CDDU de douze mois ou plus ne l'est pas, des son premier bulletin ; un CDD de droit commun de moins de douze mois
//! d'un artiste ou d'un technicien du spectacle (`personnel_du_spectacle` : un metier de la nomenclature des emplois du
//! spectacle, que la liste de l'annexe 8 le nomme ou non -- D. 7121-40 et D. 7121-41 disent « le personnel artistique et
//! technique », Audiens « artistes et techniciens », sans liste) l'est ; un CDI ne l'est jamais. Ce qui n'est pas porte
//! (des contrats successifs qui, mis bout a bout, font douze mois continus ; un contrat prolonge au-dela de douze mois) :
//! aucun texte depose ne le tranche.
//!
//! Le CDDU d'un technicien que la liste de l'annexe 8 de la convention de l'employeur ne nomme pas
//! (`cddu_hors_des_annexes`) : permis (C. trav. D. 1242-1, 6° ; accord du 24/06/2008 de la 1285, art. 3.3 et annexe C,
//! `atelier/reference/sources/cddu-hors-annexe8/`), declare a la caisse comme tout CDDU, mais hors de l'annexe 8, qui ne
//! range que les fonctions de sa liste (art. 1er, § 2) : son chomage est celui du reglement general (4 %, sans part
//! salariale ni majoration du CDDU court, art. 50-1), recouvre par l'Urssaf (C. trav. L. 5427-1, e) : France Travail
//! ne recouvre que « lorsque l'activité exercée bénéficie de l'aménagement des conditions d'indemnisation »). La pile le
//! porte (`bareme::bareme_chomage_hors_des_annexes`).

use crate::avis::Avis;
use crate::dit;
use crate::natures::Nature;
use crate::fiche::{Lue, SalarieDuContrat};
use socle::conditions::CaisseDesConges;
use socle::date::{Jour, Periode, PeriodeOuverte};
use crate::emplois;
use socle::echec::R;

/// Ce que la pile du bareme decrit sans contrat : le CORPS est un intermittent affilie (le CDDU), la section
/// `par_nature.permanent` un salarie que l'employeur paie de ses conges (CDI, CDD de droit commun). C'est la valeur
/// que prennent les lectures qui n'ont pas de contrat.
pub fn par_defaut(nat: &Nature) -> CaisseDesConges {
    CaisseDesConges::si(!nat.mensuelle())
}

pub fn emploi_continu(contrat: &Periode) -> R<bool> {
    let duree = crate::grammaire::calculs()?.mesures.conges_a_la_caisse.emploi_continu;
    Ok(contrat.fin().lendemain()? >= contrat.debut().apres(duree)?)
}

pub fn intermittent(nat: &Nature, sal: &SalarieDuContrat, jour: &Jour) -> R<bool> {
    if nat.duree_indeterminee.vraie() || nat.stage() {
        return Ok(false);
    }
    if !nat.mensuelle() {
        return Ok(permanent_en_usage(nat, sal)?.is_none());
    }
    let metier = metier_du_spectacle(sal)?;
    let range = |m: emplois::Metier| {
        range_par_une_annexe(&m, sal.idcc_de_l_employeur.as_ref(), jour)?.ok_or_else(|| {
            socle::echec::refus(concat!("La convention collective de l'employeur n'est pas dite : la liste de l'annexe 8 qui nomme le métier en dépend (", crate::page!(Employeur), ")."))
        })
    };
    Ok(metier.map(range).transpose()?.is_some_and(|oui| oui))
}

/// UNE ANNEXE DE L'ASSURANCE CHOMAGE RANGE-T-ELLE LE METIER `m` chez un employeur de la convention `idcc`, le jour `jour`
/// (les textes : `intermittent`) ? L'annexe 10, tout metier d'artiste ; l'annexe 8, celui que la liste de la convention
/// nomme ; sans annexe, non. `None` : l'annexe 8 le range, et la convention qui le dirait n'est pas dite.
pub fn range_par_une_annexe(m: &emplois::Metier, idcc: Option<&crate::fiche::Idcc>, jour: &Jour) -> R<Option<bool>> {
    match m.annexe() {
        Some(emplois::AnnexeChomage::X) => Ok(Some(true)),
        Some(emplois::AnnexeChomage::Viii) => idcc.map(|i| m.nomme_par_l_annexe8(i, jour)).transpose(),
        None => Ok(Some(false)),
    }
}

/// L'EMPLOI PERMANENT ENGAGE EN CDD D'USAGE : ce que la paie en dit, d'un contrat d'usage (la nature payee a l'activite) dont le metier
/// de la paie est un emploi permanent (`emplois::Metier::emploi_permanent` : aucune annexe ne le range) ;
/// `None` : rien a en dire. Le CDD d'usage n'est autorise qu'aux « fonctions artistiques et techniques liées à la création,
/// la production, l'exploitation et la diffusion d'un spectacle vivant » et a la liste de l'annexe C (accord du
/// 24/06/2008 sur la politique contractuelle dans le spectacle vivant public et prive, art. 3.3.1, KALIARTI000019747547,
/// et annexe C, KALIARTI000019747569, `atelier/reference/sources/cddu-hors-annexe8/`), que la 3090 reprend (art. 7.2.1,
/// KALIARTI000028157365) ; elle n'y nomme ni l'accueil, ni la billetterie, ni la salle et la restauration, et engage le
/// personnel d'accueil en CDD « dits de droit commun », en CDI, en CDI intermittent ou en « surnuméraire » (contrats a
/// duree determinee « régi[s] par les dispositions légales en vigueur », annexe 1, art. 4.3, KALIARTI000028157585). La
/// personne decide : la paie se calcule, son chomage celui du droit commun (`cddu_hors_des_annexes`).
pub fn emploi_permanent_en_usage(nat: &Nature, sal: &SalarieDuContrat) -> R<Option<Avis>> {
    let Some(m) = permanent_en_usage(nat, sal)? else { return Ok(None) };
    let textes = crate::avis::textes()?;
    let avis = Avis::avertir(dit!("{} n'est pas dans la liste des métiers de l'intermittence : choisissez un CDI ou un CDD.", m.libelle()), &textes.metiers_de_l_usage)
        .et_selon(&textes.conges_d_un_cdd)
        .en_detail(crate::detail!("Les Congés Spectacles ne couvrent pas ce métier : l'employeur doit une indemnité de congés payés, à ajouter en ligne. Si la carte n'offre ni CDI ni CDD, cochez « La compagnie emploie aussi des salariés au mois »."));
    Ok(Some(avis))
}

/// Le metier d'un contrat d'usage qui est un emploi permanent.
fn permanent_en_usage(nat: &Nature, sal: &SalarieDuContrat) -> R<Option<emplois::Metier>> {
    if nat.mensuelle() || nat.duree_indeterminee.vraie() {
        return Ok(None);
    }
    Ok(sal.metier_de_la_paie()?.filter(emplois::Metier::emploi_permanent))
}

/// LE METIER DU SPECTACLE D'UN CONTRAT : le metier de sa paie (`SalarieDuContrat::metier_de_la_paie`), sauf quand il se
/// declare comme un emploi permanent (S21.G00.40.005 = « 999SPT », CCH-18 : « 999SPT » n'est que pour les emplois
/// permanents), qui n'est pas de la nomenclature des emplois du spectacle, ou que son metier en est un (aucune annexe ne
/// le range, `emplois::Metier::emploi_permanent`).
fn metier_du_spectacle(sal: &SalarieDuContrat) -> R<Option<emplois::Metier>> {
    if sal.code_emploi_ft.dite().is_some_and(|c| c.est_permanent()) {
        return Ok(None);
    }
    Ok(sal.metier_de_la_paie()?.filter(|m| !m.emploi_permanent()))
}

pub fn personnel_du_spectacle(nat: &Nature, sal: &SalarieDuContrat) -> R<bool> {
    // Un stagiaire n'est pas du personnel : ni la caisse des Conges Spectacles, ni les annexes ne le connaissent.
    if nat.duree_indeterminee.vraie() || nat.stage() {
        return Ok(false);
    }
    if !nat.mensuelle() {
        return Ok(permanent_en_usage(nat, sal)?.is_none());
    }
    Ok(crate::grammaire::calculs()?.mesures.decisions.personnel_du_spectacle.y_est(metier_du_spectacle(sal)?))
}

pub fn hors_de_l_annexe8(nat: &Nature, sal: &SalarieDuContrat, jour: &Jour) -> R<Option<(emplois::Metier, crate::fiche::Idcc)>> {
    if nat.duree_indeterminee.vraie() || nat.stage() {
        return Ok(None);
    }
    let Some(m) = metier_du_spectacle(sal)?.filter(|m| m.annexe() == Some(emplois::AnnexeChomage::Viii) && m.au_catalogue().is_some()) else {
        return Ok(None);
    };
    let idcc = sal.idcc_de_l_employeur.as_ref().ok_or_else(|| {
        socle::echec::refus(concat!("La convention collective de l'employeur n'est pas dite : la liste de l'annexe 8 qui nomme le métier en dépend (", crate::page!(Employeur), ")."))
    })?;
    if m.nomme_par_l_annexe8(idcc, jour)? {
        return Ok(None);
    }
    let idcc = idcc.clone();
    Ok(Some((m, idcc)))
}

/// LE CDD D'USAGE HORS DES ANNEXES : celui d'un technicien que la liste de l'annexe 8 de la convention ne nomme pas
/// (`hors_de_l_annexe8`). Celui d'un emploi permanent, qu'aucune annexe ne range (`permanent_en_usage`), aussi. Le CDD d'usage lui est permis (C. trav. D. 1242-1, 6° « Les spectacles » ; pour la 1285,
/// l'accord du 24/06/2008, art. 3.3 et annexe C, qui nomme le poursuiteur, le staffeur, le bottier...,
/// `atelier/reference/sources/cddu-hors-annexe8/`), mais l'annexe 8 ne range que les fonctions de sa liste (art. 1er,
/// § 2) : son assurance chomage est celle du reglement general (4 %, art. 50-1 § 1er ; la majoration du CDD d'usage court
/// du § 2 ne vise que les dockers occasionnels ; aucune part salariale, art. 50), recouvree par l'Urssaf (L. 5427-1, e).
/// Le reste du CDDU ne change pas : la caisse des Conges Spectacles (`personnel_du_spectacle`), la formation des
/// intermittents de L. 6331-55 (« d'usage constant de ne pas recourir au contrat à durée indéterminée »), la
/// prevoyance de l'accord interbranche (art. 2.2 : la fonction reprise « dans la liste des emplois d'une des conventions
/// collectives du spectacle pour lesquels le recours au contrat à durée déterminée d'usage est autorisé »).
pub fn cddu_hors_des_annexes(nat: &Nature, sal: &SalarieDuContrat, jour: &Jour) -> R<bool> {
    Ok(!nat.mensuelle() && (permanent_en_usage(nat, sal)?.is_some() || hors_de_l_annexe8(nat, sal, jour)?.is_some()))
}

pub fn avis_hors_de_l_annexe8(nat: &Nature, m: &emplois::Metier, idcc: &crate::fiche::Idcc) -> R<Avis> {
    let textes = crate::avis::textes()?;
    if nat.mensuelle() {
        return Ok(Avis::info(dit!("{} n'est pas un métier de l'annexe 8 : son chômage est celui de tous les salariés.", m.libelle()), &textes.liste_de_l_annexe_8)
            .en_detail(crate::detail!("La liste de la convention {} ne le nomme pas. L'employeur paie sa cotisation chômage à l'Urssaf. Il n'a pas d'AER spectacle.", idcc)));
    }
    let avis = Avis::avertir(dit!("{} n'est pas dans la liste de l'annexe 8 : en contrat d'usage, ses heures ne comptent pas pour l'intermittence.", m.libelle()), &textes.liste_de_l_annexe_8);
    let (avis, reserve) = match *idcc == crate::clauses::IDCC_CCNEAC {
        true => (avis.et_selon(&textes.emplois_de_l_usage_1285), " Votre convention réserve le contrat d'usage aux métiers de sa liste, et n'écrit pas celui-ci."),
        false => (avis, ""),
    };
    let ordinaire = "Vous pouvez aussi l'engager en CDD ordinaire ou en CDI. Si vous gardez ce contrat, son chômage est celui de tous les salariés, payé à l'Urssaf.";
    let proche = m.au_catalogue().and_then(|f| f.proche_sur_la_liste.as_ref()).and_then(|p| p.get(idcc));
    let Some(proche) = proche else {
        return Ok(avis.en_detail(crate::detail!("La liste de la convention {} ne le nomme pas.{} {}", idcc, reserve, ordinaire)));
    };
    let proche = proche.du_catalogue_ou_de_la_nomenclature()?.libelle();
    Ok(avis.en_detail(crate::detail!("La liste de la convention {} ne le nomme pas. Elle nomme « {} » : choisissez-le si c'est son travail.{} {}", idcc, proche, reserve, ordinaire)))
}

/// L'URSSAF RECOUVRE-T-ELLE L'ASSURANCE CHOMAGE DE CE CONTRAT ? Celle d'un permanent (la pile `par_nature.permanent`)
/// et celle du CDD d'usage hors des annexes (`cddu_hors_des_annexes`) : oui ; celle d'un intermittent des annexes 8 et
/// 10, France Travail (C. trav. L. 5427-1, e) ; celle d'un stagiaire n'existe pas (`bareme::bareme_du_stage`). Le bordereau Urssaf en tire ses CTP 772, 937 et 668.
pub fn chomage_a_l_urssaf(nat: &Nature, sal: &SalarieDuContrat, jour: &Jour) -> R<bool> {
    Ok(!nat.stage() && (nat.mensuelle() || cddu_hors_des_annexes(nat, sal, jour)?))
}

/// L'employeur declare-t-il ce contrat a la caisse des Conges Spectacles ? `sal` est la fiche telle que la paie la lit
/// (`emplois::emploi_de` a la date du contrat).
/// - un CDI : non ;
/// - un CDD d'usage (CDDU) : oui, sauf s'il dure douze mois ou plus du debut au terme signes (le chargeur des
///   engagements pose toujours le terme d'un CDDU : sa derniere date ; sans terme, il est de moins de douze mois) ;
/// - un CDD de droit commun d'un artiste ou d'un technicien du spectacle (`personnel_du_spectacle`) : oui, sauf s'il
///   dure douze mois ou plus ; sans terme, refus -- sa duree decide, et le moteur ne la devine pas ;
/// - un CDD de droit commun d'un autre salarie : non.
pub fn affilie(nat: &Nature, sal: &SalarieDuContrat, contrat: &PeriodeOuverte) -> R<CaisseDesConges> {
    if !personnel_du_spectacle(nat, sal)? {
        return Ok(CaisseDesConges::si(false));
    }
    let signe = match contrat.fermee() {
        Some(p) => p,
        None if !nat.mensuelle() => return Ok(CaisseDesConges::si(true)),
        None => {
            let calculs = crate::grammaire::calculs()?;
            let regle = &calculs.mesures.conges_a_la_caisse;
            return Err(socle::refus!(
                "{} d'un artiste ou d'un technicien du spectacle commencé le {} : dites sa date de fin. Un contrat de moins de \
{} se déclare à la caisse des Congés Spectacles.",
                nat.libelle,
                contrat.debut().jj_mm_aaaa(),
                regle.emploi_continu
            )
            .selon(&regle.source))
        }
    };
    Ok(CaisseDesConges::si(!emploi_continu(&signe)?))
}

/// Ses garanties sont celles des salaries payes au mois.
pub fn affilie_comme_permanent(nat: &Nature) -> bool {
    !nat.stage() && nat.section_des_organismes() == crate::natures::Paie::Mensuelle
}
