//! L'AVENANT D'UN CONTRAT SIGNE : ce que le contrat dirait aujourd'hui, compare a ce que disait le dernier papier signe
//! (le contrat, ou son dernier avenant signe, tel qu'il est parti : `engagement::etats::version_du_papier`). L'ancien texte n'est pas relu dans le
//! PDF signe : il s'ecrit du modele avec les valeurs de la version d'avant, telles qu'elles etaient ecrites (regle 4), et
//! chaque paragraphe des articles du modele qui differe d'une version a l'autre est une modification (`modifications`).
//!
//! Ici, les valeurs que le modele de contrat lit dans une paie (`valeurs_de_la_paie`, `contrat.marqueurs`), le contrat
//! parti que le journal connait (`contrat_parti`) et ses avenants. Le texte de l'avenant est celui du modele du contrat
//! (`contrat_ecrit::ModeleDuContrat::avenant`) : la base de sa nature (`contrat_ecrit.avenant` de `contrats-base.json`)
//! ou celui d'un modele special.

use droit::fiche::QuiSeRemplit;
use droit::fiche::Lue as _;
use std::collections::{BTreeMap, BTreeSet};

use crate::marqueurs::{pour_la_fabrique, Valeurs};
use droit::marqueurs::Marqueur;
use fabrique_pdf::modele::{self, Modele};
use serde::Serialize;

use crate::bulletin::convention_du_contrat;
use socle::texte::chiffres_en_euros;
use droit::contexte::Contexte;
use droit::fiche::ChampsEntreprise;
use engagement::au_contrat::RemunerationDuContrat;
use engagement::calcul::{LigneBrut, Paie};
use engagement::numeros::NumeroContrat;
use engagement::{Engagement, PlaceDuMois};
use engagement::convenu::{CeQuiChange, Changement};
use engagement::saisie::{Champ, Valeur};
use engagement::LignePaie;
use socle::date::Jour;
use socle::grandeurs::Montant;
use socle::mois::Mois;
use droit::emplois::emploi_de;
use socle::nfkc::nfkc;
use socle::echec::R;

// ------------------------------------------------------ le texte qu'on compare

use socle::texte::blanc as est_blanc;

/// Ce qui se compare. Ligatures defaites (NFKC : « ﬀ » -> « ff », espaces
/// insecables -> espaces), une coupure apres un trait d'union recollee, les blancs ramenes a un seul.
pub fn normaliser(texte: &str) -> String {
    let t: Vec<char> = nfkc(texte).chars().collect();
    let mut recolle = String::with_capacity(t.len());
    let mut i = 0;
    while i < t.len() {
        if t[i] == '-' && i + 2 < t.len() && t[i + 1] == '\n' && !est_blanc(t[i + 2]) {
            recolle.push('-');
            i += 2;
        } else {
            recolle.push(t[i]);
            i += 1;
        }
    }
    let mut sortie = String::with_capacity(recolle.len());
    let mut dans_blanc = false;
    for c in recolle.chars() {
        if est_blanc(c) {
            if !dans_blanc {
                sortie.push(' ');
            }
            dans_blanc = true;
        } else {
            sortie.push(c);
            dans_blanc = false;
        }
    }
    sortie.trim_matches(' ').to_string()
}

// ------------------------------------------------------ les valeurs du modele

/// La forme lisible d'une case de la fiche du salarie si elle est dite, la forme declaree sinon (`Lue::ecrite`).
pub(crate) fn lisible<T: AsRef<str>, F: QuiSeRemplit>(affichage: &Option<String>, c: &Option<T>, fiche: &F, case: F::Case) -> R<String> {
    match affichage.remplie() {
        Some(a) => Ok(a.to_string()),
        None => c.ecrite(fiche, case).map(str::to_string),
    }
}

/// « d' » devant une voyelle ou un h, « de » sinon.
pub(crate) fn de_devant(mot: &str) -> &'static str {
    let t: String = mot.chars().take(1).flat_map(char::to_lowercase).collect();
    if t.is_empty() || "aeiouyhâàéèêîôûœ".contains(&t) {
        "d'"
    } else {
        "de "
    }
}

/// La fin d'un mot qui s'accorde au salarié (« né{{salarie.e}} ») : « e » pour une femme, rien pour un homme, « (e) »
/// quand ni son NIR ni sa fiche ne le disent.
pub(crate) fn accord(sexe: Option<droit::fiche::Sexe>) -> &'static str {
    match sexe {
        Some(droit::fiche::Sexe::Feminin) => "e",
        Some(droit::fiche::Sexe::Masculin) => "",
        None => "(e)",
    }
}

/// « a, b et c ».
pub(crate) fn et(morceaux: &[String]) -> String {
    match morceaux.len() {
        0 => String::new(),
        1 => morceaux[0].clone(),
        n => format!("{} et {}", morceaux[..n - 1].join(", "), morceaux[n - 1]),
    }
}

/// « Accroissement… » -> « accroissement… » : un libelle qui suit un mot de la phrase ; un sigle (« IK ») reste tel quel.
pub(crate) fn minuscule_initiale(s: &str) -> String {
    let mut c = s.chars();
    match (c.next(), s.chars().nth(1)) {
        (Some(_), Some(d)) if d.is_uppercase() => s.to_string(),
        (Some(p), _) => p.to_lowercase().chain(c).collect(),
        (None, _) => s.to_string(),
    }
}

/// UNE LIGNE DE REMUNERATION TELLE QUE LE CONTRAT LA CITE, que le salarie lise seule (Leandre, 05/12/2026 : « toutes
/// les rubriques doivent être compréhensibles ») : ce qui se compte (cachets, heures, journees, services, semaines,
/// mois) par sa quantite a son taux, « 2 cachets de représentation à 130,00 € » ; ce qui ne se compte pas en unites de
/// travail par son total, puis ce qui le fait, entre parentheses : un forfait, « 80,00 € de repas (4 × 20,00 €) », « 300,00 € de
/// prime » ; une ligne en pourcentage, « 15,00 € de majoration (10,00 % de 150,00 €) » ; l'indemnite kilometrique par ses
/// kilometres, son montant venant du bareme de l'annee (`engagement::kilometres_au_bareme`), et non d'un taux,
/// « 10 336,24 € d'indemnité kilométrique (21 992 km au barème kilométrique) ». `regles` : les copies de rubriques de la
/// compagnie, qui reconnaissent l'indemnite kilometrique sous son code (`droit::catalogue::Regles::de`).
pub(crate) fn ligne_citee(l: &LigneBrut, regles: &droit::catalogue::Regles) -> String {
    citee(l, regles).0
}

/// `ligne_citee`, et si elle s'ouvre sur son total (vrai) : une retenue (`remuneration_detaillee`) ne le redit pas.
fn citee(l: &LigneBrut, regles: &droit::catalogue::Regles) -> (String, bool) {
    use engagement::ligne::PaiementDeLigne as P;
    use socle::texte::{euros, par_milliers};
    let libelle = minuscule_initiale(&l.libelle);
    let tete = format!("{} {}{}", euros(l.montant.abs()), de_devant(&libelle), libelle);
    // « heures supplémentaires (majoration) » : ce qui fait la ligne rejoint la parenthese du libelle.
    let avec = |detail: String| match tete.strip_suffix(')') {
        Some(t) => format!("{}, {})", t, detail),
        None => format!("{} ({})", tete, detail),
    };
    let dite = match l.paiement {
        P::Unites(km, _) if regles.de(&l.code) == engagement::INDEMNITE_KILOMETRIQUE => Some(avec(format!("{} km au barème kilométrique", par_milliers(km)))),
        P::Unites(q, _) if q == socle::grandeurs::Unites::UNE => Some(tete.clone()),
        P::Unites(q, u) => Some(avec(format!("{} × {}", par_milliers(q), socle::texte::euros_du_taux(u)))),
        P::Base(_, part) if part == socle::grandeurs::Coefficient::UN => Some(tete.clone()),
        P::Base(base, part) => Some(avec(format!("{} de {}", socle::texte::pourcent(part.en_taux()), euros(base)))),
        // « 11,25 € de majoration heures de nuit (3 h à 15,00 € × 25 %) » : le total d'abord, comme un forfait.
        P::HeuresMajorees(h, ..) if l.montant != Montant::ZERO => {
            Some(avec(format!("{} h à {}", engagement::ligne::QuantiteDeLigne::Heures(h).au_centieme().dit(), l.paiement.taux().dit())))
        }
        _ => None,
    };
    if let Some(d) = dite {
        return (d, true);
    }
    let designation = l.designation();
    // La designation ouvre une phrase : « 2 Cachets » y devient « 2 cachets ». On ne touche
    // qu'a la premiere majuscule.
    let mut texte = String::new();
    let mut fait = false;
    for c in designation.chars() {
        if !fait && c.is_uppercase() {
            texte.extend(c.to_lowercase());
            fait = true;
        } else {
            texte.push(c);
        }
    }
    (format!("{} à {}", texte, l.paiement.taux().dit()), false)
}

/// La ligne fait-elle le brut ? (`soumis` de la rubrique.)
pub(crate) fn fait_le_brut(l: &LigneBrut) -> bool {
    l.soumis.vraie()
}

/// « 2 cachets à 130,00 € », ou « 1 journée de travail à
/// 200,00 € et 30,00 € de feu habillé (3 × 10,00 €) » (`ligne_citee`). Le modele la dit « brut » : elle ne cite que les
/// lignes qui font le brut ; les autres (les defraiements...) sont dans `remuneration_hors_brut`.
fn remuneration_detaillee(remuneration: &[LigneBrut], e: &Engagement, regles: &droit::catalogue::Regles) -> R<String> {
    let (retenues, versees): (Vec<&LigneBrut>, Vec<&LigneBrut>) = remuneration.iter().filter(|l| fait_le_brut(l)).partition(|l| l.montant < Montant::ZERO);
    let morceaux: Vec<String> = versees.iter().map(|l| ligne_citee(l, regles)).collect();
    let mut phrase = et(&morceaux);
    // Une absence retranche : « moins 96,00 € (8 h d'absence non rémunérée à 12,00 €) », jamais citee comme versee.
    let retranches: Vec<String> = retenues
        .iter()
        .map(|l| match citee(l, regles) {
            (t, true) => t,
            (t, false) => format!("{} ({})", socle::texte::euros(l.montant.abs()), t),
        })
        .collect();
    if !retranches.is_empty() {
        phrase += &format!(", moins {}", et(&retranches));
    }
    // Le contrat se poursuit apres le mois.
    if let PlaceDuMois::Premier | PlaceDuMois::Milieu = e.place_du_mois()? {
        let quand = e.mois.libelle(socle::mois::Graphie::Accentuee);
        if !e.planning.is_empty() {
            let n = e.planning.len();
            phrase += &format!(
                " pour {} et, pour {} du planning, payée{} dans {} mois, le même montant",
                quand,
                if n > 1 { format!("les {} dates suivantes", n) } else { "la date suivante".to_string() },
                if n > 1 { "s" } else { "" },
                if n > 1 { "leur" } else { "son" }
            );
        } else {
            phrase += &format!(" pour {} et, pour les dates suivantes du planning, payées dans leur mois, le même montant", quand);
        }
    }
    Ok(phrase)
}

/// Ce que le contrat verse EN PLUS du brut -- les lignes non soumises qui s'ajoutent (defraiements,
/// indemnites hors assiette), convenues comme le reste, chacune son total puis ce qui le fait (`ligne_citee`) :
/// « 80,00 € de repas (4 × 20,00 €) ». `None` sans elles : l'alinea du modele qui les dit ne s'ecrit pas
/// (`[si remuneration.hors_brut]`). Une ligne qui retranche (un acompte) n'est pas une clause du contrat.
pub(crate) fn remuneration_hors_brut(remuneration: &[LigneBrut], regles: &droit::catalogue::Regles) -> Option<String> {
    let morceaux: Vec<String> =
        remuneration.iter().filter(|l| !fait_le_brut(l) && l.montant > Montant::ZERO).map(|l| ligne_citee(l, regles)).collect();
    (!morceaux.is_empty()).then(|| et(&morceaux))
}

/// « le mois d'octobre 2026 » quand le contrat se poursuit apres le mois : le total et le net sont ceux de ce mois.
fn periode_remuneration(e: &Engagement) -> R<Option<String>> {
    if let PlaceDuMois::Seul | PlaceDuMois::Dernier = e.place_du_mois()? {
        return Ok(None);
    }
    let mois = e.mois;
    let nom = mois.nom(socle::mois::Graphie::Accentuee);
    let de = if nom.chars().next().is_some_and(|c| "aeiouyâàéèêîôû".contains(c)) { "d'" } else { "de " };
    Ok(Some(format!("le mois {}{} {}", de, nom, mois.annee())))
}

/// CE QUE LES LIGNES DE L'ENGAGEMENT `e` DISENT DE CHAQUE JOUR, dans l'ordre des lignes (« 4 heures », « 1 cachet de répétition ») :
/// la quantite de chacun de leurs jours (`engagement::LignePaie::quantites_des_jours`), dans le mot de sa rubrique
/// (`engagement::calcul::mot_de_la_quantite`), lue
/// au jour ou la carte l'ecrit (son premier jour, sinon le dernier jour du mois), puis le detail que le jour inscrit au
/// contrat (`engagement::ligne::DateDeLigne::detail` : « 1 cachet de répétition, 2 services de répétition de 3 heures »). Un jour
/// qu'aucune ligne ne compte (vide, ou nul) et dont aucune ne dit de detail n'y est pas.
fn quantites_par_jour(catalogues: &droit::catalogue::Catalogues, regles: &droit::catalogue::Regles, e: &Engagement) -> R<BTreeMap<Jour, Vec<String>>> {
    let mut out: BTreeMap<Jour, Vec<String>> = BTreeMap::new();
    for l in &e.lignes {
        // Les jours du contrat disent le travail convenu : une ligne qui ne change pas le contrat (une majoration, une
        // mention, que la paie de la periode porte sans avenant) n'y ajoute pas de jour ; sa remuneration, oui.
        if !l.change_le_contrat(regles)? {
            continue;
        }
        let jour = match l.premier_jour() {
            Some(j) => j,
            None => e.mois.dernier_jour(),
        };
        let r = catalogues.rubrique(l.rubrique(), &jour)?;
        // Le travail seul (cachets, heures, services) : les frais, primes et le reste ne disent pas une journee de
        // travail (Leandre, 25/11/2026 : « A », le travail seulement).
        if r.nature != droit::catalogue::NatureDeRubrique::Salaire {
            continue;
        }
        let quantites = l.quantites_des_jours(r.unite);
        for (i, d) in l.dates().iter().enumerate() {
            // Une ligne qui ne se compte pas jour par jour (`None`) ne dit la quantite d'aucun jour : seul son detail.
            let q = quantites.as_ref().and_then(|q| q.get(i).copied().flatten());
            let compte = q.filter(|q| !q.est_nul()).map(|q| format!("{} {}", q.dit(), engagement::calcul::mot_de_la_quantite(&r.libelle, r.unite, q)));
            let dit = match (compte, d.detail()) {
                (Some(c), Some(detail)) => format!("{}, {}", c, detail.trim()),
                (Some(c), None) => c,
                (None, Some(detail)) => detail.trim().to_string(),
                (None, None) => continue,
            };
            out.entry(d.jour()).or_default().push(dit);
        }
    }
    Ok(out)
}

/// Les jours joues, chacun avec ce que les lignes en disent (« 26/11/2026 (1 cachet et 4 heures) », « 18/11/2026
/// (1 cachet de répétition, 2 services de répétition de 3 heures) », `quantites_par_jour`), et OU chacun se joue quand ils different
/// (Leandre, 25/11/2026 : « Le contrat j'aimerais que ça apparaisse »).
fn dates_travail(catalogues: &droit::catalogue::Catalogues, regles: &droit::catalogue::Regles, e: &Engagement) -> R<String> {
    let par_jour = quantites_par_jour(catalogues, regles, e)?;
    let dite = |j: &Jour| match par_jour.get(j) {
        Some(q) => format!("{} ({})", j.jj_mm_aaaa(), et(q)),
        None => j.jj_mm_aaaa(),
    };
    let mut texte = if e.lieux_joues().len() < 2 {
        e.dates_du_contrat().iter().map(dite).collect::<Vec<_>>().join(", ")
    } else {
        let mut groupes = Vec::new();
        for (ou, jours) in e.dates_par_lieu(true) {
            let dates = et(&jours.iter().map(dite).collect::<Vec<_>>());
            groupes.push(if ou.is_empty() { dates } else { format!("{} à {}", dates, ou) });
        }
        groupes.join(", ")
    };
    if let (PlaceDuMois::Premier | PlaceDuMois::Milieu, true) = (e.place_du_mois()?, e.planning.is_empty()) {
        let fin = e.contrat().fin().ok_or_else(|| socle::refus!("contrat sans fin"))?;
        texte += &format!(", puis les dates du planning jusqu'au {}", fin.jj_mm_aaaa());
    }
    Ok(texte)
}

/// L'article « Lieu de travail », qui suit ce que les dates ont dit.
fn lieu_du_contrat(e: &Engagement) -> String {
    let lieux = e.lieux_joues();
    match lieux.len() {
        0 => "au lieu de la représentation".to_string(),
        1 => format!("à {}", lieux[0]),
        _ => "aux lieux indiqués ci-dessus".to_string(),
    }
}

/// Les valeurs offertes au modele. La remuneration et son brut sont ceux que le contrat dit (`RemunerationDuContrat`), le
/// net celui de la paie calculee ; `fiche` celle du salarie telle qu'elle vaut pour cet engagement ; `numero`, celui que la paie
/// porte vraiment.
fn marqueurs(lu: &droit::contexte::LuDeLaCompagnie, ent: &ChampsEntreprise, fiche: &droit::fiche::FicheSalarie, sp: &droit::fiche::Spectacle, paie: &Paie, numero: Option<&NumeroContrat>) -> R<Valeurs> {
    let e = &paie.engagement;
    let catalogues = lu.catalogues()?;
    let regles = &catalogues.regles();
    let dite = RemunerationDuContrat::de(paie, regles);
    let licence = ent.licence_spectacle.ecrite(&ent, droit::fiche::CaseEntreprise::LicenceSpectacle)?.to_string();
    let mut m = parties(ent, fiche, paie.salarie.metier_de_la_paie()?.as_ref(), Some(sp), e, numero)?;
    let mut poser = |k: Marqueur, v: String| {
        m.insert(k, v);
    };
    poser(Marqueur::EmployeurLicence, licence);
    // Le numero sous lequel la compagnie est affiliee a la Caisse : son numero d'adherent (`conges_spectacles::adherent`).
    poser(Marqueur::EmployeurCongesspectacles, crate::conges_spectacles::adherent(ent)?);
    poser(Marqueur::ContratFin, e.contrat().fin().ok_or_else(|| socle::refus!("contrat sans fin"))?.jj_mm_aaaa());
    poser(Marqueur::ContratDatesTravail, dates_travail(catalogues, regles, e)?);
    poser(Marqueur::ContratLieu, lieu_du_contrat(e));
    // Le jour du versement que la paie dit (`engagement::Engagement::versement_dit`, que sa forme ecrite porte).
    let paiement = e.versement_dit()?.ok_or_else(|| socle::echec::cle("Un engagement ne se relit pas : le revalider.", "date_paiement"))?;
    poser(Marqueur::ContratDatePaiement, paiement.jj_mm_aaaa());
    poser(Marqueur::RemunerationDetail, remuneration_detaillee(&dite.lignes, e, regles)?);
    if let Some(p) = periode_remuneration(e)? {
        poser(Marqueur::RemunerationPeriode, p);
    }
    if let Some(h) = remuneration_hors_brut(&dite.lignes, regles) {
        poser(Marqueur::RemunerationHorsBrut, h);
    }
    poser(Marqueur::RemunerationCachets, socle::grandeurs::ecrit::sans_zero::dit(e.cachets));
    // Sans taux de cachet, pas de marqueur : un modele qui le cite se refuse (`contrat::refuser_ce_que_le_modele_tairait`).
    if let Some(t) = e.taux_cachet {
        // Le montant d'un cachet, le taux de sa ligne (`socle::texte::chiffres_du_taux`).
        poser(Marqueur::RemunerationTauxCachet, socle::texte::chiffres_du_taux(t));
    }
    poser(Marqueur::RemunerationBrut, chiffres_en_euros(dite.brut));
    poser(Marqueur::RemunerationNetEstime, chiffres_en_euros(paie.net_a_payer));
    poser(Marqueur::SpectacleTitre, sp.titre.ecrite(&sp, droit::fiche::CaseSpectacle::Titre).map(str::to_string)?);
    // LE NUMERO D'OBJET se reporte sur le contrat « a chaque fois que cela est possible » (annexes VIII et X, art. 47 § 3 :
    // atelier/reference/sources/plafond-intermittents/unedic-annexe8-convention-20241115.txt l. 1183-1184, et l'annexe X,
    // l. 1161-1162) : un spectacle qui n'en a pas encore fait son contrat, qui n'en dit rien. Le bulletin, lui, l'exige
    // (`exige_par` de `champs-base.json`). Sans numero, pas de valeur : l'alinea qui le dit ne s'ecrit pas.
    if let Some(n) = sp.numero_objet.dite() {
        poser(Marqueur::SpectacleNumeroObjet, n.to_string());
    }
    // LA PREMIERE REPRESENTATION PREVUE se lit, comme le titre, dans la fiche du spectacle au jour ou le contrat se
    // fabrique ; elle ne s'imprime que pour un engagement a qui elle se dit (`engagement::premiere::se_dit_pour`, ce qui
    // montre sa case sur la carte). Le contrat parti et le contrat a jour la lisent de la meme fiche
    // (`valeurs_de_la_paie`, appele avec le meme contexte des deux cotes) : une date changee dans la fiche ne les fait
    // pas differer, et ne demande donc aucun avenant. Sans elle, pas de valeur : l'alinea qui la dit ne s'ecrit pas.
    if let Some(j) = sp.premiere_representation.dite() {
        if engagement::premiere::se_dit_pour(&lu.racine, &lu.catalogues, regles, &sp.cle, &e.lignes, e.contrat().debut())? {
            poser(Marqueur::SpectaclePremiere, j.jj_mm_aaaa());
        }
    }
    Ok(m)
}

/// Les parties au contrat, quelle que soit sa nature : l'employeur, sa convention et son signataire, le salarie, le
/// numero et le premier jour du contrat. `sp` : le spectacle (`None` pour un contrat qui n'en a pas). La convention se
/// nomme comme le bareme du mois de la paie qui ecrit le document la nomme (`bareme::libelle_convention`) : le premier
/// mois d'un contrat pour le contrat, le mois de l'avenant pour un avenant -- un contrat commence avant le logiciel n'a
/// pas de bareme de son annee. `metier` : le metier de la paie (`SalarieDuContrat::metier_de_la_paie`).
pub(crate) fn parties(ent: &ChampsEntreprise, fiche: &droit::fiche::FicheSalarie, metier: Option<&droit::emplois::Metier>, sp: Option<&droit::fiche::Spectacle>, e: &Engagement, numero: Option<&NumeroContrat>) -> R<Valeurs> {
    let (idcc, convention) = convention_du_contrat(ent, sp, fiche, metier, &e.mois.premier_jour())?;
    let sig = ent.signataire.exigee(&ent, droit::fiche::CaseEntreprise::Signataire)?;
    let mut m = Valeurs::new();
    let mut poser = |k: Marqueur, v: String| {
        m.insert(k, v);
    };
    poser(Marqueur::EmployeurRaisonSociale, ent.raison_sociale.ecrite(&ent, droit::fiche::CaseEntreprise::RaisonSociale).map(str::to_string)?);
    let complement = ent.complement_adresse_affichage.remplie().or(ent.complement_adresse.remplie());
    poser(Marqueur::EmployeurAdresse, droit::fiche::avec_complement(lisible(&ent.adresse_affichage, &ent.adresse, &ent, droit::fiche::CaseEntreprise::Adresse)?, complement));
    poser(Marqueur::EmployeurCodePostal, ent.code_postal.ecrite(&ent, droit::fiche::CaseEntreprise::CodePostal).map(str::to_string)?);
    poser(Marqueur::EmployeurCommune, lisible(&ent.commune_affichage, &ent.commune, &ent, droit::fiche::CaseEntreprise::Commune)?);
    poser(Marqueur::EmployeurSiret, ent.siret.ecrite(&ent, droit::fiche::CaseEntreprise::Siret).map(str::to_string)?);
    poser(Marqueur::EmployeurNaf, ent.naf.ecrite(&ent, droit::fiche::CaseEntreprise::Naf).map(str::to_string)?);
    poser(Marqueur::EmployeurIdcc, idcc.to_string());
    poser(Marqueur::EmployeurConvention, convention);
    poser(
        Marqueur::EmployeurSignataire,
        format!("{} {}", lisible(&sig.prenom_affichage, &sig.prenom, &droit::fiche::LeSignataire, droit::fiche::CaseSignataire::Prenom)?, lisible(&sig.nom_affichage, &sig.nom, &droit::fiche::LeSignataire, droit::fiche::CaseSignataire::Nom)?),
    );
    let fonction = sig.fonction.ecrite(&droit::fiche::LeSignataire, droit::fiche::CaseSignataire::Fonction).map(str::to_string)?;
    // « en qualité d'administratrice », « de président » : l'élision devant la fonction de qui signe.
    poser(Marqueur::EmployeurQualiteDe, de_devant(&fonction).to_string());
    poser(Marqueur::EmployeurSignataireFonction, fonction);
    // La case du salarie au bas du contrat : « L'artiste » d'un engagement ; celui d'un permanent dit « Le salarié »
    // (`contrat_ecrit::marqueurs_au_mois`, qui suit).
    poser(Marqueur::SalarieCaseSignature, "L'artiste".into());
    let s = fiche;
    poser(Marqueur::SalarieNom, s.nom.ecrite(&s, droit::fiche::CaseSalarie::Nom).map(str::to_string)?);
    poser(Marqueur::SalariePrenom, lisible(&s.prenom_affichage, &s.prenom, &s, droit::fiche::CaseSalarie::Prenom)?);
    poser(Marqueur::SalarieNomComplet, format!("{} {}", lisible(&s.prenom_affichage, &s.prenom, &s, droit::fiche::CaseSalarie::Prenom)?, s.nom.ecrite(&s, droit::fiche::CaseSalarie::Nom).map(str::to_string)?));
    poser(Marqueur::SalarieDateNaissance, s.date_naissance.exigee(&s, droit::fiche::CaseSalarie::DateNaissance)?.jj_mm_aaaa());
    poser(Marqueur::SalarieLieuNaissance, lisible(&s.lieu_naissance_affichage, &s.lieu_naissance, &s, droit::fiche::CaseSalarie::LieuNaissance)?);
    poser(Marqueur::SalarieAdresse, lisible(&s.adresse_affichage, &s.adresse, &s, droit::fiche::CaseSalarie::Adresse)?);
    // En France, le code postal et la commune ; a l'etranger, le code de distribution, la localite et le pays.
    let commune = s.commune_affichage.remplie().or(s.commune.portee());
    let (code, ville) = s.ville_de_residence(commune)?;
    poser(Marqueur::SalarieCodePostal, code);
    poser(Marqueur::SalarieCommune, ville);
    // Le numero technique temporaire n'a rien a faire ici : un salarie pas encore immatricule lit
    // ce qui est vrai.
    poser(
        Marqueur::SalarieNir,
        match s.nir.remplie() {
            Some(nir) => format!("{}{}", nir, s.nir_cle.ecrite(&s, droit::fiche::CaseSalarie::NirCle)?),
            None => "en cours d'immatriculation".to_string(),
        },
    );
    let emploi_texte = lisible(&s.emploi_affichage, &s.emploi, &s, droit::fiche::CaseSalarie::Emploi)?;
    poser(Marqueur::SalarieEmploi, emploi_texte.to_lowercase());
    poser(Marqueur::SalarieQualiteDe, de_devant(&emploi_texte).to_string());
    poser(Marqueur::SalarieAccord, accord(s.sexe()).to_string());
    // Un numero que le moteur ne porte pas (contrat pas encore numerote) n'est pas devine ni pris au compteur (regle 4).
    let Some(numero) = numero.or(e.numero.as_ref()) else {
        return Err(socle::refus!(
            "Le contrat de {} du {} n'a pas de numéro (S21.G00.40.009) : il ne s'écrit pas. Valider l'engagement le lui donne.",
            e.salarie,
            e.contrat().debut().jj_mm_aaaa()
        ));
    };
    poser(Marqueur::ContratNumero, numero.to_string());
    poser(Marqueur::ContratDebut, e.contrat().debut().jj_mm_aaaa());
    Ok(m)
}

/// Le paragraphe tel qu'il se LIT sur le contrat imprime.
fn texte_brut(texte: &str, vals: &modele::Valeurs) -> R<String> {
    modele::texte_brut(texte, vals).map_err(crate::fabrique::echec)
}

// ------------------------------------------------- ce que l'avenant modifie

/// Un article du contrat qui a change depuis la version sur laquelle il est parti : son numero, son titre, et pour chaque
/// paragraphe change l'ancien texte, le nouveau et son rang dans l'article. Un alinea conditionnel qui n'etait pas ecrit
/// n'a pas d'ancien texte, celui qui ne l'est plus pas de nouveau : `avant` et `apres` n'ont pas toujours autant de textes.
/// `changes` : les champs de ces paragraphes qui ne valent plus la meme chose, ce que l'article dit donc
/// (`dit_par_un_article`).
pub struct Modification {
    pub numero: usize,
    pub article: String,
    pub avant: Vec<String>,
    pub apres: Vec<String>,
    pub blocs: Vec<usize>,
    pub changes: BTreeSet<Marqueur>,
}

/// Les articles du modele `m` dont un paragraphe s'ecrit autrement avec les valeurs d'aujourd'hui (`apres`) qu'avec celles
/// de la version sur laquelle le contrat est parti (`avant`), dans l'ordre du modele.
pub fn modifications(m: &Modele, avant: &Valeurs, apres: &Valeurs) -> R<Vec<Modification>> {
    let change = |k: &Marqueur| avant.get(k) != apres.get(k);
    let (avant, apres) = (&pour_la_fabrique(avant), &pour_la_fabrique(apres));
    let mut out = Vec::new();
    for (i, (titre, corps)) in m.articles.iter().enumerate() {
        // Le numero que le contrat signe lui donne ; un paragraphe qu'il taisait prend celui du texte a jour.
        let n = if modele::s_imprime(corps, avant) { m.numero_imprime(i, avant) } else { m.numero_imprime(i, apres) };
        let (mut anciens, mut neufs, mut blocs): (Vec<String>, Vec<String>, Vec<usize>) = (Vec::new(), Vec::new(), Vec::new());
        let mut changes = BTreeSet::new();
        for (i, bloc) in corps.iter().enumerate() {
            // Un alinea conditionnel ote ne s'ecrit pas (`modele::retenu`) : l'avenant ne le cite pas, ni avant s'il
            // n'y etait pas, ni apres s'il n'y est plus.
            let ecrit = |v: &modele::Valeurs| -> R<Option<String>> { modele::retenu(bloc, v).map(|t| texte_brut(t, v).map(|s| normaliser(&s))).transpose() };
            let (ancien, neuf) = (ecrit(avant)?, ecrit(apres)?);
            if ancien != neuf {
                anciens.extend(ancien);
                neufs.extend(neuf);
                blocs.push(i);
                changes.extend(crate::marqueurs::cites(bloc).into_iter().flatten().filter(change));
            }
        }
        if !blocs.is_empty() {
            out.push(Modification { numero: n, article: texte_brut(titre, apres)?, avant: anciens, apres: neufs, blocs, changes });
        }
    }
    Ok(out)
}

/// LA MODIFICATION D'UN APERCU D'AVENANT : un modele d'avenant ne s'imprime qu'avec ce qui change. L'apercu cite le
/// premier article que le contrat `m` imprime avec les valeurs `v`, tel qu'il est, avant comme apres : il montre la forme
/// de l'avenant, rien ne change.
pub fn modification_d_apercu(m: &Modele, v: &Valeurs) -> R<Modification> {
    let v = &pour_la_fabrique(v);
    let i = m.articles.iter().position(|(_, a)| modele::s_imprime(a, v)).ok_or_else(|| socle::refus!("Le modèle du contrat est vide : l'avenant n'a rien à citer."))?;
    let (titre, corps) = &m.articles[i];
    let mut textes = Vec::new();
    for bloc in corps {
        if let Some(t) = modele::retenu(bloc, v) {
            textes.push(normaliser(&texte_brut(t, v)?));
        }
    }
    Ok(Modification { numero: m.numero_imprime(i, v), article: texte_brut(titre, v)?, blocs: (0..textes.len()).collect(), avant: textes.clone(), apres: textes, changes: BTreeSet::new() })
}

/// La fiche Employeur, avec la licence du mois et les gabarits de la compagnie.
pub fn ent_du_mois(ctx: &Contexte, mois: Mois) -> droit::contexte::EntrepriseDuDocument {
    let mut ent = ctx.entreprise.clone();
    ent.licence_spectacle = ctx.licence(&mois.premier_jour());
    ctx.pour_un_modele(&ent)
}

/// LA FICHE EMPLOYEUR TELLE QU'UN CONTRAT DU `mois`, PARTI LE `jour`, L'A DITE : ce que la fiche datee portait ce jour-la
/// (son adresse, sa certification), avec la licence du mois (`ent_du_mois`) et les gabarits de la compagnie. L'ancien
/// texte d'un avenant cite ce qui a ete signe.
pub fn ent_du_contrat_parti(ctx: &Contexte, jour: &socle::date::Jour, mois: Mois) -> droit::contexte::EntrepriseDuDocument {
    let mut ent = ctx.entreprise_au(jour);
    ent.licence_spectacle = ctx.licence(&mois.premier_jour());
    ctx.pour_un_modele(&ent)
}

/// `contrat.marqueurs(p, ent)` pour une paie, celle du mois ou celle qu'une version partie a ecrite
/// (`engagement::etats::paie_ecrite_relue`). `numero` : le numero de contrat que la paie porte VRAIMENT (lu dans
/// l'archive), quand il differe de celui de son engagement. Le contrat d'un spectacle lit ses dates, ses cachets et son
/// spectacle ; celui d'un permanent son salaire au mois et sa duree du travail (`contrat_ecrit::marqueurs_au_mois`) ;
/// tous deux les mentions que la loi exige de tout contrat ecrit (`contrat_ecrit::poser_les_mentions`).
pub fn valeurs_de_la_paie(ctx: &Contexte, ent: &ChampsEntreprise, paie: &Paie, numero: Option<&NumeroContrat>) -> R<Valeurs> {
    let eng = &paie.engagement;
    let nat = eng.nature.proprietes()?;
    let fiche = ctx.fiche_de(&eng.salarie)?;
    let lue = emploi_de(&ctx.salarie_au(&fiche.id, &eng.contrat().debut())?, &eng.emploi)?;
    let regles = ctx.lu.regles()?;
    let mut m = match &eng.spectacle {
        Some(s) => {
            let sp = ctx.spectacle(s.as_str())?;
            marqueurs(&ctx.lu, ent, &lue, &sp, paie, numero)?
        }
        None => {
            let mut m = parties(ent, &lue, paie.salarie.metier_de_la_paie()?.as_ref(), None, eng, numero)?;
            crate::contrat_ecrit::marqueurs_au_mois(paie, &regles, &nat, &mut m)?;
            m
        }
    };
    crate::contrat_ecrit::poser_les_mentions(ctx, ent, &lue, eng, &nat, &mut m)?;
    Ok(m)
}

// ------------------------------------------- ce qui change, dit en clair

/// Un terme du contrat, tel que l'avenant le dit en clair : son titre, et son nom dans une phrase.
pub(crate) fn terme_nomme(terme: Champ) -> (&'static str, &'static str) {
    match terme {
        Champ::SalaireMensuel => ("Rémunération mensuelle brute", "la rémunération mensuelle brute"),
        Champ::GratificationHoraire => ("Gratification par heure", "la gratification par heure"),
        Champ::QuotiteContrat => ("Durée du travail", "la durée du travail"),
        Champ::QuotiteReference => ("Durée de référence", "la durée de référence"),
        Champ::ModaliteTempsTravail => ("Temps de travail", "la modalité du temps de travail"),
        Champ::Emploi => ("Emploi", "l'emploi"),
        Champ::Metier => ("Métier", "le métier"),
        Champ::Statut => ("Statut", "le statut"),
        Champ::Nature => ("Nature du contrat", "la nature du contrat"),
        Champ::MotifRecours => ("Motif de recours", "le motif de recours"),
        Champ::AnneeDApprentissage => ("Année d'apprentissage", "l'année d'apprentissage"),
        Champ::DiplomePrepare => ("Diplôme préparé", "le diplôme préparé"),
        Champ::FinDApprentissage => ("Période d'apprentissage", "la fin de la période d'apprentissage"),
        Champ::FinDeProfessionnalisation => ("Professionnalisation", "la fin de la professionnalisation"),
        Champ::BacPro => ("Diplôme du salarié", "le diplôme du salarié"),
        Champ::DejaCeNiveau => ("Diplôme déjà obtenu", "le diplôme déjà obtenu"),
        Champ::Lieu => ("Lieu de travail", "le lieu de travail"),
        Champ::Spectacle => ("Spectacle", "le spectacle"),
        Champ::PeriodeEssaiJours => ("Période d'essai", "la durée de la période d'essai, en jours,"),
        Champ::PersonneRemplacee => ("Personne remplacée", "la personne remplacée"),
        Champ::ClausesParticulieres => ("Clauses particulières", "les clauses particulières"),
        Champ::PrimeAnciennete => ("Prime d'ancienneté", "la prime d'ancienneté"),
        _ => ("Clause du contrat", "une clause du contrat"),
    }
}

/// La valeur d'un terme en clair : un montant en euros, une duree en heures par mois (S21.G00.40.013), une nature, un
/// motif ou un spectacle par son nom.
pub(crate) fn valeur_en_clair(ctx: &Contexte, nat: &droit::natures::Nature, terme: Champ, v: &Valeur) -> R<String> {
    let texte = match v {
        Valeur::Nature(n) => return Ok(n.proprietes()?.libelle.clone()),
        Valeur::Jour(j) => j.jj_mm_aaaa(),
        Valeur::Texte(s) => s.clone(),
        Valeur::Mois(c) => socle::grandeurs::ecrit::sans_zero::dit(*c),
        Valeur::Heures(h) => socle::grandeurs::ecrit::sans_zero::dit(*h),
        Valeur::HeuresParMois(h) => socle::grandeurs::ecrit::sans_zero::dit(*h),
        Valeur::Montant(m) => socle::texte::euros(*m),
        Valeur::ParMois(m) => socle::grandeurs::ecrit::sans_zero::dit(*m),
        Valeur::ParHeure(m) => socle::grandeurs::ecrit::sans_zero::dit(*m),
        Valeur::Jours(j) => socle::grandeurs::ecrit::sans_zero::dit(*j),
        Valeur::Duree(d) => d.jours_a_ecrire().to_string(),
        Valeur::Oui(true) => "oui".into(),
        Valeur::Oui(false) => "non".into(),
    };
    Ok(match terme {
        Champ::SalaireMensuel | Champ::GratificationHoraire => match v {
            // Le taux de la ligne du salaire de base, tel que le contrat le dit (`TauxDeLigne::dit`).
            Valeur::ParMois(m) => socle::texte::euros_du_taux(*m),
            Valeur::ParHeure(m) => socle::texte::euros_du_taux(*m),
            _ => return Err(socle::refus!("{} : un montant est attendu, lu {}", terme.nom(), texte)),
        },
        Champ::QuotiteContrat | Champ::QuotiteReference => match v {
            Valeur::HeuresParMois(h) => format!("{} heures par mois", socle::texte::virgule(*h)),
            _ => return Err(socle::refus!("{} : une durée en heures par mois est attendue, lu {}", terme.nom(), texte)),
        },
        Champ::MotifRecours => droit::natures::MotifDeRecours::du_code(&texte).and_then(|m| nat.libelle_motif_recours(m)).ok_or_else(|| socle::refus!("Motif de recours {} inconnu pour un {}.", texte, nat.libelle))?,
        Champ::Spectacle => {
            let sp = ctx.spectacle(&texte)?;
            sp.titre.ecrite(&sp, droit::fiche::CaseSpectacle::Titre)?.to_string()
        },
        Champ::Emploi => format!("« {} »", texte),
        _ => texte,
    })
}

/// UNE MODIFICATION DITE EN CLAIR (`changements_en_clair`) : le titre du terme, ses valeurs avant et apres (aucune quand
/// il n'en avait pas, ou n'en a plus), la phrase que l'avenant ecrit, le jour ; aucun article cite.
#[derive(Debug, Clone, Serialize)]
pub struct ChangementEnClair {
    pub article: String,
    pub phrase: String,
    pub jour: socle::date::Jour,
    pub avant: Vec<String>,
    pub apres: Vec<String>,
}

/// CE CHANGEMENT EST-IL DIT PAR UN ARTICLE CITE au mois `mois`, dont les champs `changes` ne valent plus la meme chose
/// (`Modification::changes`) ? Un terme, s'il est deja venu ce mois-la ; un jour, si c'est un jour de ce mois. Un terme
/// qu'aucun champ d'un modele n'ecrit (le statut) ne l'est jamais : il se dit en clair.
pub fn dit_par_un_article(c: &Changement, mois: Mois, changes: &BTreeSet<Marqueur>) -> bool {
    use Marqueur as M;
    let (venu, champs): (bool, &[Marqueur]) = match &c.quoi {
        CeQuiChange::Debut { .. } => (true, &[M::ContratDebut]),
        CeQuiChange::Fin { .. } => (true, &[M::ContratFin]),
        CeQuiChange::Jour { .. } => (
            c.depuis.mois_civil() == mois,
            &[M::ContratDatesTravail, M::RemunerationDetail, M::RemunerationCachets, M::RemunerationTauxCachet, M::RemunerationBrut, M::RemunerationHorsBrut],
        ),
        CeQuiChange::Terme(t) => (
            c.depuis.mois_civil() <= mois,
            match t.terme {
                Champ::Emploi | Champ::Metier => &[M::SalarieEmploi, M::ContratEmploi],
                Champ::Lieu => &[M::ContratLieu],
                Champ::Spectacle => &[M::SpectacleTitre],
                Champ::Nature => &[M::ContratNature],
                Champ::MotifRecours => &[M::ContratMotif],
                Champ::SalaireMensuel | Champ::GratificationHoraire => &[M::RemunerationDetail, M::RemunerationBrut],
                Champ::QuotiteContrat | Champ::QuotiteReference | Champ::ModaliteTempsTravail => &[M::ContratDureeTravail],
                Champ::PeriodeEssaiJours => &[M::ContratPeriodeEssai],
                Champ::PersonneRemplacee => &[M::ContratPersonneRemplacee],
                Champ::ClausesParticulieres => &[M::ContratClausesParticulieres],
                _ => &[],
            },
        ),
    };
    venu && champs.iter().any(|m| changes.contains(m))
}

/// CE QUI CHANGE DU CONTRAT, DIT EN CLAIR (`engagement::convenu`), un changement une phrase, quand aucun article ne le
/// dit : un contrat signe hors du logiciel, dont il ne connait pas le texte, ou un changement qu'aucun article cite n'ecrit
/// (`dit_par_un_article` ; code du travail R. 1221-40 : « un document indiquant ces modifications »,
/// `atelier/reference/sources/code-du-travail/xml/R1221-40.xml`).
pub fn changements_en_clair<'a>(ctx: &Contexte, nat: &droit::natures::Nature, changes: impl IntoIterator<Item = &'a Changement>) -> R<Vec<ChangementEnClair>> {
    let mut out = Vec::new();
    for c in changes {
        out.extend(changement_en_clair(ctx, nat, c)?);
    }
    Ok(out)
}

fn changement_en_clair(ctx: &Contexte, nat: &droit::natures::Nature, c: &Changement) -> R<Option<ChangementEnClair>> {
    let (titre, avant, apres, phrase) = match &c.quoi {
        CeQuiChange::Debut { avant, apres } => {
            let (a, b) = (avant.map(|j| j.jj_mm_aaaa()), apres.map(|j| j.jj_mm_aaaa()));
            let phrase = match (&a, &b) {
                (Some(a), Some(b)) => format!("Le contrat commence le {} au lieu du {}.", b, a),
                (None, Some(b)) => format!("Le contrat commence le {}.", b),
                (_, None) => "Le contrat ne dit plus son premier jour.".to_string(),
            };
            ("Début du contrat", a, b, phrase)
        }
        CeQuiChange::Fin { avant, apres } => {
            let (a, b) = (avant.map(|j| j.jj_mm_aaaa()), apres.map(|j| j.jj_mm_aaaa()));
            let phrase = match (&a, &b) {
                (Some(a), Some(b)) => format!("Le contrat finit le {} au lieu du {}.", b, a),
                (None, Some(b)) => format!("Le contrat finit le {}.", b),
                (_, None) => "Le contrat n'a plus de date de fin.".to_string(),
            };
            ("Fin du contrat", a, b, phrase)
        }
        CeQuiChange::Terme(t) => {
            let (titre, nom) = terme_nomme(t.terme);
            let dit = |v: &Option<Valeur>| v.as_ref().map(|x| valeur_en_clair(ctx, nat, t.terme, x)).transpose();
            let (a, b) = (dit(&t.avant)?, dit(&t.apres)?);
            let quand = format!("À compter du {}", t.jour.jj_mm_aaaa());
            let phrase = match (&a, &b) {
                (Some(a), Some(b)) => format!("{}, {} passe de {} à {}.", quand, nom, a, b),
                (None, Some(b)) => format!("{}, {} est : {}.", quand, nom, b),
                (Some(a), None) => format!("{}, {} n'est plus {}.", quand, nom, a),
                (None, None) => format!("{}, {} change.", quand, nom),
            };
            (titre, a, b, phrase)
        }
        CeQuiChange::Jour { avant, apres } => {
            let dites = |lignes: &[LignePaie]| -> R<Option<String>> {
                let dites = lignes.iter().map(|l| ligne_en_clair(ctx, l, &c.depuis)).collect::<R<Vec<String>>>()?;
                Ok((!dites.is_empty()).then(|| et(&dites)))
            };
            let (a, b) = (dites(avant)?, dites(apres)?);
            let date = match avant.iter().chain(apres).any(|l| l.premier_jour().is_some()) {
                true => format!("Le {}", c.depuis.jj_mm_aaaa()),
                false => format!("En {}", c.depuis.mois_civil().libelle(socle::mois::Graphie::Accentuee)),
            };
            let phrase = match (&a, &b) {
                (Some(a), Some(b)) if a == b => format!("{}, {}, compté autrement.", date, b),
                (Some(a), Some(b)) => format!("{}, {}, au lieu de {}.", date, b, a),
                (None, Some(b)) => format!("{}, {} en plus.", date, b),
                (Some(a), None) => format!("{}, {} en moins.", date, a),
                (None, None) => return Ok(None),
            };
            ("Travail et rémunération", a, b, phrase)
        }
    };
    Ok(Some(ChangementEnClair { article: titre.to_string(), phrase, jour: c.depuis, avant: avant.into_iter().collect(), apres: apres.into_iter().collect() }))
}

/// CE QU'UNE LIGNE COMPTE ET CE QU'ELLE PAIE, dans une phrase, au jour `jour` : ce qui se compte, par sa quantite (« 1
/// cachet de représentation à 150,00 € », « 1 service (3 h) à 90,00 € », `heures` : celles de chacun) ; le reste, par
/// son nom (« repas à 20,00 € », « 2 × repas à 20,00 € »).
pub(crate) fn compte_et_taux(ctx: &Contexte, l: &LignePaie, jour: &Jour, heures: Option<socle::grandeurs::HeuresParUnite>) -> R<String> {
    use droit::catalogue::Unite;
    let r = ctx.lu.catalogues()?.rubrique(l.rubrique(), jour)?;
    let nom = minuscule_initiale(&r.libelle);
    let mut dite = match l.quantite(r.unite) {
        Some(q) if !matches!(r.unite, Unite::Forfait | Unite::Pourcentage) => format!("{} {}", q.dit(), engagement::calcul::mot_de_la_quantite(&r.libelle, r.unite, q)),
        Some(q) if q != engagement::ligne::QuantiteDeLigne::Unites(socle::grandeurs::Unites::UNE) => format!("{} × {}", q.dit(), nom),
        _ => nom,
    };
    if let Some(heures) = heures {
        dite += &format!(" ({} h)", socle::texte::virgule(heures));
    }
    match (l.base(r.unite), l.taux(r.unite)) {
        (Some(base), Some(taux)) => dite += &format!(" ({} de {})", taux.dit(), socle::texte::euros(base)),
        (None, Some(taux)) => dite += &format!(" à {}", taux.dit()),
        (_, None) => {}
    }
    Ok(dite)
}

/// UNE LIGNE CONVENUE DU CONTRAT DANS UNE PHRASE, au jour `jour` (`compte_et_taux`), puis ou elle se joue et le detail du
/// jour, quand elle les dit.
fn ligne_en_clair(ctx: &Contexte, l: &LignePaie, jour: &Jour) -> R<String> {
    let jours: Vec<engagement::ligne::JourDeLigne> = l.dates().iter().map(engagement::ligne::DateDeLigne::ce_qu_il_dit).collect();
    let mut dite = compte_et_taux(ctx, l, jour, jours.iter().find_map(|j| j.heures))?;
    let ou: Vec<&str> = [jours.iter().find_map(|j| j.lieu.as_deref()), l.hors_de_la_metropole(), jours.iter().find_map(|j| j.detail.as_deref())].into_iter().flatten().collect();
    if !ou.is_empty() {
        dite += &format!(" ({})", ou.join(", "));
    }
    Ok(dite)
}
