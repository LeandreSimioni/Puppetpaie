//! Le bloc S21.G00.44 « Assujettissement fiscal » de la DSN de decembre.
//!
//! LA NORME (cahier technique DSN 2026.1, `atelier/reference/norme-dsn/texte/`) :
//! - § 2.3.1, p. 58 (`chapitre-2-principes-de-constitution.txt`, lignes 1954-1967 ; taxe par taxe, p. 58-59, lignes
//!   1971-2059) : « L'assujettissement des entreprises est déclaré en DSN une fois par an, soit en fin d'exercice,
//!   soit en cours d'exercice pour les cas de cessation d'activité. Conformément au code général des impôts, cet
//!   assujettissement est déclaré par établissement de l'entreprise. [...] L'assujettissement ou le
//!   non-assujettissement doit obligatoirement être déclaré. [...] Hors cas de cessation d'activité de l'entreprise,
//!   le renseignement de ce bloc doit intervenir, au plus tard, dans la DSN mensuelle de décembre » ;
//! - le bloc, p. 240 (`bloc-S21.G00.44.txt`) et p. 241 (sa suite est en tete de `bloc-S21.G00.45.txt`) : les codes 001 a
//!   016 ; « Si une entreprise n'est pas assujettie à une taxe, le motif correspondant [...] doit être renseigné » ; la
//!   taxe sur les salaires porte en 009 « le montant de l'assiette de la taxe sur les salaires au taux normal pour
//!   l'ensemble des salariés », et « autant de blocs [...] que nécessaire » pour les assiettes aux taux majores ;
//!   CCH-11 de 44.001 : montant obligatoire pour 005, 009, 015, 016 ; CCH-12 : montant interdit pour 002, 004, 006, 008,
//!   010, 014 ; 44.003, le millesime ; 44.004 obligatoire pour 002, interdit sinon (CCH-11, p. 241), « Table MNATA »
//!   (livree : `logiciel/donnees/mnata-base.json`).
//!
//! CE QUI SE DEDUIT ET CE QUI SE SAISIT (regle 1 : rien ne se devine ; ce que le moteur sait deja ne se saisit pas une
//! seconde fois). Les textes sont deposes sous `atelier/reference/sources/` (LISEZ-MOI de `bloc-44-assujettissement/`) :
//! - taxe d'apprentissage (001/002) et CFP (007/008) : elles se paient a l'Urssaf, au bordereau de chaque mois, et c'est
//!   le moteur qui les y met (CTP 992, ou 993 en Alsace-Moselle ; CTP 983, 959 ou 971 de `donnees/organismes-base.json`
//!   que `Contexte::organismes` compose). Le bloc 44 dit ce que le bordereau paie : 001 si le CTP 992 ou 993
//!   y est, 007 si un CTP de formation y est (008 sinon). Sans la taxe d'apprentissage au bordereau : 002, avec le motif
//!   de la table MNATA (44.004) que la fiche entreprise dit (`taxe_apprentissage_motif_non_assujettissement`), sinon
//!   refus. Le motif 007 « Associations sans but lucratif » ne vaut que jusqu'au millesime 2025 : L. 6241-1,
//!   dans sa redaction du 21/02/2026, rend redevables « les associations [...] a activites non lucratives » ; celle du
//!   16/02/2025 ne les nommait pas (les deux deposees, `atelier/reference/sources/code-du-travail/`).
//! - contribution supplementaire a l'apprentissage (003/004) : code du travail L. 6242-1 (entreprises d'au moins 250
//!   salaries redevables de la taxe, effectif de l'annee meme, regle des cinq ans de L. 130-1 CSS) : 003 si l'effectif
//!   atteint 250, 004 sinon. C'est un grand seuil, comme la PEEC : sans la case « Au moins 50 salariés » de la fiche
//!   (`cinquante_salaries_et_plus`, `droit::contexte::cinquante_salaries_et_plus`), ni l'un ni l'autre ne lit l'effectif (`EffectifsParAnnee::atteint`) ; cochee,
//!   un effectif qui manque refuse et dit quoi remplir. Le quotient des contrats d'alternance ne se calcule pas en
//!   decembre (l'Urssaf le renvoie debut mars en CRM 118, codes A05 et A07, et la DSN de mars N+1 declare la
//!   contribution elle-meme, calculee : `csa`).
//! - PEEC (005/006) : CCH L. 313-1 et norme p. 58 (« les employeurs occupant au minimum cinquante salariés »), quelle
//!   que soit la TVA (BOFiP BOI-TPS-PEEC-10, § 40). Sous 50 (effectif de l'annee du millesime, regle des cinq ans) :
//!   006 ; a 50 et plus, 005 avec l'assiette (CCH-11) : les remunerations de l'annee qui servent de base aux cotisations
//!   de securite sociale, la base 03 « assiette brute deplafonnee » de chaque contrat de l'etablissement.
//! - taxe sur les salaires (009/010, 015/016) : CGI art. 231. Elle depend de la TVA de la compagnie, que le moteur ne
//!   connait pas : la fiche dit sa TVA, le moteur conclut (`documents::taxe_sur_les_salaires`), sinon refus.
//!   Les assiettes sont celles de l'etat « taxe sur les salaires » (`etats_compta`), etablissement par etablissement.
//! - CPF-CDD (013/014) : code du travail L. 6331-6 (1 % des remunerations des titulaires d'un CDD), sauf le CDD
//!   saisonnier (L. 6331-6) et ceux de D. 6331-72 ; l'intermittent du spectacle releve de la participation unique de
//!   L. 6331-55 (« par dérogation [...] à l'article L. 6331-6 »). 013 si l'etablissement a eu dans l'annee un CDD de
//!   droit commun qui y est soumis, 014 sinon.
//!
//! INFERENCES :
//! 015 et 016 sont les assiettes au premier et au second taux majore (8,50 % et 13,60 %) ; le montant du 005 est
//! l'assiette de l'annee du millesime, et l'effectif qui le declenche celui de cette annee-la ; la part assujettie a la
//! taxe sur les salaires s'applique aux montants 009, 015 et 016 ; un CDDU (motif 05) est un contrat d'intermittent au
//! sens de L. 6331-55 ; 013 se declare seulement si l'annee a eu un CDD soumis a la contribution.

use droit::fiche::Lue as _;
use std::collections::BTreeMap;

use engagement::calcul::Paie;
use engagement::etats::{PaieDeCote, PaieDuMois};
use droit::contexte::Contexte;
use droit::organismes::CodeCtp;
use droit::apprentissage::{champ_du_motif, motif_de_la_fiche, taxe_apprentissage_non_due, CodeTaxe, MILLESIME_ASSOCIATIONS_REDEVABLES, MNATA_ASSOCIATIONS};
use droit::fiche::{MotifNonAssujettissement, Nic};

use documents::taxe_sur_les_salaires::{assiette_d_une_paie_du_mois, fractions_majorees, taxe_sur_les_salaires_de_la_fiche};
use socle::echec::R;
use socle::mois::{Annee, Mois};
use socle::grandeurs::{Effectif, Montant, Taux};

/// Un bloc S21.G00.44 : le code taxe (44.001) et, s'il y en a un, le montant (44.002). Le millesime (44.003) est
/// l'annee de la DSN de decembre.
#[derive(Debug, Clone, PartialEq)]
pub struct Bloc44 {
    pub code: CodeTaxe,
    pub montant: Option<Montant>,
    /// Le motif de non-assujettissement a la taxe d'apprentissage (44.004, table MNATA), pour un 002 seulement.
    pub motif: Option<MotifNonAssujettissement>,
}

/// La taxe d'apprentissage au bordereau (table des CTP de l'Urssaf) : la part principale hors Alsace-Moselle (992,
/// 0,59 %) et celle des etablissements du Bas-Rhin, du Haut-Rhin et de la Moselle (993, 0,44 % ; code du travail
/// L. 6241-1-1, II).
pub(crate) const CTP_TAXE_APPRENTISSAGE: [CodeCtp; 2] = [CodeCtp::du_moteur("992"), CodeCtp::du_moteur("993")];
/// La formation professionnelle au bordereau : intermittents (983), moins de onze salaries (959), onze et plus (971).
const CTP_FORMATION: [CodeCtp; 3] = [CodeCtp::du_moteur("983"), CodeCtp::du_moteur("959"), CodeCtp::du_moteur("971")];

// ------------------------------------------------------------ les mois de l'annee

// L'ANNEE SE COMPTE ENTIERE (`dsn::paies_de_l_annee` : les paies d'ici et celles que l'ancien logiciel a versees, mois
// par mois, avec celles qui sont mises de cote) : les textes comptent ce qui a ete verse dans l'annee, quel que soit le
// logiciel qui l'a calcule (la taxe sur les salaires, « l'ensemble des rémunérations versées par l'entreprise à ce
// salarié », BOFiP BOI-TPS-TS-30, § 110 ; la PEEC, « le montant des salaires payés par les employeurs au cours de l'année
// civile », BOI-TPS-PEEC-20, § 1 ; extraits dans `atelier/reference/sources/bofip/BOI-TPS-TS-30-et-PEEC-extrait-bloc-44.md` ;
// la CPF-CDD, les titulaires d'un CDD de l'annee, L. 6331-6).

/// Le refus d'un montant de l'annee qu'une paie mise de cote (`etats::PaieDeCote`) changerait sans qu'il puisse la
/// compter : il la nomme, avec le geste qui la range (sa phrase). `None` : le montant se compte. Une reprise que la paie
/// d'ici paie aussi (`PaieDeCote::comptee_ici`) ne change rien : la paie d'ici fait foi, et les etats la disent. Une
/// reprise dont seule la nature reste a dire porte ses chiffres (`PaieDeCote::chiffres`) : le montant, que la nature ne
/// change pas, la compte avec eux.
fn refus_de_cote(annee: &[(Mois, Vec<PaieDuMois>, Vec<PaieDeCote>)], an: Annee, quoi: &str) -> Option<socle::echec::Echec> {
    let d = annee.iter().flat_map(|(_, _, d)| d).find(|d| !d.comptee_ici() && d.chiffres().is_none())?;
    Some(socle::refus!(
        "DSN de décembre {}, bloc S21.G00.44 (assujettissement fiscal), {} : il compte l'année entière, et {} Rien n'est écrit.",
        an,
        quoi,
        d.phrase()
    ))
}

/// Le refus d'un montant de l'annee (`quoi`) qu'une paie reprise de `mois` empeche de compter : ni ses pieces ni la
/// compagnie ne disent son salaire brut. Il nomme le geste qui le donne, tel que la personne le voit
/// (`engagement::importe::OU_DONNER_LE_BRUT`).
fn sans_brut(an: Annee, quoi: &str, mois: Mois, qui: &str) -> socle::echec::Echec {
    socle::refus!(
        "DSN de décembre {}, bloc S21.G00.44 (assujettissement fiscal), {} : la paie de {} du contrat {}, reprise de l'ancien \
logiciel, ne dit pas son salaire brut ; l'assiette de l'année ne se compte pas sans lui. Le donner : {}. Rien n'est écrit.",
        an,
        quoi,
        mois.libelle(socle::mois::Graphie::Accentuee),
        qui,
        engagement::importe::OU_DONNER_LE_BRUT
    )
}

// ------------------------------------------------------------ la contribution CPF-CDD

fn qui(p: &PaieDuMois) -> String {
    engagement::numeros::le_contrat(p.engagement().numero.as_ref(), &p.salarie().id)
}

/// L'etablissement a-t-il eu dans l'annee un contrat soumis a la contribution CPF-CDD ? Un seul contrat qui l'ouvre
/// suffit : ce qu'un autre contrat ne dit pas (son motif, sa nature) ne change plus rien, et ne bloque donc rien. Sans
/// contrat qui l'ouvre, le premier contrat qui ne se juge pas refuse en le disant ; puis une paie reprise mise de cote dont
/// la nature reste a dire (son contrat pourrait l'ouvrir). Une reprise mise de cote parce qu'une paie d'ici paie le meme
/// contrat le meme mois (`PayeeDeuxFois`) ne compte pas : ce contrat est juge par la paie d'ici. Seul se tait ce qui
/// manque a la compagnie (le motif d'un CDD, `cpf_cdd::Jugement::MotifADire`) ; un defaut ou une panne remonte, qu'un
/// autre contrat ouvre ou non la contribution.
fn cpf_cdd(annee: &[(Mois, Vec<PaieDuMois>, Vec<PaieDeCote>)], an: Annee) -> R<bool> {
    use droit::cpf_cdd::Jugement;
    let mut ne_se_juge_pas = None;
    let mut ouverte = false;
    for p in annee.iter().flat_map(|(_, ps, _)| ps) {
        match droit::cpf_cdd::juger(p.engagement().nature, p.engagement().motif_recours, &qui(p))? {
            Jugement::Ouvre => ouverte = true,
            Jugement::NOuvrePas => {}
            Jugement::MotifADire(e) => {
                ne_se_juge_pas.get_or_insert(e);
            }
        }
    }
    if ouverte {
        return Ok(true);
    }
    if let Some(e) = ne_se_juge_pas {
        return Err(e);
    }
    let a_dire = annee.iter().flat_map(|(_, _, d)| d).find(|d| !d.comptee_ici());
    if let Some(d) = a_dire {
        return Err(socle::refus!(
            "DSN de décembre {}, bloc S21.G00.44 (assujettissement fiscal), contribution CPF-CDD : aucun autre contrat de l'année ne \
l'ouvre, et {} Rien n'est écrit.",
            an,
            d.phrase()
        ));
    }
    Ok(false)
}

// ------------------------------------------------------------ les assiettes de l'annee

/// La taxe sur les salaires de l'etablissement : les assiettes au taux normal, au premier et au second taux majore,
/// la part assujettie appliquee a chacune (CGI art. 231, 1 et 2 bis ; BOFiP BOI-TPS-TS-30, § 240 : « en appliquant le
/// rapport d'assujettissement [...] à chacune des fractions des rémunérations individuelles passibles des taux
/// majorés »).
///
/// Une paie reprise d'un ancien logiciel compte par l'assiette que l'import donne (`assiette_d_une_paie_du_mois`), comme
/// dans l'etat « taxe sur les salaires » ; une reprise dont seule la nature reste a dire, par ses chiffres
/// (`PaieDeCote::chiffres`, `assiette_d_une_reprise`) : l'assiette ne depend pas de la nature du contrat. Une reprise
/// dont ni les pieces ni la compagnie ne disent le brut fait refuser le bloc en la nommant, avec le geste qui le donne :
/// l'assiette de l'annee ne se compte pas sans elle.
fn assiettes_taxe_sur_les_salaires(annee: &[(Mois, Vec<PaieDuMois>, Vec<PaieDeCote>)], bar: &droit::forme_bareme::Pile, pct: Taux, an: Annee) -> R<(Montant, Montant, Montant)> {
    let ts = bar.taxe_sur_les_salaires.as_ref().ok_or_else(|| {
        socle::echec::cle(
            "Le barème de l'année ne porte pas la taxe sur les salaires : ses seuils se lisent sur la notice 2501-SD de l'année ; le signaler au développeur.",
            "taxe_sur_les_salaires.seuil_1",
        )
    })?;
    let (s1, s2) = (ts.seuil_1, ts.seuil_2);
    let mut par_salarie: BTreeMap<String, Montant> = BTreeMap::new();
    for (m, ps, de_cote) in annee {
        // Un engagement valide sans ligne ne paie rien ; une paie reprise dont aucune ligne n'est rattachee a pourtant son brut.
        for p in ps.iter().filter(|p| p.importee().is_some() || !p.sans_paie()) {
            let Some(assiette) = assiette_d_une_paie_du_mois(p, bar)? else {
                return Err(sans_brut(an, "taxe sur les salaires", *m, &qui(p)));
            };
            *par_salarie.entry(p.salarie().id.to_string()).or_insert(Montant::ZERO) += assiette;
        }
        for d in de_cote.iter().filter(|d| !d.comptee_ici()) {
            let Some(c) = d.chiffres() else { continue };
            let Some(assiette) = documents::taxe_sur_les_salaires::assiette_d_une_reprise(c.brut, c.base_csg, bar) else {
                return Err(sans_brut(an, "taxe sur les salaires", *m, &d.qui));
            };
            let salarie = d.salarie.as_ref().ok_or_else(|| socle::fichiers::absent("salarie"))?;
            *par_salarie.entry(salarie.to_string()).or_insert(Montant::ZERO) += assiette;
        }
    }
    let (mut normal, mut premier, mut second) = (Montant::ZERO, Montant::ZERO, Montant::ZERO);
    for b in par_salarie.values() {
        let (f1, f2) = fractions_majorees(*b, s1, s2);
        normal += *b;
        premier += f1;
        second += f2;
    }
    let part = |x: Montant| x.fois_taux(pct).au_centime();
    Ok((part(normal), part(premier), part(second)))
}

/// L'assiette de la PEEC de l'etablissement : les remunerations de l'annee qui servent de base aux cotisations de
/// securite sociale, la base 03 de chaque contrat (celle que la DSN de chaque mois a declaree ou declare ; d'une paie
/// reprise, celle que ses pieces disent, `dsn::base_declaree_importee`, comme le FCAP-SVP lit sa base 02 ; d'une reprise
/// dont seule la nature reste a dire, celle de ses chiffres, `ChiffresDUneReprise::assiette_peec`). Une reprise qui ne la
/// dit pas, ni son brut, fait refuser le bloc en nommant la paie et le geste qui donne son brut.
fn assiette_peec(ctx: &Contexte, ent: &droit::fiche::ChampsEntreprise, orgs: &droit::organismes::Organismes, nic: &Nic, annee: &[(Mois, Vec<PaieDuMois>, Vec<PaieDeCote>)], an: Annee) -> R<Montant> {
    const PEEC: &str = "participation des employeurs à l'effort de construction";
    let deplafonnee = droit::base_assujettie::BaseAssujettie::BruteDeplafonnee;
    let mut total = Montant::ZERO;
    for (mois, ps, de_cote) in annee {
        for d in de_cote.iter().filter(|d| !d.comptee_ici()) {
            let Some(c) = d.chiffres() else { continue };
            total += c.assiette_peec().ok_or_else(|| sans_brut(an, PEEC, *mois, &d.qui))?;
        }
        if ps.is_empty() {
            continue;
        }
        let bar = crate::dsn::bar_du(ctx, ent, orgs, nic, *mois)?;
        for q in ps {
            match q {
                // Les periodes elementaires d'un mois decoupe : chacune a sa base 03.
                PaieDuMois::Validee(v) => {
                    for p in v.elementaires() {
                        if let Some(c) = crate::dsn::cotisations(p, &bar)?.into_iter().find(|c| c.bloc78 == deplafonnee) {
                            total += c.base78;
                        }
                    }
                }
                PaieDuMois::Importee(i) => {
                    // La base 03 que ses pieces disent ; sinon son brut, « le montant des salaires payés » (comme
                    // `ChiffresDUneReprise::assiette_peec`).
                    let Some(base) = crate::dsn::base_declaree_importee(i, &bar, deplafonnee)?.or(i.brut) else {
                        return Err(sans_brut(an, PEEC, *mois, &qui(q)));
                    };
                    total += base;
                }
            }
        }
    }
    Ok(total.au_centime())
}

// ------------------------------------------------------------ le bloc

fn effectif_atteint(ctx: &Contexte, seuil: Effectif, annee_paie: Annee, quoi: &str) -> R<bool> {
    ctx.effectif()?.atteint(seuil, annee_paie).map_err(|m| m.reformuler(|m| format!("Bloc S21.G00.44 (assujettissement fiscal), {} : {}", quoi, m)))
}

/// Les CTP du bordereau (`ctp_urssaf` du fichier des organismes), sans ceux de la taxe d'apprentissage (992, 993) quand
/// elle n'est pas due (`non_due` : `taxe_apprentissage_non_due_au_mois` pour le bordereau d'un mois,
/// `taxe_apprentissage_non_due` pour le bloc 44 d'un millesime).
pub fn ctp_sans_la_taxe_non_due(ctps: Vec<droit::organismes::Ctp>, non_due: bool) -> Vec<droit::organismes::Ctp> {
    if !non_due {
        return ctps;
    }
    ctps.into_iter().filter(|c| !CTP_TAXE_APPRENTISSAGE.contains(&c.code)).collect()
}

/// Le bloc de la taxe d'apprentissage : 001 si le bordereau la paie (CTP 992 ou 993), 002 et son motif MNATA (44.004)
/// sinon, le motif lu dans la fiche entreprise. `ctp` : les codes du bordereau, deja sans la taxe quand le motif vaut
/// (`ctp_sans_la_taxe_non_due`). Un motif hors de la table, le motif 007 a partir du millesime 2026, une fiche qui dit
/// un motif quand le bordereau paie la taxe (garde-fou : `blocs` lui donne un bordereau qui ne la paie plus) : refus.
fn taxe_d_apprentissage(ent: &droit::fiche::ChampsEntreprise, ctp: &[CodeCtp], an: Annee) -> R<Bloc44> {
    let paye = ctp.iter().any(|c| CTP_TAXE_APPRENTISSAGE.contains(c));
    let champ = champ_du_motif();
    let motif = motif_de_la_fiche(ent).map_err(|e| e.reformuler(|e| format!("DSN de decembre {} : {}", an, e)))?;
    let Some((code, libelle)) = motif else {
        if paye {
            return Ok(Bloc44 { code: CodeTaxe::TaxeApprentissage, montant: None, motif: None });
        }
        return Err(socle::echec::cle(format!(
            "DSN de décembre {} : la table des cotisations livrée avec le logiciel \
ne paie pas la taxe d'apprentissage (ni CTP {} ni CTP {}), et le bloc S21.G00.44 déclare donc « 002 - Non \
assujettissement », qui exige son motif (S21.G00.44.004, table MNATA de la norme). La fiche ne le dit pas : {}. Si la \
compagnie doit la taxe (code du travail L. 6241-1), c'est la table livrée qui est en défaut : aucune saisie de la \
compagnie ne la corrige. Rien n'est écrit.",
            an, CTP_TAXE_APPRENTISSAGE[0], CTP_TAXE_APPRENTISSAGE[1], champ
        ), "ctp_urssaf"));
    };
    if code == MNATA_ASSOCIATIONS && an >= MILLESIME_ASSOCIATIONS_REDEVABLES {
        return Err(socle::refus!(
            "DSN de decembre {} : la fiche dit la compagnie non assujettie a la taxe d'apprentissage au motif {} « {} ». \
Depuis le 21/02/2026, le code du travail (L. 6241-1, I) dit qu'« en sont également redevables les associations [...] à \
activités non lucratives » : pour le millesime {}, l'association la doit. Effacer le motif ({}) : le bordereau la paie alors de lui-même. \
Rien n'est écrit.",
            an, code, libelle, an, champ
        ));
    }
    if paye {
        return Err(socle::echec::cle(format!(
            "DSN de decembre {} : la fiche dit la compagnie non assujettie a la taxe d'apprentissage (motif MNATA {}), et le \
bordereau la paie (CTP {} ou {} de la table livrée). L'un des deux est faux : {}, \
ou la table livrée. Rien n'est écrit.",
            an, code, CTP_TAXE_APPRENTISSAGE[0], CTP_TAXE_APPRENTISSAGE[1], champ
        ), "ctp_urssaf"));
    }
    Ok(Bloc44 { code: CodeTaxe::NonTaxeApprentissage, montant: None, motif: Some(code) })
}

/// Les blocs S21.G00.44 de la DSN mensuelle de `mois` pour l'etablissement `nic`, dans l'ordre des codes : aucun hors de
/// decembre (la norme ne les demande qu'une fois l'an, « au plus tard » en decembre ; le moteur ne connait pas la
/// cessation d'activite, seul autre cas de la p. 58). `ent` : la fiche entreprise ; `ent_e` : vue depuis
/// l'etablissement ; `bar` : le bareme du mois pour l'etablissement ; `paies` : celles que la DSN declare.
pub fn blocs(
    ctx: &Contexte, ent: &droit::fiche::ChampsEntreprise, ent_e: &droit::fiche::ChampsEntreprise, orgs: &droit::organismes::Organismes, bar: &droit::forme_bareme::Pile, nic: &Nic, mois: Mois, paies: &[Paie], departs: &engagement::departs::Departs,
) -> R<Vec<Bloc44>> {
    if mois.numero() != 12 {
        return Ok(Vec::new());
    }
    let an = mois.annee();
    // Le bordereau que la DSN ecrit : sans la taxe d'apprentissage quand la fiche dit un motif qui vaut (R12).
    let ctp: Vec<CodeCtp> =
        ctp_sans_la_taxe_non_due(orgs.ctp_urssaf().to_vec(), taxe_apprentissage_non_due(ent, an)?).into_iter().map(|c| c.code).collect();
    let mut out = Vec::new();

    // La taxe d'apprentissage : ce que le bordereau paie ; sinon 002 et le motif que la fiche dit.
    out.push(taxe_d_apprentissage(ent, &ctp, an)?);

    // La contribution supplementaire : L. 6242-1, I, ne la fait devoir qu'a 250 salaries et plus, l'effectif de l'annee
    // du millesime (V), regle des cinq ans comprise. Un grand seuil : sans la case des cinquante salaries, 004 sans rien lire.
    let csa = if effectif_atteint(ctx, Effectif::personnes(250), an.suivante()?,"contribution supplementaire a l'apprentissage")? { CodeTaxe::ContributionSupplementaireApprentissage } else { CodeTaxe::NonContributionSupplementaireApprentissage };
    out.push(Bloc44 { code: csa, montant: None, motif: None });

    // Ce qui demande les montants de l'annee : la taxe sur les salaires et la PEEC.
    let ts = taxe_sur_les_salaires_de_la_fiche(ent).map_err(|m| m.reformuler(|m| format!("DSN de decembre {}, bloc S21.G00.44 : {} Rien n'est ecrit.", an, m)))?;
    if ts.is_some() {
        if let Some(cp) = ent_e.code_postal.portee().filter(|cp| cp.starts_with("97") || cp.starts_with("98")) {
            return Err(socle::refus!(
                "DSN de decembre {} : l'etablissement {} est outre-mer (code postal {}), ou la taxe sur les salaires a un taux \
unique et pas de taux majores (CGI art. 231, 2 bis et 5). Le moteur ne connait que le bareme de metropole et n'ecrit \
pas son assiette. Rien n'est ecrit.",
                an, nic, cp
            ));
        }
    }
    // L'effectif est celui de l'annee du millesime, comme pour la contribution supplementaire : la PEEC declaree ici est
    // assise sur les salaires de cette annee-la et s'investit l'annee d'apres (BOFiP BOI-TPS-PEEC-20, § 10), et L. 313-1
    // renvoie a L. 130-1 CSS, qui retient l'effectif de l'annee civile precedant l'obligation (INFERENCE).
    let peec = effectif_atteint(ctx, Effectif::personnes(50), an.suivante()?,"participation des employeurs a l'effort de construction")?;
    // Les paies de l'annee de l'etablissement : les montants de la PEEC et de la taxe sur les salaires, les contrats de la
    // CPF-CDD. Une paie mise de cote ne bloque que ce qu'elle peut changer : un montant de l'annee, ou la CPF-CDD
    // qu'aucun autre contrat n'ouvre (`cpf_cdd`).
    let annee = crate::dsn::paies_de_l_annee(ctx, an, nic, Some((mois, paies)), departs, &engagement::etats::toutes_les_reprises)?;

    // La PEEC : CCH L. 313-1, cinquante salaries.
    out.push(if peec {
        if let Some(refus) = refus_de_cote(&annee, an, "participation des employeurs à l'effort de construction") {
            return Err(refus);
        }
        Bloc44 { code: CodeTaxe::Peec, montant: Some(assiette_peec(ctx, ent, orgs, nic, &annee, an)?), motif: None }
    } else {
        Bloc44 { code: CodeTaxe::NonPeec, montant: None, motif: None }
    });

    // La formation professionnelle : ce que le bordereau paie.
    let formation = if ctp.iter().any(|c| CTP_FORMATION.contains(c)) { CodeTaxe::FormationProfessionnelle } else { CodeTaxe::NonFormationProfessionnelle };
    out.push(Bloc44 { code: formation, montant: None, motif: None });

    // La taxe sur les salaires : ce que la fiche dit, les assiettes de l'annee.
    let mut majorees = Vec::new();
    match ts {
        None => out.push(Bloc44 { code: CodeTaxe::NonTaxeSurLesSalaires, montant: None, motif: None }),
        Some(pct) => {
            if let Some(refus) = refus_de_cote(&annee, an, "taxe sur les salaires") {
                return Err(refus);
            }
            let (normal, premier, second) = assiettes_taxe_sur_les_salaires(&annee, bar, pct, an)?;
            out.push(Bloc44 { code: CodeTaxe::TaxeSurLesSalaires, montant: Some(normal), motif: None });
            if premier > Montant::ZERO {
                majorees.push(Bloc44 { code: CodeTaxe::TaxeSurLesSalairesAuPremierTaux, montant: Some(premier), motif: None });
            }
            if second > Montant::ZERO {
                majorees.push(Bloc44 { code: CodeTaxe::TaxeSurLesSalairesAuDeuxiemeTaux, montant: Some(second), motif: None });
            }
        }
    }

    // La contribution CPF-CDD : les contrats de l'annee.
    let cpf = if cpf_cdd(&annee, an)? { CodeTaxe::CpfCdd } else { CodeTaxe::NonCpfCdd };
    out.push(Bloc44 { code: cpf, montant: None, motif: None });
    out.extend(majorees);
    Ok(out)
}

#[cfg(test)]
mod tests {
    #[test]
    fn la_fiche_propose_les_motifs_de_la_table_mnata_livree() {
        let motifs = droit::apprentissage::motifs_mnata().unwrap();
        assert_eq!(motifs.len(), 19);
        assert_eq!(motifs.iter().find(|(c, _)| c.as_str() == "007").map(|(_, l)| l.as_str()), Some("Associations sans but lucratif"));
        let champ = crate::champs::champ(droit::fiche::NomDeFiche::Entreprise, droit::apprentissage::CHAMP_MOTIF_TAXE_APPRENTISSAGE).unwrap().unwrap();
        let choix: Vec<String> = champ.choix.iter().map(|c| c.to_string()).filter(|c| !c.is_empty()).collect();
        assert_eq!(choix, motifs.iter().map(|(c, _)| c.to_string()).collect::<Vec<_>>());
    }
}
