//! « Accident du travail : récapitulatif » : ce que le logiciel sait d'un accident du travail ou de trajet, à recopier
//! dans la déclaration d'accident que la compagnie saisit à l'écran sur net-entreprises. Ses rubriques suivent l'ordre du
//! formulaire déposé (cerfa 14463*03 et sa notice 50261#04,
//! `atelier/reference/sources/accident-du-travail/cnam-cerfa-14463-03-declaration-accident-travail-20170907.txt`) :
//! l'employeur, la victime, l'accident ; puis les rubriques du formulaire que le logiciel ne sait pas, que la personne
//! remplit elle-même. Il ne dit que ce que les fiches, l'engagement validé et l'arrêt portent déjà : une case vide se
//! dit vide, rien ne se devine.

use std::path::{Path, PathBuf};

use droit::fiche::Lue as _;
use fabrique_pdf::forme as pdf;
use fabrique_pdf::mesure;

use crate::tableaux_export::{filets, ligne_de, paragraphe, ENCRE, ROUGE};
use droit::contexte::Contexte;
use engagement::calcul::Paie;
use socle::date::Jour;
use socle::echec::R;

/// Ce qu'une case vide dit dans le récapitulatif.
const VIDE: &str = "non renseigné";

/// Ce que dit la case du jour où la compagnie a connu l'accident, qu'elle n'a pas saisi.
const A_SAISIR: &str = "à saisir";

/// LES RUBRIQUES DU FORMULAIRE QUE LE LOGICIEL NE SAIT PAS, dans l'ordre du cerfa 14463*03 : la personne les remplit
/// elle-même sur net-entreprises.
const A_REMPLIR: &[&str] = &[
    "Nom et adresse du service de santé au travail",
    "Ancienneté dans le poste de travail",
    "Heure de l'accident",
    "Lieu de l'accident (nom et adresse, SIRET du lieu s'il est dans un autre établissement)",
    "Lieu de travail habituel ou occasionnel, lieu du repas, ou trajet",
    "Activité de la victime lors de l'accident",
    "Nature de l'accident",
    "Objet dont le contact a blessé la victime",
    "Éventuelles réserves motivées",
    "Siège et nature des lésions",
    "Où la victime a été transportée",
    "Autres victimes",
    "Horaire de travail de la victime le jour de l'accident",
    "Inscription au registre des accidents bénins",
    "Rapport de police",
    "Le témoin, ou la première personne avisée",
    "Le tiers qui a causé l'accident, et sa société d'assurance",
];

/// CE QUE L'ARRET D'UN ACCIDENT DU TRAVAIL OU DE TRAJET DIT AU RECAPITULATIF (`ecrire`), tel que ses routes le
/// lisent : son motif (accident du travail, de trajet), le jour de l'accident, le jour et l'heure où la compagnie l'a
/// connu (`connu`, quand elle les a saisis ; sinon la case dit `A_SAISIR`), le dernier jour travaillé, l'arrêt prescrit, le délai de la déclaration et sa date butoir, et la déclaration
/// quand la compagnie l'a dite faite. Chaque champ facultatif, seulement quand il est dit.
#[derive(Debug, Clone)]
pub struct AccidentDit {
    pub motif: String,
    pub date_accident: Option<Jour>,
    pub connu: Option<String>,
    pub dernier_jour: Jour,
    pub debut: Jour,
    pub fin_prescrite: Jour,
    pub delai: Option<String>,
    pub butoir: Option<String>,
    pub declaree: Option<String>,
}

/// Une rubrique : son titre, puis chaque ligne (ce que le formulaire demande, ce que le logiciel en sait).
type Rubrique = (&'static str, Vec<(&'static str, String)>);

/// Le texte d'une case dite, sinon `VIDE`.
fn ou_vide(t: Option<&str>) -> String {
    match t.filter(|t| !t.trim().is_empty()) {
        Some(t) => t.to_string(),
        None => VIDE.to_string(),
    }
}

/// L'EMPLOYEUR, établissement d'attache de la victime (la notice : « indiquez le SIRET de l'établissement d'attache ») :
/// celui que l'engagement rattache (`droit::bareme::etablissement_de`), le siège sinon.
fn employeur(ctx: &Contexte, p: &Paie) -> R<Rubrique> {
    let ent = &ctx.entreprise;
    let nic = droit::bareme::etablissement_de(ent, &p.salarie)?;
    // Le siège, ou l'autre établissement que le contrat dit : son SIRET, son adresse, son code risque.
    let (siret, adresse, complement, code_postal, commune, taux) = match ent.etablissement(&nic) {
        Some(e) => (e.siret.remplie(), e.adresse.remplie(), e.complement_adresse.remplie(), e.code_postal.remplie(), e.commune.remplie(), e.taux_atmp.dite()),
        None => (ent.siret.remplie(), ent.adresse.remplie(), ent.complement_adresse.remplie(), ent.code_postal.remplie(), ent.commune.remplie(), ent.taux_atmp.dite()),
    };
    let mut lignes = vec![("Raison sociale", ou_vide(ent.raison_sociale.remplie()))];
    lignes.push(("Adresse", match adresse {
        Some(a) => droit::fiche::avec_complement(a.to_string(), complement),
        None => VIDE.to_string(),
    }));
    lignes.push(("Code postal, commune", ou_vide(Some(&[code_postal, commune].into_iter().flatten().collect::<Vec<_>>().join(" ")))));
    if let Some(tel) = ent.signataire.dite().and_then(|s| s.tel.remplie()) {
        lignes.push(("N° de téléphone", tel.to_string()));
    }
    lignes.push(("N° SIRET de l'établissement d'attache", ou_vide(siret)));
    lignes.push(("Code NAF", ou_vide(ent.naf.remplie())));
    lignes.push(("N° de risque Sécurité sociale", ou_vide(taux.and_then(|t| t.code_risque.dite()).map(ToString::to_string).as_deref())));
    Ok(("L'employeur", lignes))
}

/// LA VICTIME : sa fiche, et ce que son engagement validé dit de son emploi (le métier appartient à l'engagement).
fn victime(ctx: &Contexte, p: &Paie) -> R<Rubrique> {
    let (s, e) = (&p.salarie, &p.engagement);
    let mut lignes = Vec::new();
    match s.nir.remplie() {
        Some(n) => lignes.push(("N° d'immatriculation", match s.nir_cle.remplie() {
            Some(cle) => format!("{} {}", n, cle),
            None => format!("{} (clé {})", n, VIDE),
        })),
        None => {
            lignes.push(("N° d'immatriculation", VIDE.to_string()));
            // Le formulaire : « À défaut, sexe ».
            lignes.push(("Sexe", ou_vide(s.sexe.code())));
        }
    }
    lignes.push(("Date de naissance", ou_vide(s.date_naissance.dite().map(Jour::jj_mm_aaaa).as_deref())));
    let nom = [s.nom.remplie(), s.nom_usage.remplie(), s.prenom.remplie()].into_iter().flatten().collect::<Vec<_>>().join(" ");
    lignes.push(("Nom et prénom", ou_vide(Some(&nom))));
    lignes.push(("Adresse", ou_vide(s.adresse.remplie())));
    lignes.push(("Code postal, commune", ou_vide(Some(&[s.code_postal.remplie(), s.commune.remplie()].into_iter().flatten().collect::<Vec<_>>().join(" ")))));
    let nationalite = match s.pays_nationalite.dite() {
        Some(c) => socle::pays::du_code(c)?.map(|p| p.nom),
        None => None,
    };
    lignes.push(("Nationalité", ou_vide(nationalite.as_deref())));
    lignes.push(("Date d'embauche", e.contrat().debut().jj_mm_aaaa()));
    lignes.push(("Profession", crate::bulletin::emploi_imprime(e, s)?));
    let (idcc, _) = crate::bulletin::convention_du_contrat(&ctx.entreprise, p.spectacle.as_ref(), s, s.metier_de_la_paie()?.as_ref(), &e.fin_mois())?;
    lignes.push(("Qualification professionnelle", ou_vide(crate::bulletin::classification(Some(&idcc), ctx.entreprise.annexe_convention.dite().copied(), s, e)?.as_deref())));
    lignes.push(("Contrat de travail", e.nat()?.libelle.clone()));
    Ok(("La victime", lignes))
}

/// L'ACCIDENT : ce que l'arrêt en dit.
fn accident(a: &AccidentDit) -> Rubrique {
    let mut lignes = vec![("Déclaration", a.motif.clone())];
    lignes.push(("Date de l'accident", ou_vide(a.date_accident.map(|j| j.jj_mm_aaaa()).as_deref())));
    let connu = match a.connu.as_deref().filter(|t| !t.trim().is_empty()) {
        Some(t) => t.to_string(),
        None => A_SAISIR.to_string(),
    };
    lignes.push(("Accident connu par l'employeur", connu));
    lignes.push(("Dernier jour travaillé", a.dernier_jour.jj_mm_aaaa()));
    lignes.push(("Conséquences", format!("avec arrêt de travail, du {} au {}", a.debut.jj_mm_aaaa(), a.fin_prescrite.jj_mm_aaaa())));
    ("L'accident", lignes)
}

/// Le signataire de la déclaration, tel que la fiche de l'employeur le dit.
fn signataire(ctx: &Contexte) -> Rubrique {
    let sig = ctx.entreprise.signataire.dite();
    let nom = sig.map(|s| [s.nom.remplie(), s.prenom.remplie()].into_iter().flatten().collect::<Vec<_>>().join(" "));
    let qualite = sig.and_then(|s| s.fonction.remplie());
    ("Le signataire", vec![("Nom et prénom", ou_vide(nom.as_deref())), ("Qualité", ou_vide(qualite))])
}

/// Le tableau d'une rubrique : deux colonnes, ce que le formulaire demande et ce que le logiciel en sait.
fn tableau(lignes: &[(&'static str, String)]) -> pdf::Bloc {
    let zero = pdf::Mesure::ZERO;
    pdf::Bloc::Tableau(pdf::Tableau {
        colonnes: vec![
            pdf::ColonneTableau { largeur: mesure!("0.38"), alignement: pdf::Alignement::Gauche },
            pdf::ColonneTableau { largeur: mesure!("0.62"), alignement: pdf::Alignement::Gauche },
        ],
        entete: None,
        lignes: Some(lignes.iter().map(|(quoi, valeur)| ligne_de(vec![(*quoi).to_string(), valeur.clone()])).collect()),
        taille: Some(mesure!("9")),
        couleur: Some(ENCRE.to_string()),
        interligne: None,
        marge_cellule: pdf::MargeCellule { haut: mesure!("2.5"), droite: mesure!("4"), bas: mesure!("2.5"), gauche: mesure!("4") },
        filet_lignes: filets("#DDDDDD", mesure!("0.3")),
        filets_cellules: None,
        espace_avant: zero,
        espace_apres: mesure!("4"),
    })
}

/// ÉCRIT LE RÉCAPITULATIF de l'accident `a` du salarié de la paie validée `p` (celle de l'engagement que l'arrêt
/// suspend), dans le dossier des sorties `sortie` : `RecapitulatifAccident_<cle>_<AAAAMMJJ>.pdf`, daté du dernier jour
/// travaillé ; rend son chemin.
pub fn ecrire(ctx: &Contexte, p: &Paie, a: &AccidentDit, sortie: &Path) -> R<PathBuf> {
    let chemin = crate::PieceDuMois::RecapitulatifAccident
        .dossier()
        .sous(sortie)
        .join(format!("{}{}_{}.pdf", crate::SorteDePieceProduite::RecapitulatifAccident.prefixe(), p.salarie.id, a.dernier_jour.aaaammjj()));
    let titre = "Accident du travail : récapitulatif";
    let zero = pdf::Mesure::ZERO;
    let mut blocs = vec![
        paragraphe(titre.to_string(), true, mesure!("14"), Some(ROUGE), false, zero, mesure!("3")),
        paragraphe(
            "À recopier dans la déclaration d'accident sur net-entreprises, rubrique par rubrique, dans l'ordre du formulaire.".to_string(),
            false,
            mesure!("9"),
            Some("#555555"),
            false,
            zero,
            mesure!("6"),
        ),
    ];
    let delai = [a.delai.clone(), a.butoir.clone()].into_iter().flatten().collect::<Vec<_>>().join(" ");
    if !delai.is_empty() {
        blocs.push(paragraphe(format!("Délai : {}", delai), true, mesure!("9.5"), None, false, zero, mesure!("2")));
    }
    if let Some(d) = &a.declaree {
        blocs.push(paragraphe(d.clone(), false, mesure!("9"), None, false, zero, mesure!("2")));
    }
    for (titre_rubrique, lignes) in [employeur(ctx, p)?, victime(ctx, p)?, accident(a), signataire(ctx)] {
        blocs.push(paragraphe(titre_rubrique.to_string(), true, mesure!("10.5"), Some(ROUGE), true, mesure!("8"), mesure!("3")));
        blocs.push(tableau(&lignes));
    }
    blocs.push(paragraphe("À remplir vous-même".to_string(), true, mesure!("10.5"), Some(ROUGE), true, mesure!("8"), mesure!("3")));
    for r in A_REMPLIR {
        blocs.push(paragraphe(format!("– {}", r), false, mesure!("9"), None, false, zero, mesure!("1.5")));
    }
    let d = pdf::Description {
        format: fabrique_pdf::FORMAT,
        nombre_de_pages: None,
        page: Some(pdf::Page {
            largeur: mesure!("595.28"),
            hauteur: mesure!("841.89"),
            marges: pdf::Marges { haut: mesure!("48"), droite: mesure!("48"), bas: mesure!("48"), gauche: mesure!("48") },
        }),
        police: Some(pdf::Police { taille: mesure!("9"), interligne: mesure!("1.25"), couleur: ENCRE.to_string() }),
        style: None,
        logo: None,
        titre: Some(titre.to_string()),
        documents: vec![pdf::Document::Blocs(blocs)],
        entete_page: None,
        pied_page: Some(pdf::Repere {
            gauche: Some(titre.to_string()),
            centre: None,
            droite: Some("page {page} sur {pages}".to_string()),
            taille: Some(mesure!("7")),
            couleur: Some("#777777".to_string()),
            gras: false,
            distance: mesure!("24"),
            premiere_page: true,
            image: None,
        }),
    };
    crate::fabrique::ecrire(&d, &chemin)
}
