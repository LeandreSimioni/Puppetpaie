//! La taxe sur les salaires (CGI art. 231) : ce que la fiche Employeur en dit et ce que le moteur en conclut, les
//! plafonds de la franchise en base de TVA, l'assiette d'une paie et les fractions aux taux majores. L'etat « taxe sur
//! les salaires » (`etats_compta`), la base de chaque salarie de chaque DSN mensuelle (`declarations::dsn`, composant 91)
//! et le bloc S21.G00.44 de la DSN de decembre (`declarations::assujettissement`) lisent les memes fonctions.

use droit::fiche::Lue as _;
use socle::echec::R;
use droit::avis::{Avis, Detail, Selon};
use droit::{detail, dit};
use socle::texte::{euros, virgule};
use socle::grandeurs::{Montant, Taux};

/// Le champ de la fiche Employeur qui dit la taxe sur les salaires.
pub const CHAMP_TAXE_SUR_LES_SALAIRES: droit::fiche::CaseEntreprise = droit::fiche::CaseEntreprise::TaxeSurLesSalaires;

/// Les cases de sa structure (`droit::fiche::AssujettissementALaTaxe`), chacune montree quand la precedente l'appelle
/// (`regime_taxe_sur_les_salaires`).
pub use droit::fiche::CaseDeLaTaxe;

// ------------------------------------------------------------ la taxe sur les salaires, salarie par salarie

/// L'ASSIETTE DE LA TAXE SUR LES SALAIRES D'UNE PAIE VALIDEE : celle de la CSG, sans la reduction de 1,75 % (CGI art.
/// 231, 1 : « La réduction mentionnée au I de l'article L. 136-2 du code de la sécurité sociale n'est pas applicable ») :
/// son assiette de la CSG, plus l'abattement de la part que la CSG a abattue (`calcul::Contenu::part_abattue_csg`, que
/// le calcul ecrit, sous la limite de l'abattement et regularisee sur l'annee, et qu'une paie ecrite avant se lit dans
/// ses chiffres : `paie_ecrite::FormeDePaie::part_abattue_csg` ; `Pile::abattement_de`). Elle ne contredit pas le calcul
/// de la CSG : elle lui rend ce qu'il a abattu, rien d'autre. L'etat « taxe sur les salaires » (`etats_compta`), la DSN
/// mensuelle (`base_au_taux_normal`) et celle de decembre (`declarations::assujettissement`) la lisent. Un apprenti dont la
/// remuneration n'y est pas soumise (`Assiette::ApprentiSansTaxes`, sous onze salaries) n'en a pas. Celle d'un mois decoupe
/// est la somme de ses periodes : l'apprentissage d'un CDI peut y finir.
pub fn assiette_taxe_sur_les_salaires(p: &engagement::calcul::Paie) -> R<Montant> {
    let abattement = &droit::grammaire::calculs()?.abattement_de_la_csg;
    Ok(p.elementaires()
        .into_iter()
        .filter(|p| !p.bases.contains_key(&droit::assiette::Assiette::ApprentiSansTaxes))
        .map(|p| (p.base_csg + abattement.de_la_part(p.part_abattue_csg)).au_centime())
        .sum())
}

/// L'ASSIETTE DE LA TAXE SUR LES SALAIRES D'UNE PAIE VALIDEE ET DES RAPPELS DE SALAIRE VERSES AVEC ELLE
/// (`calcul::Contenu::rappels`), chacun compte comme elle, de son assiette de la CSG et de la part qu'il abat. La taxe
/// porte sur « les sommes payées à titre de rémunérations » (CGI art. 231, 1,
/// `atelier/reference/sources/code-general-des-impots/articles-20261015.md`, l. 57) : un rappel compte dans l'annee ou il
/// est paye, celle de la paie qui le verse, comme la DSN de ce mois declare sa base au taux normal (la paie du rappel,
/// `rappel::RappelCotise::en_paie`, sous `base_au_taux_normal`). Ce que lisent les totaux de l'annee : l'etat « taxe sur
/// les salaires » (`assiette_d_une_paie_du_mois`) et le bloc 44 de decembre (`declarations::assujettissement`).
pub fn assiette_avec_les_rappels(p: &engagement::calcul::Paie) -> R<Montant> {
    let abattement = &droit::grammaire::calculs()?.abattement_de_la_csg;
    Ok(p.rappels.iter().fold(assiette_taxe_sur_les_salaires(p)?, |a, r| a + (r.base_csg + abattement.de_la_part(r.part_abattue_csg)).au_centime()))
}

pub fn base_au_taux_normal(p: &engagement::calcul::Paie, part: Taux) -> R<Montant> {
    Ok(assiette_taxe_sur_les_salaires(p)?.fois_taux(part).au_centime())
}

/// L'ASSIETTE DE LA TAXE SUR LES SALAIRES D'UNE PAIE DU MOIS (`assiette_taxe_sur_les_salaires`), ou d'une paie importee
/// telle que l'import la donne (`assiette_d_une_reprise`) ; `None` : ni ses pieces ni la compagnie ne disent son brut.
pub fn assiette_d_une_paie_du_mois(p: &engagement::etats::PaieDuMois, bar: &droit::forme_bareme::Pile) -> R<Option<Montant>> {
    match p {
        engagement::etats::PaieDuMois::Validee(v) => assiette_avec_les_rappels(v).map(Some),
        engagement::etats::PaieDuMois::Importee(_) => assiette_d_une_reprise(p.brut(), p.base_csg()?, bar),
        // Un ecart : la difference des assiettes de la paie declaree et de la precedente.
        engagement::etats::PaieDuMois::Ecart(e) => Ok(Some(assiette_avec_les_rappels(&e.apres)? - assiette_avec_les_rappels(&e.avant)?)),
    }
}

pub fn assiette_d_une_reprise(brut: Option<Montant>, base_csg: Option<Montant>, bar: &droit::forme_bareme::Pile) -> R<Option<Montant>> {
    let Some(brut) = brut else { return Ok(None) };
    let Some(base) = base_csg else { return Ok(Some(brut)) };
    let abattement = &droit::grammaire::calculs()?.abattement_de_la_csg;
    let abattue = abattement.assiette.sous(brut, bar.plafond_securite_sociale.pss().mensuel());
    Ok(Some((base + abattement.de_la_part(abattue)).au_centime()))
}

#[derive(Debug, Clone, PartialEq)]
pub struct RegimeTaxeSalaires {
    pub decision: Decision,
    /// L'abattement des associations (art. 1679 A), quand la taxe est due.
    pub association: bool,
    /// Les cases de la fiche que la part de ses recettes soumise a la TVA rend sans objet.
    pub sans_objet: &'static [CaseDeLaTaxe],
    /// La consequence, en clair, telle que l'ecran la montre sous les cases, avec les textes qui la fondent.
    pub consequence: Avis,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Decision {
    NonDue,
    DueSur(Taux),
    ADire(String),
}

/// `taxe_sur_les_salaires` de la fiche Employeur `ent`, et ce que le moteur en conclut (CGI art. 231, 1). `plafonds` :
/// ceux de la franchise en base de TVA, lus au bareme de l'annee (`plafonds_franchise`) ; la conclusion les nomme quand
/// on les a, elle dit « les plafonds » sinon. Ils ne changent rien a la decision.
pub fn regime_taxe_sur_les_salaires(ent: &droit::fiche::ChampsEntreprise, plafonds: Option<(Montant, Montant)>) -> R<RegimeTaxeSalaires> {
    let textes = droit::avis::textes()?;
    let regles = droit::regles::regles()?;
    let hors_de_la_taxe = &regles.taxe_sur_les_salaires.hors_de_la_taxe;
    let seuil = virgule(hors_de_la_taxe.part.nombre());
    let due_par = || Selon::from(&hors_de_la_taxe.source);
    // Les deux plafonds, en mots de compagnie, pour la conclusion.
    let les_plafonds = match plafonds {
        Some((services, total)) => format!(
            "les deux plafonds de la franchise en base de TVA, {} de spectacles vendus et {} de recettes en tout",
            euros(services),
            euros(total)
        ),
        None => "les plafonds de la franchise en base de TVA".to_string(),
    };
    let fiche = ent.taxe_sur_les_salaires.dite();
    let manque = |quoi: String, consequence: Avis| RegimeTaxeSalaires {
        decision: Decision::ADire(socle::mots!(
            "{}, « Taxe sur les salaires » : {}. Sans cette réponse, la DSN d'un mois qui a des paies ne se fait pas : elle \
déclare, si la compagnie la doit, la base de chaque salarié.",
            droit::page!(Employeur),
            quoi
        )),
        association: false,
        sans_objet: &[],
        consequence,
    };
    let non_due = |sans_objet: &'static [CaseDeLaTaxe], pourquoi: Detail, selon: Selon| RegimeTaxeSalaires {
        decision: Decision::NonDue,
        association: false,
        sans_objet,
        consequence: Avis::info(dit!("La compagnie ne doit pas la taxe sur les salaires."), selon).en_detail(pourquoi),
    };
    let hors_tva = match fiche.and_then(|f| f.tva.dite()) {
        Some(droit::fiche::Tva::Exoneree) => Taux::CENT_POUR_CENT,
        Some(droit::fiche::Tva::Assujettie) => {
            let part = match fiche.and_then(|f| f.part_tva.dite()) {
                None => None,
                Some(&p) => match p {
                    p if p >= Taux::ZERO && p <= Taux::CENT_POUR_CENT => Some(p),
                    p => {
                        return Ok(manque(
                            format!("la part des recettes soumise à la TVA vaut {}, qui n'est pas un pourcentage de 0 à 100", socle::texte::virgule(p)),
                            Avis::avertir(dit!("La part des recettes soumise à la TVA est un pourcentage, de 0 à 100."), due_par()),
                        ))
                    }
                },
            };
            let Some(part) = part else {
                return Ok(manque(
                    "dire quelle part de ses recettes de l'année précédente (de l'année en cours, la première année de la \
compagnie) était soumise à la TVA"
                        .to_string(),
                    Avis::avertir(dit!("Dites quelle part de vos recettes de l'an dernier était soumise à la TVA."), due_par()).en_detail(detail!(
                        "La première année de la compagnie, c'est la part de l'année en cours. À {} % ou plus, la compagnie ne \
doit pas la taxe sur les salaires ; en dessous, elle la doit sur une part de ses salaires.",
                        seuil
                    )),
                ));
            };
            if hors_de_la_taxe.part.retient(part) {
                return Ok(non_due(
                    &[CaseDeLaTaxe::SousFranchise, CaseDeLaTaxe::Association1679a],
                    detail!("Elle est assujettie à la TVA sur {} % de ses recettes, {} % ou plus. La DSN qui déclare les taxes de l'année le dit.", virgule(part), seuil),
                    due_par(),
                ));
            }
            Taux::CENT_POUR_CENT - part
        }
        None => {
            return Ok(manque(
                "dire si la compagnie est assujettie à la TVA ou exonérée".to_string(),
                Avis::avertir(dit!("Dites si la compagnie est assujettie à la TVA ou exonérée."), due_par()).en_detail(detail!(
                    "Le logiciel en déduit si elle doit la taxe sur les salaires. Sans réponse, la DSN d'un mois qui a des \
paies ne se fait pas."
                )),
            ))
        }
    };
    // La taxe serait due : sauf sous les plafonds de la franchise en base (231, 1, 2e alinea).
    let rapport_reduit = &regles.taxe_sur_les_salaires.rapport_reduit;
    let part_taxee = rapport_reduit.tableau.retenue(hors_tva);
    let sur = if part_taxee == Taux::CENT_POUR_CENT {
        "sur tous ses salaires".to_string()
    } else if part_taxee == hors_tva {
        format!("sur {} % de ses salaires, la part de ses recettes qui n'était pas soumise à la TVA", virgule(part_taxee))
    } else {
        format!("sur {} % de ses salaires ({} % de ses recettes hors TVA, réduits par le tableau officiel)", virgule(part_taxee), virgule(hors_tva))
    };
    let due_sur = || match part_taxee == hors_tva {
        true => due_par(),
        false => due_par().avec(&rapport_reduit.source),
    };
    match fiche.and_then(|f| f.sous_franchise.dite().copied()) {
        Some(true) => {
            return Ok(non_due(
                &[],
                detail!("Ses recettes de l'an dernier sont restées sous {}. La DSN qui déclare les taxes de l'année le dit.", les_plafonds),
                Selon::from(&textes.franchise_de_tva).avec(&hors_de_la_taxe.source),
            ))
        }
        Some(false) if fiche.is_some_and(|f| f.exempte_par_la_loi.oui()) => {
            return Ok(non_due(&[CaseDeLaTaxe::Association1679a], detail!("La loi en exempte cet organisme. La DSN qui déclare les taxes de l'année le dit."), due_par()))
        }
        Some(false) => {}
        _ => {
            return Ok(manque(
                "dire si le chiffre d'affaires de l'année précédente dépasse les plafonds de la franchise en base de TVA"
                    .to_string(),
                Avis::avertir(
                    dit!("Dites si vos recettes de l'an dernier sont restées sous les plafonds de la franchise de TVA."),
                    Selon::from(&textes.franchise_de_tva).avec(due_sur()),
                )
                .en_detail(detail!("Au-dessus, la compagnie doit la taxe {}. Ce sont {}.", sur, les_plafonds)),
            ))
        }
    }
    let association = fiche.is_some_and(|f| f.association_1679a.oui());
    let consequence = Avis::info(dit!("La compagnie doit la taxe sur les salaires, {}.", sur), due_sur()).en_detail(detail!(
        "Chaque DSN déclare la base de chaque salarié au taux normal, et une fois par an les assiettes de l'année ; l'état \
« Taxe sur les salaires », dans les Exports, calcule ce qui reste à payer après la franchise et la décote{}.",
        if association { ", puis l'abattement des associations" } else { "" }
    ));
    Ok(RegimeTaxeSalaires {
        decision: Decision::DueSur(part_taxee),
        association,
        sans_objet: &[],
        consequence: if association { consequence.et_selon(&textes.abattement_des_associations) } else { consequence },
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct QuestionFranchise {
    /// L'aide de la question, avec les montants de l'annee : un paragraphe par ligne (`\n`).
    pub aide: String,
    /// Son survol : les deux montants. `None` si le bareme de l'annee ne les porte pas.
    pub survol: Option<String>,
    /// La reponse « sous les plafonds » (`sous_franchise` vrai), et « au-dessus » (faux).
    pub sous: String,
    pub dessus: String,
    /// Les plafonds lus au bareme : prestations de services, total. `None` si le bareme de l'annee ne les porte pas.
    pub plafonds: Option<(Montant, Montant)>,
}

pub fn plafonds_franchise(bar: Option<&droit::forme_bareme::Pile>) -> Option<(Montant, Montant)> {
    let pf = &bar?.taxe_sur_les_salaires.plafonds_franchise;
    Some((pf.prestations_de_services.montant(), pf.total.montant()))
}

pub fn question_franchise(bar: Option<&droit::forme_bareme::Pile>, annee: socle::mois::Annee) -> R<QuestionFranchise> {
    let avant = annee.precedente()?;
    let lus = plafonds_franchise(bar);
    let Some((services, total)) = lus else {
        return Ok(QuestionFranchise {
            aide: format!(
                "Le barème {} du logiciel ne porte pas les plafonds de la franchise en base de TVA : ils se lisent dans le texte, \
pour le chiffre d'affaires de {}.",
                annee, avant
            ),
            survol: None,
            sous: "Sous les deux plafonds".to_string(),
            dessus: "Au-dessus d'un des plafonds".to_string(),
            plafonds: None,
        });
    };
    Ok(QuestionFranchise {
        aide: format!(
            "Les deux plafonds se comparent aux recettes de l'année civile {avant} (du 1er janvier au 31 décembre), pour \
les salaires de {annee}. Au-dessus d'un seul, la compagnie doit la taxe.\n{s} : les spectacles vendus, c'est-à-dire les cessions, la billetterie, les ateliers et vos autres prestations. Les subventions n'y entrent pas.\n{t} : les recettes en tout, ces ventes plus les subventions et tous les autres produits.\n\
Ces montants sont dans le compte de résultat {avant} (ses produits), ou chez votre comptable.",
            avant = avant,
            s = euros(services),
            t = euros(total),
            annee = annee,
        ),
        survol: Some(format!(
            "Les deux plafonds, pour {} : {} de spectacles vendus (cessions, billetterie, ateliers…), et {} de recettes en tout, \
subventions comprises. Sous les deux, la compagnie ne doit pas la taxe sur les salaires.",
            avant,
            euros(services),
            euros(total)
        )),
        sous: format!("Sous les deux plafonds en {}", avant),
        dessus: format!("Au-dessus d'un plafond en {}", avant),
        plafonds: Some((services, total)),
    })
}

/// Ce que chaque DSN mensuelle lit (sa base 91, et en decembre le bloc 44) : `None` si la taxe n'est pas due, sinon la part taxee des remunerations en
/// pourcentage. Une fiche qui ne dit pas tout : refus, avec ce qu'il faut dire (`regime_taxe_sur_les_salaires`).
pub fn taxe_sur_les_salaires_de_la_fiche(ent: &droit::fiche::ChampsEntreprise) -> R<Option<Taux>> {
    match regime_taxe_sur_les_salaires(ent, None)?.decision {
        Decision::NonDue => Ok(None),
        Decision::DueSur(p) => Ok(Some(p)),
        // Une case de la fiche que la compagnie n'a pas dite, que « Pour démarrer » demande.
        Decision::ADire(phrase) => Err(droit::fiche::CaseARemplir::de_l_entreprise(CHAMP_TAXE_SUR_LES_SALAIRES).refus(socle::echec::Classe::CaseExigee, phrase).selon(&droit::regles::regles()?.taxe_sur_les_salaires.hors_de_la_taxe.source)),
    }
}
