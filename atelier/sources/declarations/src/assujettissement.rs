use droit::fiche::Lue as _;
use std::collections::BTreeMap;

use engagement::calcul::Paie;
use crate::dsn::MoisDeLAnnee;
use droit::contexte::Contexte;
use droit::organismes::CodeCtp;
use droit::apprentissage::{champ_du_motif, motif_de_la_fiche, taxe_apprentissage_non_due, CodeTaxe};
use droit::fiche::{MotifNonAssujettissement, Nic};

use documents::taxe_sur_les_salaires::{assiette_avec_les_rappels, taxe_sur_les_salaires_de_la_fiche};
use socle::echec::R;
use socle::mois::{Annee, Mois};
use socle::grandeurs::{Effectif, Montant, Taux};

/// Un bloc S21.G00.44 : le code taxe (44.001) et, s'il y en a un, le montant (44.002). Le millesime (44.003) est
/// l'annee que la DSN declare.
#[derive(Debug, Clone, PartialEq)]
pub struct Bloc44 {
    pub code: CodeTaxe,
    pub montant: Option<Montant>,
    /// Le motif de non-assujettissement a la taxe d'apprentissage (44.004, table MNATA), pour un 002 seulement.
    pub motif: Option<MotifNonAssujettissement>,
}

// ------------------------------------------------------------ les mois de l'annee

// L'ANNEE SE COMPTE ENTIERE (`dsn::paies_de_l_annee` : les paies d'ici et celles que l'ancien logiciel a versees, mois
// par mois, avec celles qui sont mises de cote) : les textes comptent ce qui a ete verse dans l'annee, quel que soit le
// logiciel qui l'a calcule (la taxe sur les salaires, « l'ensemble des rémunérations versées par l'entreprise à ce
// salarié », BOFiP BOI-TPS-TS-30, § 110 ; la PEEC, « le montant des salaires payés par les employeurs au cours de l'année
// civile », BOI-TPS-PEEC-20, § 1 ; extraits dans `atelier/reference/sources/bofip/BOI-TPS-TS-30-et-PEEC-extrait-bloc-44.md` ;
// la CPF-CDD, les titulaires d'un CDD de l'annee, L. 6331-6).

/// Le refus d'un montant de l'annee qu'une paie mise de cote (`etats::PaieDeCote` : une paie d'ici qui ne se calcule
/// pas faute d'une case) changerait sans qu'il puisse la compter : il la nomme, avec le geste qui la range (sa phrase).
/// `None` : le montant se compte. Une reprise que la paie d'ici paie aussi (`PaieDeCote::comptee_ici`) ne change rien :
/// la paie d'ici fait foi, et les etats la disent. Une reprise, rangee ou dont la nature reste a dire, n'est jamais mise
/// de cote ici (`RepriseDeLAnnee`) : chaque montant la compte par ses chiffres.
fn refus_de_cote(annee: &[MoisDeLAnnee], an: Annee, quoi: &str) -> Option<socle::echec::Echec> {
    let d = annee.iter().flat_map(|m| &m.de_cote).find(|d| !d.comptee_ici())?;
    Some(socle::refus!(
        "Taxes de l'année {}, bloc S21.G00.44 (assujettissement fiscal), {} : il compte l'année entière, et {} Rien n'est écrit.",
        an,
        quoi,
        d.phrase()
    ))
}

/// Le refus d'un montant de l'annee (`quoi`) qu'une paie reprise de `mois` empeche de compter : ni ses pieces ni la
/// compagnie ne disent `attendu`. Il nomme le geste qui le donne, tel que la personne le voit
/// (`engagement::importe::OU_DONNER_LE_BRUT`).
fn sans_brut(an: Annee, quoi: &str, mois: Mois, qui: &str, attendu: &str) -> socle::echec::Echec {
    socle::refus!(
        "Taxes de l'année {}, bloc S21.G00.44 (assujettissement fiscal), {} : la paie {} du contrat {}, reprise de l'ancien \
logiciel, ne dit pas {} ; l'assiette de l'année ne se compte pas sans. Donner {} : {}. Rien n'est écrit.",
        an,
        quoi,
        socle::texte::de(&mois.libelle(socle::mois::Graphie::Accentuee)),
        qui,
        attendu,
        attendu,
        engagement::importe::OU_DONNER_LE_BRUT
    )
}

// ------------------------------------------------------------ la contribution CPF-CDD

fn qui(p: &Paie) -> String {
    engagement::numeros::le_contrat(p.engagement.numero.as_ref(), &p.salarie.id)
}

/// L'etablissement a-t-il eu dans l'annee un contrat soumis a la contribution CPF-CDD ? Un seul contrat qui l'ouvre
/// suffit : ce qu'un autre contrat ne dit pas (son motif, sa nature) ne change plus rien, et ne bloque donc rien. Sans
/// contrat qui l'ouvre, le premier contrat qui ne se juge pas refuse en le disant ; puis une paie reprise dont la nature
/// reste a dire (son contrat pourrait l'ouvrir) ; puis une paie d'ici mise de cote. Une reprise mise de cote parce
/// qu'une paie d'ici paie le meme contrat le meme mois (`PayeeDeuxFois`) ne compte pas : ce contrat est juge par la paie
/// d'ici. Seul se tait ce qui manque a la compagnie (le motif d'un CDD, `cpf_cdd::Jugement::MotifADire`) ; un defaut ou
/// une panne remonte, qu'un autre contrat ouvre ou non la contribution.
fn cpf_cdd(annee: &[MoisDeLAnnee], an: Annee) -> R<bool> {
    use droit::cpf_cdd::Jugement;
    let mut ne_se_juge_pas = None;
    let mut nature_a_dire = None;
    let mut ouverte = false;
    for m in annee {
        use droit::cpf_cdd::OuSeDitLeMotif;
        let jugements = m.validees.iter().map(|p| (p.engagement.nature, p.engagement.motif_recours, qui(p), OuSeDitLeMotif::SurLaCarte));
        let mut des_reprises = Vec::new();
        for r in &m.reprises {
            match r.nature {
                Some(n) => des_reprises.push((n, r.motif_recours, r.qui.clone(), OuSeDitLeMotif::DansLaReprise)),
                None => {
                    nature_a_dire.get_or_insert(r);
                }
            }
        }
        for (nature, motif, qui, ou) in jugements.chain(des_reprises) {
            match droit::cpf_cdd::juger(nature, motif, &qui, ou)? {
                Jugement::Ouvre => ouverte = true,
                Jugement::NOuvrePas => {}
                Jugement::MotifADire(e) => {
                    ne_se_juge_pas.get_or_insert(e);
                }
            }
        }
    }
    if ouverte {
        return Ok(true);
    }
    if let Some(e) = ne_se_juge_pas {
        return Err(e);
    }
    if let Some(r) = nature_a_dire {
        return Err(socle::refus!(
            "Taxes de l'année {}, bloc S21.G00.44 (assujettissement fiscal), contribution CPF-CDD : aucun autre contrat de l'année ne \
l'ouvre, et le contrat {} attend sa nature. Dire la nature de son contrat : {}. Rien n'est écrit.",
            an,
            r.qui,
            engagement::importe::OU_DIRE_LE_CONTRAT
        ));
    }
    let a_dire = annee.iter().flat_map(|m| &m.de_cote).find(|d| !d.comptee_ici());
    if let Some(d) = a_dire {
        return Err(socle::refus!(
            "Taxes de l'année {}, bloc S21.G00.44 (assujettissement fiscal), contribution CPF-CDD : aucun autre contrat de l'année ne \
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
/// Une paie reprise d'un ancien logiciel, rangee ou dont la nature reste a dire, compte par ses chiffres
/// (`RepriseDeLAnnee::chiffres`, `assiette_d_une_reprise`), comme dans l'etat « taxe sur les salaires » : l'assiette ne
/// depend pas de la nature du contrat. Une reprise dont ni les pieces ni la compagnie ne disent le brut fait refuser le
/// bloc en la nommant, avec le geste qui le donne : l'assiette de l'annee ne se compte pas sans elle.
fn assiettes_taxe_sur_les_salaires(annee: &[MoisDeLAnnee], bar: &droit::forme_bareme::Pile, pct: Taux, an: Annee) -> R<(Montant, Montant, Montant)> {
    let mut par_salarie: BTreeMap<String, Montant> = BTreeMap::new();
    for m in annee {
        // Un engagement valide sans ligne, et qui ne verse aucun rappel de salaire, ne paie rien ; ses rappels comptent
        // dans l'annee ou ils sont payes (`assiette_avec_les_rappels`).
        for p in m.validees.iter().filter(|p| !p.sans_paie()) {
            *par_salarie.entry(p.salarie.id.to_string()).or_insert(Montant::ZERO) += assiette_avec_les_rappels(p)?;
        }
        for r in &m.reprises {
            let Some(assiette) = documents::taxe_sur_les_salaires::assiette_d_une_reprise(r.chiffres.brut, r.chiffres.base_csg, bar)? else {
                return Err(sans_brut(an, "taxe sur les salaires", m.mois, &r.qui, "son salaire brut"));
            };
            let salarie = r.salarie.as_ref().ok_or_else(|| engagement::carte::manque(engagement::saisie::Champ::Salarie))?;
            *par_salarie.entry(salarie.to_string()).or_insert(Montant::ZERO) += assiette;
        }
    }
    let calculs = droit::grammaire::calculs()?;
    let majores = calculs.taxe_sur_les_salaires.taux_majores(an.premier_jour())?;
    let (mut normal, mut premier, mut second) = (Montant::ZERO, Montant::ZERO, Montant::ZERO);
    for b in par_salarie.values() {
        let (f1, f2) = majores.fractions(*b);
        normal += *b;
        premier += f1;
        second += f2;
    }
    let part = |x: Montant| x.fois_taux(pct).au_centime();
    Ok((part(normal), part(premier), part(second)))
}

/// L'assiette de la PEEC de l'etablissement : les remunerations de l'annee qui servent de base aux cotisations de
/// securite sociale, la base 03 de chaque contrat (celle que la DSN de chaque mois a declaree ou declare ; d'une paie
/// reprise, rangee ou dont la nature reste a dire, celle de ses chiffres, `ChiffresDUneReprise::assiette_securite_sociale`).
/// Une reprise qui ne la dit pas, ni son brut, fait refuser le bloc en nommant la paie et le geste qui donne son brut.
fn assiette_peec(ctx: &Contexte, orgs: &droit::organismes::Organismes, nic: &Nic, annee: &[MoisDeLAnnee], an: Annee) -> R<Montant> {
    const PEEC: &str = "participation des employeurs à l'effort de construction";
    let deplafonnee = droit::base_assujettie::BaseAssujettie::BruteDeplafonnee;
    let mut total = Montant::ZERO;
    let exoneres = engagement::taxe_apprentissage::MoisExoneresDeTaxe::nouveau(ctx);
    for m in annee {
        for r in &m.reprises {
            total += r.chiffres.assiette_securite_sociale().ok_or_else(|| sans_brut(an, PEEC, m.mois, &r.qui, r.chiffres.base_a_donner()))?;
        }
        if m.validees.is_empty() {
            continue;
        }
        let bar = crate::dsn::bar_du(ctx, orgs, nic, m.mois, &exoneres)?;
        // Les periodes elementaires d'un mois decoupe : chacune a sa base 03.
        for p in m.validees.iter().flat_map(|v| v.elementaires()) {
            if let Some(c) = crate::dsn::cotisations(p, &bar)?.into_iter().find(|c| c.bloc78 == deplafonnee) {
                total += c.base78;
            }
        }
    }
    Ok(total.au_centime())
}

// ------------------------------------------------------------ le bloc

fn effectif_atteint(ctx: &Contexte, seuil: socle::valeur_de_texte::Borne<Effectif>, annee_paie: Annee) -> R<bool> {
    ctx.effectif()?.atteint(seuil, annee_paie)
}

/// Les CTP du bordereau (`ctp_urssaf` du fichier des organismes), sans ceux de la taxe d'apprentissage (992, 993) quand
/// elle n'est pas due (`non_due` : `taxe_apprentissage_non_due_au_mois` pour le bordereau d'un mois,
/// `taxe_apprentissage_non_due` pour le bloc 44 d'un millesime).
pub fn ctp_sans_la_taxe_non_due(ctps: Vec<droit::organismes::Ctp>, non_due: bool) -> R<Vec<droit::organismes::Ctp>> {
    if !non_due {
        return Ok(ctps);
    }
    let de_la_taxe = droit::grammaire::calculs()?.mesures.codes_du_bordereau.de_la_taxe_d_apprentissage();
    Ok(ctps.into_iter().filter(|c| !de_la_taxe.contains(&c.code)).collect())
}

/// Le bloc de la taxe d'apprentissage : 001 si le bordereau la paie (CTP 992 ou 993), 002 et son motif MNATA (44.004)
/// sinon, le motif lu dans la fiche Employeur. `ctp` : les codes du bordereau, deja sans la taxe quand le motif vaut
/// (`ctp_sans_la_taxe_non_due`). Un motif hors de la table, le motif 007 a partir du millesime 2026, une fiche qui dit
/// un motif quand le bordereau paie la taxe (garde-fou : `blocs` lui donne un bordereau qui ne la paie plus) : refus.
fn taxe_d_apprentissage(ent: &droit::fiche::ChampsEntreprise, ctp: &[CodeCtp], an: Annee) -> R<Bloc44> {
    let [hors_zone, zone] = droit::grammaire::calculs()?.mesures.codes_du_bordereau.de_la_taxe_d_apprentissage();
    let paye = ctp.iter().any(|c| *c == hors_zone || *c == zone);
    let champ = champ_du_motif();
    let motif = motif_de_la_fiche(ent).map_err(|e| e.reformuler(|e| format!("Taxes de l'année {} : {}", an, e)))?;
    let Some((code, libelle)) = motif else {
        if paye {
            return Ok(Bloc44 { code: CodeTaxe::TaxeApprentissage, montant: None, motif: None });
        }
        return Err(socle::echec::cle(socle::mots!(
            "Taxes de l'année {} : la table des cotisations livrée avec le logiciel \
ne paie pas la taxe d'apprentissage (ni CTP {} ni CTP {}), et le bloc S21.G00.44 déclare donc « 002 - Non \
assujettissement », qui exige son motif (S21.G00.44.004, table MNATA de la norme). La fiche ne le dit pas : {}. Si la \
compagnie doit la taxe, c'est la table livrée qui est en défaut : aucune saisie de la \
compagnie ne la corrige. Rien n'est écrit.",
            an, hors_zone, zone, champ
        ), "ctp_urssaf").selon(&droit::avis::textes()?.associations_redevables));
    };
    let regles = droit::regles::regles()?;
    let depuis = regles.taxe_d_apprentissage_des_associations.depuis;
    if regles.taxe_d_apprentissage_des_associations.motifs.contains(&code) && an >= depuis.annee() {
        return Err(socle::refus!(
            "Taxes de l'année {} : la fiche dit la compagnie non assujettie à la taxe d'apprentissage au motif {} « {} ». \
Depuis {}, une association ou un syndicat la doit aussi : la compagnie la doit pour {}. Effacez le motif ({}) : le bordereau la paie alors de lui-même. \
Rien n'est écrit.",
            an, code, libelle, depuis.libelle(socle::mois::Graphie::Accentuee), an, champ
        ).selon(&droit::avis::textes()?.associations_redevables));
    }
    if paye {
        return Err(socle::echec::cle(socle::mots!(
            "Taxes de l'année {} : la fiche dit la compagnie non assujettie à la taxe d'apprentissage (motif MNATA {}), et le \
bordereau la paie (CTP {} ou {} de la table livrée). L'un des deux est faux : {}, \
ou la table livrée. Rien n'est écrit.",
            an, code, hors_zone, zone, champ
        ), "ctp_urssaf"));
    }
    Ok(Bloc44 { code: CodeTaxe::NonTaxeApprentissage, montant: None, motif: Some(code) })
}

#[allow(clippy::too_many_arguments)]
pub fn blocs(
    ctx: &Contexte, compagnie: &engagement::variables::VariablesDeLaCompagnie, ent: &droit::fiche::ChampsEntreprise, ent_e: &droit::fiche::ChampsEntreprise, orgs: &droit::organismes::Organismes, bar: &droit::forme_bareme::Pile, nic: &Nic, mois: Mois, paies: &[Paie], departs: &engagement::departs::Departs,
) -> R<Vec<Bloc44>> {
    let an = mois.annee();
    let ordinaire = an.mois(droit::grammaire::calculs()?.mesures.declarations_de_l_annee.assujettissement_fiscal.mois);
    if mois != crate::echeance_dsn::mois_de_l_annee_declaree(ctx, ordinaire)? {
        return Ok(Vec::new());
    }
    // Le bordereau que la DSN ecrit : sans la taxe d'apprentissage quand la fiche dit un motif qui vaut (R12).
    let ctp: Vec<CodeCtp> =
        ctp_sans_la_taxe_non_due(orgs.ctp_urssaf().to_vec(), taxe_apprentissage_non_due(ent, an)?)?.into_iter().map(|c| c.code).collect();
    let mut out = Vec::new();

    // La taxe d'apprentissage : ce que le bordereau paie ; sinon 002 et le motif que la fiche dit.
    out.push(taxe_d_apprentissage(ent, &ctp, an)?);

    let csa = if !droit::apprentissage::activite_cessee_en(ent, an) && effectif_atteint(ctx, droit::grammaire::calculs()?.mesures.contribution_supplementaire_a_l_apprentissage.redevables.effectif, an.suivante()?)? { CodeTaxe::ContributionSupplementaireApprentissage } else { CodeTaxe::NonContributionSupplementaireApprentissage };
    out.push(Bloc44 { code: csa, montant: None, motif: None });

    // Ce qui demande les montants de l'annee : la taxe sur les salaires et la PEEC.
    let ts = taxe_sur_les_salaires_de_la_fiche(ent).map_err(|m| m.reformuler(|m| format!("Taxes de l'année {}, bloc S21.G00.44 : {} Rien n'est écrit.", an, m)))?;
    if ts.is_some() {
        if let Some(cp) = ent_e.code_postal.portee().filter(|cp| cp.starts_with("97") || cp.starts_with("98")) {
            return Err(socle::refus!(
                "Taxes de l'année {} : l'établissement {} est outre-mer (code postal {}), où la taxe sur les salaires a un taux \
unique et pas de taux majorés. Le logiciel ne connaît que le barème de métropole et n'écrit pas son assiette. Rien n'est écrit.",
                an, nic, cp
            ).selon(&droit::avis::textes()?.taxe_sur_les_salaires_outre_mer));
        }
    }
    let peec = effectif_atteint(ctx, droit::grammaire::calculs()?.effectifs.effort_de_construction.effectif, an.suivante()?)?;
    // Les paies de l'annee de l'etablissement : les montants de la PEEC et de la taxe sur les salaires, les contrats de la
    // CPF-CDD. Une paie mise de cote ne bloque que ce qu'elle peut changer : un montant de l'annee, ou la CPF-CDD
    // qu'aucun autre contrat n'ouvre (`cpf_cdd`).
    let annee = crate::dsn::paies_de_l_annee(ctx, compagnie, an, nic, Some((mois, paies)), departs)?;

    out.push(if peec {
        if let Some(refus) = refus_de_cote(&annee, an, "participation des employeurs à l'effort de construction") {
            return Err(refus);
        }
        Bloc44 { code: CodeTaxe::Peec, montant: Some(assiette_peec(ctx, orgs, nic, &annee, an)?), motif: None }
    } else {
        Bloc44 { code: CodeTaxe::NonPeec, montant: None, motif: None }
    });

    // La formation professionnelle : ce que le bordereau paie.
    let codes = &droit::grammaire::calculs()?.mesures.codes_du_bordereau;
    let formation = if ctp.iter().any(|c| codes.de_la_formation(c)) { CodeTaxe::FormationProfessionnelle } else { CodeTaxe::NonFormationProfessionnelle };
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
