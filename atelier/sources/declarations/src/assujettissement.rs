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
use engagement::etats::PaieDuMois;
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

/// LES PAIES DE `m` REPRISES D'UN ANCIEN LOGICIEL, pour l'etablissement `nic`, dans les mots du moteur
/// (`engagement::importe::paies_du_mois`). L'ANNEE SE COMPTE ENTIERE : les textes comptent ce qui a ete verse dans
/// l'annee, quel que soit le logiciel qui l'a calcule (la taxe sur les salaires, « l'ensemble des rémunérations versées
/// par l'entreprise à ce salarié », BOFiP BOI-TPS-TS-30, § 110 ; la PEEC, « le montant des salaires payés par les
/// employeurs au cours de l'année civile », BOI-TPS-PEEC-20, § 1 ; extraits dans
/// `atelier/reference/sources/bofip/BOI-TPS-TS-30-et-PEEC-extrait-bloc-44.md` ; la CPF-CDD, les titulaires d'un CDD de
/// l'annee, L. 6331-6). Une paie reprise dont la nature reste a dire (`etats::PaieDeCote`) ne se range sous aucune : ni
/// son montant ni son contrat ne se comptent sans elle, et le bloc refuse en la nommant.
fn reprises_du_mois(ctx: &Contexte, ent: &droit::fiche::ChampsEntreprise, nic: &Nic, m: Mois) -> R<Vec<PaieDuMois>> {
    let (rangees, de_cote) = engagement::importe::paies_du_mois(ctx, m)?;
    if let Some(d) = de_cote.first() {
        return Err(socle::refus!(
            "DSN de décembre {}, bloc S21.G00.44 (assujettissement fiscal) : il compte l'année entière, et {} Rien n'est écrit.",
            m.annee(),
            d.phrase()
        ));
    }
    let mut out = Vec::new();
    for p in rangees {
        if droit::bareme::etablissement_de(ent, &p.salarie)? == *nic {
            out.push(PaieDuMois::Importee(p));
        }
    }
    Ok(out)
}

/// Les paies de l'annee de la DSN, pour l'etablissement `nic`, mois par mois : celles du mois de la DSN (`paies`,
/// celles qu'elle declare) ; d'un autre mois saisi, ses paies declarees (`dsn::paies_declarees_du_mois`) ; et, de chaque
/// mois, celles que l'ancien logiciel a versees (`reprises_du_mois`). C'est ce que lisent les montants de l'annee (la
/// taxe sur les salaires, la PEEC). UNE PAIE NE SE COMPTE PAS DEUX FOIS : une paie reprise et une paie d'ici du meme
/// contrat le meme mois refusent, en nommant le mois et le contrat (comme `etats::paies_du_salarie`).
fn paies_de_l_annee(ctx: &Contexte, ent: &droit::fiche::ChampsEntreprise, nic: &Nic, mois: Mois, paies: &[Paie], departs: &engagement::departs::Departs) -> R<Vec<(Mois, Vec<PaieDuMois>)>> {
    let mut out = Vec::new();
    for m in mois.annee().les_mois() {
        let ici = if m == mois {
            paies.to_vec()
        } else if engagement::stock::a_une_saisie(&ctx.racine, m)? {
            crate::dsn::paies_declarees_du_mois(ctx, m, Some(nic), departs).map_err(|e| e.reformuler(|e| format!("{} : {}", m, e)))?
        } else {
            Vec::new()
        };
        let reprises = reprises_du_mois(ctx, ent, nic, m)?;
        for r in &reprises {
            if let Some(n) = r.engagement().numero.as_ref().filter(|n| ici.iter().any(|p| p.engagement.numero.as_ref() == Some(*n))) {
                return Err(socle::refus!(
                    "DSN de décembre {}, bloc S21.G00.44 (assujettissement fiscal) : le contrat {} est payé en {} deux fois, par \
l'ancien logiciel, dont la paie de ce mois est reprise, et par une paie validée ici ; l'année le compterait deux fois. Un \
mois que l'ancien logiciel a payé ne se paie pas ici. Rien n'est écrit.",
                    m.annee(),
                    n,
                    m.libelle(socle::mois::Graphie::Accentuee)
                ));
            }
        }
        let mut du_mois: Vec<PaieDuMois> = ici.into_iter().map(PaieDuMois::Validee).collect();
        du_mois.extend(reprises);
        if !du_mois.is_empty() {
            out.push((m, du_mois));
        }
    }
    Ok(out)
}

/// Les contrats de l'annee de la DSN, pour l'etablissement `nic` : les paies du mois de la DSN, les contrats valides
/// des autres mois (`dsn::contrats_du_mois`) et ceux que l'ancien logiciel a payes (`reprises_du_mois`), dont seuls
/// comptent nature, dispositif et motif. C'est ce que lit la contribution CPF-CDD quand l'annee n'a besoin d'aucun montant.
fn contrats_de_l_annee(ctx: &Contexte, ent: &droit::fiche::ChampsEntreprise, nic: &Nic, mois: Mois, paies: &[Paie], departs: &engagement::departs::Departs) -> R<Vec<PaieDuMois>> {
    let mut out = Vec::new();
    for m in mois.annee().les_mois() {
        if m == mois {
            out.extend(paies.iter().cloned().map(PaieDuMois::Validee));
        } else if engagement::stock::a_une_saisie(&ctx.racine, m)? {
            for p in crate::dsn::contrats_du_mois(ctx, m, departs)? {
                if droit::bareme::etablissement_de(ent, &p.salarie)? == *nic {
                    out.push(PaieDuMois::Validee(p));
                }
            }
        }
        out.extend(reprises_du_mois(ctx, ent, nic, m)?);
    }
    Ok(out)
}

// ------------------------------------------------------------ la contribution CPF-CDD

fn qui(p: &PaieDuMois) -> String {
    engagement::numeros::le_contrat(p.engagement().numero.as_ref(), &p.salarie().id)
}

fn cpf_cdd<'a>(contrats: impl Iterator<Item = &'a PaieDuMois>) -> R<bool> {
    let mut soumis = false;
    for p in contrats {
        soumis |= droit::cpf_cdd::ouvre_cpf_cdd(p.engagement().nature, p.engagement().motif_recours, &qui(p))?;
    }
    Ok(soumis)
}

// ------------------------------------------------------------ les assiettes de l'annee

/// La taxe sur les salaires de l'etablissement : les assiettes au taux normal, au premier et au second taux majore,
/// la part assujettie appliquee a chacune (CGI art. 231, 1 et 2 bis ; BOFiP BOI-TPS-TS-30, § 240 : « en appliquant le
/// rapport d'assujettissement [...] à chacune des fractions des rémunérations individuelles passibles des taux
/// majorés »).
///
/// Une paie reprise d'un ancien logiciel compte par l'assiette que l'import donne (`assiette_d_une_paie_du_mois`), comme
/// dans l'etat « taxe sur les salaires » ; ses pieces qui taisent son brut ou son assiette de la CSG font refuser le bloc
/// en la nommant : l'assiette de l'annee ne se compte pas sans elle.
fn assiettes_taxe_sur_les_salaires(annee: &[(Mois, Vec<PaieDuMois>)], bar: &droit::forme_bareme::Pile, pct: Taux) -> R<(Montant, Montant, Montant)> {
    let ts = bar.taxe_sur_les_salaires.as_ref().ok_or_else(|| {
        socle::echec::cle(
            "Le barème de l'année ne porte pas la taxe sur les salaires : ses seuils se lisent sur la notice 2501-SD de l'année ; le signaler au développeur.",
            "taxe_sur_les_salaires.seuil_1",
        )
    })?;
    let (s1, s2) = (ts.seuil_1, ts.seuil_2);
    let mut par_salarie: BTreeMap<String, Montant> = BTreeMap::new();
    for (m, ps) in annee {
        // Un engagement valide sans ligne ne paie rien ; une paie reprise dont aucune ligne n'est rattachee a pourtant son brut.
        for p in ps.iter().filter(|p| p.importee().is_some() || !p.sans_paie()) {
            let Some(assiette) = assiette_d_une_paie_du_mois(p, bar)? else {
                return Err(socle::refus!(
                    "DSN de décembre {}, bloc S21.G00.44, taxe sur les salaires : la paie de {} du contrat {}, reprise de l'ancien \
logiciel, ne dit pas son brut ou son assiette de la CSG ; l'assiette de l'année ne se compte pas sans elle. Rien n'est écrit.",
                    m.annee(),
                    m.libelle(socle::mois::Graphie::Accentuee),
                    qui(p)
                ));
            };
            *par_salarie.entry(p.salarie().id.to_string()).or_insert(Montant::ZERO) += assiette;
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
/// reprise, celle que ses pieces disent, `dsn::base_declaree_importee`, comme le FCAP-SVP lit sa base 02). Des pieces qui
/// la taisent font refuser le bloc en nommant la paie.
fn assiette_peec(ctx: &Contexte, ent: &droit::fiche::ChampsEntreprise, orgs: &droit::organismes::Organismes, nic: &Nic, annee: &[(Mois, Vec<PaieDuMois>)]) -> R<Montant> {
    let deplafonnee = droit::base_assujettie::BaseAssujettie::BruteDeplafonnee;
    let mut total = Montant::ZERO;
    for (mois, ps) in annee {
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
                    let Some(base) = crate::dsn::base_declaree_importee(i, &bar, deplafonnee)? else {
                        return Err(socle::refus!(
                            "DSN de décembre {}, bloc S21.G00.44, participation des employeurs à l'effort de construction : la paie \
de {} du contrat {}, reprise de l'ancien logiciel, ne dit pas son assiette brute déplafonnée ; l'assiette de l'année ne se \
compte pas sans elle. Rien n'est écrit.",
                            mois.annee(),
                            mois.libelle(socle::mois::Graphie::Accentuee),
                            qui(q)
                        ));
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
    // Les paies de l'annee, quand la PEEC ou la taxe sur les salaires demandent ses montants.
    let payees = if ts.is_some() || peec { Some(paies_de_l_annee(ctx, ent, nic, mois, paies, departs)?) } else { None };

    // La PEEC : CCH L. 313-1, cinquante salaries.
    out.push(match payees.as_deref().filter(|_| peec) {
        Some(annee) => Bloc44 { code: CodeTaxe::Peec, montant: Some(assiette_peec(ctx, ent, orgs, nic, annee)?), motif: None },
        None => Bloc44 { code: CodeTaxe::NonPeec, montant: None, motif: None },
    });

    // La formation professionnelle : ce que le bordereau paie.
    let formation = if ctp.iter().any(|c| CTP_FORMATION.contains(c)) { CodeTaxe::FormationProfessionnelle } else { CodeTaxe::NonFormationProfessionnelle };
    out.push(Bloc44 { code: formation, montant: None, motif: None });

    // La taxe sur les salaires : ce que la fiche dit, les assiettes de l'annee.
    let mut majorees = Vec::new();
    match ts.zip(payees.as_deref()) {
        None => out.push(Bloc44 { code: CodeTaxe::NonTaxeSurLesSalaires, montant: None, motif: None }),
        Some((pct, annee)) => {
            let (normal, premier, second) = assiettes_taxe_sur_les_salaires(annee, bar, pct)?;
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
    let soumis = match &payees {
        Some(annee) => cpf_cdd(annee.iter().flat_map(|(_, ps)| ps))?,
        None => cpf_cdd(contrats_de_l_annee(ctx, ent, nic, mois, paies, departs)?.iter())?,
    };
    let cpf = if soumis { CodeTaxe::CpfCdd } else { CodeTaxe::NonCpfCdd };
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
