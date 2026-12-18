//! LE CONTRAT ECRIT, quelle que soit sa nature : ce que la loi exige qu'il dise, et les valeurs qui le disent.
//!
//! Le contrat a duree determinee « est etabli par ecrit » avec ses mentions (code du travail L. 1242-12,
//! `atelier/reference/sources/code-du-travail/xml/L1242-12.xml`) ; tout salarie recoit par ecrit les informations
//! principales de sa relation de travail (L. 1221-5-1 ; leur liste, R. 1221-34 ; le renvoi aux textes, R. 1221-35 :
//! `xml/L1221-5-1.xml`, `xml/R1221-34.xml`, `xml/R1221-35.xml`) ; le contrat a temps partiel dit sa duree et sa
//! repartition (L. 3123-6, `xml/L3123-6.xml`). Chaque nature de `contrats-base.json` dit son modele de base et ses
//! mentions obligatoires, chacune par son marqueur (`contrat_ecrit`) : un modele -- la base ou un modele special de la
//! compagnie -- qui n'en cite pas une ne fait pas de contrat (le verificateur, `manques`).
//!
//! Ici, les valeurs propres au contrat d'un permanent (`marqueurs_au_mois` : son salaire au mois, sa duree du travail,
//! son motif et son terme), celles que tout contrat ecrit porte (`poser_les_mentions` : la categorie d'emploi, la
//! periode d'essai, les organismes, les mentions de renvoi, les clauses particulieres), et la liste des champs qu'un
//! modele peut citer (`champs_des_modeles`), que l'ecran montre a qui ecrit le sien.

use droit::fiche::Lue as _;
use serde::Serialize;

use crate::marqueurs::{ModeleLu, Valeurs};
use droit::marqueurs::Marqueur;

use crate::avenant::{de_devant, et, fait_le_brut, ligne_citee, minuscule_initiale, remuneration_hors_brut};
use socle::texte::chiffres_en_euros;
use droit::contexte::Contexte;
use droit::natures::{self, Nature, NatureDeContrat};
use engagement::calcul::Paie;
use engagement::Engagement;
use socle::echec::{erreur, Classe, R};
use socle::grandeurs::Montant;

/// Un texte de l'engagement, non vide (ses blancs ote).
fn texte(t: Option<&str>) -> Option<&str> {
    t.map(str::trim).filter(|s| !s.is_empty())
}

/// Ce que la saisie dit du contrat ecrit (`engagement::ContratEcrit`), non vide.
fn ecrit(eng: &Engagement, quoi: fn(&engagement::ContratEcrit) -> Option<&str>) -> Option<String> {
    texte(quoi(&eng.ecrit)).map(str::to_string)
}

/// La duree de la periode d'essai que la saisie dit, non nulle.
fn periode_essai(eng: &Engagement) -> Option<String> {
    let jours = eng.ecrit.periode_essai_jours.filter(|j| !j.nulle())?;
    Some(jours.jours_a_ecrire().to_string())
}

/// Qui le contrat nomme, pour un refus : les parties le posent toujours (`avenant::parties`).
fn qui(m: &Valeurs) -> R<String> {
    posee(m, Marqueur::SalarieNomComplet)
}

/// Une valeur que les parties ont posee (`avenant::parties`).
fn posee(m: &Valeurs, k: Marqueur) -> R<String> {
    m.get(&k).cloned().ok_or_else(|| socle::refus!("le contrat n'a pas de valeur {}", k))
}

/// QUEL TEXTE DU CONTRAT S'ECRIT : celui d'un contrat qu'on conclut (`Neuve`), qui se verifie contre tout ce
/// qu'exige sa conclusion (l'accord qui l'institue, le cadre, sa duree, ses mentions,
/// `poser_l_accord_du_cdd_a_objet_defini`) ; le texte qu'une version partie a fait signer (`Conclu`, l'ancien texte
/// d'un avenant, `routes::contrats`), qui ne se reverifie pas : il est signe, et se redit tel qu'il s'ecrivait quand il
/// est parti (AGENTS, « Une mise à jour ne ferme jamais une compagnie ») ; ou le texte neuf qu'un avenant donne a ce
/// contrat (`Avenant`), qui garde la forme sous laquelle il a ete conclu (`FormeDuContratParti`) : un avenant ne
/// rejuge pas la conclusion du contrat signe, il ne verifie que ce qu'il change (la duree d'un CDD a objet defini dont
/// il change le debut ou la fin, L. 1242-8-2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Redaction {
    Neuve,
    Conclu,
    Avenant(FormeDuContratParti),
}

/// LA FORME SOUS LAQUELLE UN CONTRAT EST PARTI, que le texte neuf de son avenant garde (`Redaction::Avenant`) : s'il
/// est parti en CDD a objet defini, avec ses mentions (sinon, un contrat a terme, `ContratFin`), et les bornes qu'il a
/// signees, auxquelles l'avenant se compare pour savoir s'il change sa duree. Elle ne se fait que du contrat parti
/// (`de`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormeDuContratParti {
    a_objet_defini: bool,
    debut: socle::date::Jour,
    fin: Option<socle::date::Jour>,
}

impl FormeDuContratParti {
    /// La forme du contrat `parti`, l'engagement de la version qui a fait signer son texte.
    pub fn de(parti: &Engagement) -> R<FormeDuContratParti> {
        let nat = parti.nature.proprietes()?;
        let c = parti.contrat();
        Ok(FormeDuContratParti { a_objet_defini: a_objet_defini(parti, &nat, Redaction::Conclu), debut: c.debut(), fin: c.fin() })
    }

    /// L'avenant `eng` change-t-il les bornes signees, donc la duree du contrat ?
    fn duree_changee(&self, eng: &Engagement) -> bool {
        let c = eng.contrat();
        c.debut() != self.debut || c.fin() != self.fin
    }
}

/// LE CONTRAT EST-IL UN CDD A OBJET DEFINI, dont le texte porte les mentions de L1242-12-1 ? Son motif de recours le dit
/// (`Nature::motif_a_objet_defini`). Un contrat conclu dont la saisie ne dit aucune des trois cases de ces mentions
/// (le projet, les taches, l'evenement de fin : un contrat de ce motif ne se conclut pas sans elles, `marqueurs_au_mois`)
/// est parti quand elles n'existaient pas : un CDD de ce motif s'ecrivait alors comme les autres, avec son terme, sans
/// l'accord ni les trois cases, et c'est ce texte que l'avenant redit et modifie, dans la forme du contrat parti.
fn a_objet_defini(eng: &Engagement, nat: &Nature, redaction: Redaction) -> bool {
    if !eng.motif_recours.is_some_and(|c| nat.motif_a_objet_defini(c)) {
        return false;
    }
    match redaction {
        Redaction::Neuve => true,
        Redaction::Conclu => {
            let e = &eng.ecrit;
            !(e.objet_defini_projet.is_none() && e.objet_defini_taches.is_none() && e.objet_defini_fin.is_none())
        }
        Redaction::Avenant(parti) => parti.a_objet_defini,
    }
}

/// CE QUE LE CDD A OBJET DEFINI DEMANDE A LA CONVENTION ET A L'ENGAGEMENT, pose ou refuse en le nommant : l'accord de
/// branche qui l'institue (L1242-2, 6° ; son intitule, L1242-12-1, 2°), pour l'annexe de la compagnie quand il ne vaut
/// que pour une (`CddAObjetDefini::annexe`) ; un emploi de cadre au sens de la convention (L1242-2, 6° : « Recrutement
/// d'ingénieurs et de cadres, au sens des conventions collectives » ; le classement conventionnel de son metier,
/// S21.G00.40.002) ; sa duree, de sa date de debut a sa fin previsible (L1242-8-2, `DureeDUnObjetDefini`) ; le numero de
/// certification de l'employeur quand l'accord le met au contrat (3252, annexe IV, art. 2.3, 1°). Textes :
/// `atelier/reference/sources/legi-extrait-20261217/legi-extrait-code-du-travail-cdd-objet-defini-20261217.md`.
/// Le texte d'un contrat deja parti, que l'avenant redit (`Redaction::Conclu`), ne se reverifie pas contre ces
/// conditions : il redit l'accord et le numero de certification qu'il porte, et rien ne lui est refuse. Le texte neuf
/// qu'un avenant donne (`Redaction::Avenant`) les redit de meme ; seule sa duree se verifie, quand il change les
/// bornes que le contrat a signees.
fn poser_l_accord_du_cdd_a_objet_defini(
    eng: &Engagement,
    nat: &Nature,
    code: natures::MotifDeRecours,
    ent: &droit::fiche::ChampsEntreprise,
    sal: &droit::fiche::ChampsSalarie,
    redaction: Redaction,
    nom: &str,
    m: &mut Valeurs,
) -> R<()> {
    let idcc = ent.idcc.dite();
    if redaction != Redaction::Neuve {
        if let Redaction::Avenant(parti) = redaction {
            if parti.duree_changee(eng) {
                verifier_la_duree(eng, nat, code, nom)?;
            }
        }
        if let Some(clause) = droit::clauses::cdd_a_objet_defini(idcc)? {
            let annexe_juste = clause.annexe.is_none_or(|a| ent.annexe_convention.dite().copied() == Some(a));
            if annexe_juste {
                m.insert(Marqueur::ContratObjetDefiniAccord, clause.accord);
                if clause.certification_au_contrat == Some(true) {
                    if let Some(numero) = ent.certification_sociale.dite().map(|s| s.trim()).filter(|s| !s.is_empty()) {
                        m.insert(Marqueur::EmployeurCertification, numero.to_string());
                    }
                }
            }
        }
        return Ok(());
    }
    let clause = droit::clauses::cdd_a_objet_defini(idcc)?.ok_or_else(|| {
        socle::refus!(
            "Le contrat de {} est un CDD à objet défini : il porte « l'intitulé et les références de l'accord collectif qui institue ce contrat » (L. 1242-12-1, 2°), et le logiciel ne connaît pas d'accord qui l'institue dans {} (L. 1242-2, 6° : un accord de branche étendu ou, à défaut, un accord d'entreprise). Choisir un autre motif de recours sur la carte. Rien n'est écrit.",
            nom,
            droit::clauses::nom(idcc)
        )
    })?;
    if let Some(annexe) = clause.annexe {
        match ent.annexe_convention.dite().copied() {
            Some(a) if a == annexe => {}
            Some(a) => {
                return Err(socle::refus!(
                    "Le contrat de {} est un CDD à objet défini, que {} n'institue que pour son annexe {} ({}) ; la fiche Employeur range la compagnie dans l'annexe {}. Choisir un autre motif de recours sur la carte. Rien n'est écrit.",
                    nom,
                    droit::clauses::nom(idcc),
                    droit::fiche::Choix::code(&annexe),
                    clause.article,
                    droit::fiche::Choix::code(&a)
                ))
            }
            None => {
                return Err(socle::refus!(
                    "Le contrat de {} est un CDD à objet défini, que {} n'institue que pour son annexe {} ({}) : dire l'annexe de la compagnie sur sa fiche Employeur (case « Annexe de la convention »). Rien n'est écrit.",
                    nom,
                    droit::clauses::nom(idcc),
                    droit::fiche::Choix::code(&annexe),
                    clause.article
                ))
            }
        }
    }
    if !sal.statut_conventionnel.dite().is_some_and(|s| s.cadre()) {
        return Err(socle::refus!(
            "Le contrat de {} est un CDD à objet défini, réservé aux ingénieurs et cadres au sens des conventions collectives (L. 1242-2, 6°), et ici {} ; le métier de son engagement n'est pas classé cadre. Choisir un autre motif de recours, ou un métier cadre, sur la carte. Rien n'est écrit.",
            nom,
            clause.reserve_a
        ));
    }
    verifier_la_duree(eng, nat, code, nom)?;
    m.insert(Marqueur::ContratObjetDefiniAccord, clause.accord);
    if clause.certification_au_contrat == Some(true) {
        let numero = ent.certification_sociale.dite().map(|s| s.trim()).filter(|s| !s.is_empty()).ok_or_else(|| {
            socle::refus!(
                "Le contrat de {} est un CDD à objet défini : il porte, pour l'employeur, « la référence du numéro de certification professionnelle » ({}, annexe IV, art. 2.3, 1°). Le saisir sur la fiche Employeur (case « Numéro de certification sociale »). Rien n'est écrit.",
                nom,
                droit::clauses::nom(idcc)
            )
        })?;
        m.insert(Marqueur::EmployeurCertification, numero.to_string());
    }
    Ok(())
}

/// LA DUREE D'UN CDD A OBJET DEFINI, de sa date de debut a sa fin previsible (L1242-8-2, `DureeDUnObjetDefini`) :
/// refusee, en le nommant, hors de ses bornes.
fn verifier_la_duree(eng: &Engagement, nat: &Nature, code: natures::MotifDeRecours, nom: &str) -> R<()> {
    let duree = nat.duree_d_un_objet_defini(code).ok_or_else(|| socle::echec::livree(&natures::BASE, "motifs_recours.objet_defini"))?;
    if let Some(fin) = eng.contrat().fin() {
        let debut = eng.contrat().debut();
        let mois = socle::date::Anciennete::entre(&debut, &fin);
        let (min, max) = (socle::date::Anciennete::mois_fixes(duree.minimale_mois), socle::date::Anciennete::mois_fixes(duree.maximale_mois));
        if mois < min || mois > max {
            return Err(socle::refus!(
                "Le contrat de {} est un CDD à objet défini, conclu pour {} mois au moins et {} mois au plus (L. 1242-8-2) ; du {} à sa fin prévisible, le {}, il en compte {}. Corriger la date de fin de la carte. Rien n'est écrit.",
                nom,
                duree.minimale_mois,
                duree.maximale_mois,
                debut.jj_mm_aaaa(),
                fin.jj_mm_aaaa(),
                mois.mois_ecrits()
            ));
        }
    }
    Ok(())
}

/// Les valeurs du contrat d'un permanent, paye au mois, que les parties (`avenant::parties`) ne portent pas : le motif
/// et le terme d'un CDD, le lieu, la remuneration, sa periodicite, la duree du travail ; la remuneration, le brut et le
/// net sont ceux de la paie `paie` du mois.
pub fn marqueurs_au_mois(paie: &Paie, regles: &droit::catalogue::Regles, nat: &Nature, ent: &droit::fiche::ChampsEntreprise, sal: &droit::fiche::ChampsSalarie, redaction: Redaction, m: &mut Valeurs) -> R<()> {
    let eng = &paie.engagement;
    let nom = qui(m)?;
    // Le CDD a objet defini (L1242-2, 6°) n'a pas de terme precis : il « a pour terme [...] la réalisation de l'objet
    // pour lequel il a été conclu » (L1242-7) ; sa date de fin est sa fin previsible, dont le contrat fait mention
    // (L1242-12-1, 3°).
    let objet_defini = a_objet_defini(eng, nat, redaction);
    // LE TERME (L1242-12, 2°) : un contrat a duree determinee le dit ; un CDI n'en a pas.
    match eng.contrat().fin() {
        Some(f) if objet_defini => {
            m.insert(Marqueur::ContratFinPrevisible, f.jj_mm_aaaa());
        }
        Some(f) => {
            m.insert(Marqueur::ContratFin, f.jj_mm_aaaa());
        }
        None if objet_defini => return Err(socle::refus!("Le contrat de {} est un CDD à objet défini sans date de fin : il dit la durée prévisible de son projet (L. 1242-12-1, 3°). Rien n'est écrit.", nom)),
        None if !nat.duree_indeterminee => return Err(socle::refus!("Le contrat de {} ({}) n'a pas de date de fin : un contrat à durée déterminée dit son terme (L. 1242-12, 2°). Rien n'est écrit.", nom, nat.libelle)),
        None => {}
    }
    // LE MOTIF (L1242-12, premier alinea) et, pour un remplacement, la personne remplacee (1°).
    if nat.motif_recours_exige() {
        let code = eng.motif_recours.ok_or_else(|| socle::refus!("Le contrat de {} ne dit pas son motif de recours : un CDD « comporte la définition précise de son motif » (L. 1242-12). Le choisir dans l'engagement (Plus d'options › Motif de recours). Rien n'est écrit.", nom))?;
        let libelle = nat.libelle_motif_recours(code).ok_or_else(|| socle::refus!("Motif de recours {} inconnu pour un {}.", code, nat.libelle))?;
        m.insert(Marqueur::ContratMotif, minuscule_initiale(&libelle));
        if nat.motif_de_remplacement(code) {
            let qui_remplace = ecrit(eng, |c| c.personne_remplacee.as_deref()).ok_or_else(|| {
                socle::refus!("Le contrat de {} est conclu pour un remplacement : il comporte « le nom et la qualification professionnelle de la personne remplacée » (L. 1242-12, 1°). L'écrire dans l'engagement (Plus d'options › Personne remplacée). Rien n'est écrit.", nom)
            })?;
            m.insert(Marqueur::ContratPersonneRemplacee, qui_remplace);
        }
        // LE CDD A OBJET DEFINI (L1242-12-1) : l'accord qui l'institue (2°), le projet (3°), les taches (4°), l'evenement
        // ou le resultat qui y met fin (5°) ; sa duree previsible (3°) est sa fin, posee ci-dessus. Sa mention (1°) est
        // le libelle de son motif.
        if objet_defini {
            poser_l_accord_du_cdd_a_objet_defini(eng, nat, code, ent, sal, redaction, &nom, m)?;
            let mentions: [(Marqueur, Option<String>, &str, &str); 3] = [
                (Marqueur::ContratObjetDefiniProjet, ecrit(eng, |c| c.objet_defini_projet.as_deref()), "une clause descriptive du projet » (L. 1242-12-1, 3°)", "Projet"),
                (Marqueur::ContratObjetDefiniTaches, ecrit(eng, |c| c.objet_defini_taches.as_deref()), "la définition des tâches pour lesquelles le contrat est conclu » (L. 1242-12-1, 4°)", "Tâches"),
                (Marqueur::ContratObjetDefiniFin, ecrit(eng, |c| c.objet_defini_fin.as_deref()), "l'évènement ou le résultat objectif déterminant la fin de la relation contractuelle » (L. 1242-12-1, 5°)", "Évènement de fin"),
            ];
            for (marqueur, valeur, quoi, case) in mentions {
                match valeur {
                    Some(v) => {
                        m.insert(marqueur, v);
                    }
                    // Un contrat conclu, et le texte neuf de son avenant, redisent les mentions qu'il porte ; ils ne se
                    // refusent pas pour une mention que sa conclusion n'a pas eue.
                    None if redaction != Redaction::Neuve => {}
                    None => return Err(socle::refus!("Le contrat de {} est un CDD à objet défini : il comporte « {} L'écrire sur la carte de l'engagement (case « {} »). Rien n'est écrit.", nom, quoi, case)),
                }
            }
        }
    }
    // LE LIEU DE TRAVAIL (R1221-34, 2°) : celui que l'engagement dit ; sans lui, le siege de l'employeur (INFERENCE : un
    // permanent travaille la ou la compagnie est etablie, sauf si son engagement dit autre chose).
    let lieu = match texte(Some(&eng.lieu)) {
        Some(l) => format!("à {}", l),
        None => format!(
            "au siège de l'employeur, {}, {} {}",
            posee(m, Marqueur::EmployeurAdresse)?,
            posee(m, Marqueur::EmployeurCodePostal)?,
            posee(m, Marqueur::EmployeurCommune)?
        ),
    };
    m.insert(Marqueur::ContratLieu, lieu);
    // LA REMUNERATION ET SES COMPOSANTES (L1242-12, 7° ; R1221-34, 11°) : le salaire mensuel de base (le taux de la ligne
    // de salaire de base, pas son montant du mois, que le prorata d'une entree en cours de mois reduit), puis ce qui
    // s'y ajoute et fait le brut. Un mois coupe par un avenant a une ligne de salaire de base par periode, dans l'ordre
    // des jours : le contrat dit celui de la derniere, ses termes a partir de l'avenant.
    let mut morceaux = Vec::new();
    let mut base = None;
    let remuneration: Vec<&engagement::calcul::LigneBrut> = paie.remuneration.iter().collect();
    for l in remuneration.iter().copied().filter(|l| fait_le_brut(l)) {
        if l.conges_pris {
            continue;
        }
        if l.salaire_de_base {
            // Le taux du salaire de base, le salaire du mois entier.
            base = Some(format!("un salaire mensuel brut de {}", l.paiement.taux().dit()));
        } else if l.montant > Montant::ZERO {
            morceaux.push(ligne_citee(l, regles));
        }
    }
    if let Some(b) = base {
        morceaux.insert(0, b);
    }
    if morceaux.is_empty() {
        return Err(socle::refus!("Le contrat de {} ne dit aucune rémunération : la paie de son premier mois n'a pas de salaire de base. Rien n'est écrit.", nom));
    }
    m.insert(Marqueur::RemunerationDetail, et(&morceaux));
    if let Some(h) = remuneration_hors_brut(&remuneration, regles) {
        m.insert(Marqueur::RemunerationHorsBrut, h);
    }
    m.insert(Marqueur::RemunerationBrut, chiffres_en_euros(paie.brut));
    m.insert(Marqueur::RemunerationNetEstime, chiffres_en_euros(paie.net_a_payer));
    // LA PERIODICITE DU PAIEMENT (R1221-34, 11°) : une fois par mois (L3242-1). INFERENCE : par virement, comme le contrat
    // d'engagement le dit.
    m.insert(Marqueur::ContratPaiement, "chaque mois, par virement".into());
    m.insert(Marqueur::SalarieCaseSignature, "Le salarié".into());
    if let Some(p) = eng.versement_dit()? {
        m.insert(Marqueur::ContratDatePaiement, p.jj_mm_aaaa());
    }
    // LA DUREE DU TRAVAIL (R1221-34, 12°) : la quotite du contrat, en heures par mois ; sans elle, celle que la DSN
    // declare (S21.G00.40.013, `quotite`). Sous la duree de reference, c'est un temps partiel, dont le contrat dit la
    // repartition (L3123-6, 1°).
    use socle::grandeurs::Heures;
    let q = match eng.quotite_contrat {
        Some(q) => q,
        None => eng.quotite()?.heures("La durée du travail d'un contrat écrit")?,
    };
    let dites = socle::texte::virgule::<Heures>;
    // Le temps partiel comme la DSN le declare (S21.G00.40.014, `Engagement::modalite_temps_travail`) : la modalite
    // saisie, sinon une quotite sous la reference de l'entreprise, plafonnee a la duree legale ; sans reference, le temps
    // plein.
    let legale = nat.quotite_reference_defaut();
    let reference = match (eng.quotite_reference_saisie, legale) {
        (Some(r), Some(l)) => Some(r.min(l)),
        (r, l) => r.or(l),
    };
    let partiel = match eng.modalite_temps_travail_saisie {
        Some(m) => m == droit::natures::ModaliteDuTempsDeTravail::TempsPartiel,
        None => reference.is_some_and(|r| q < r),
    };
    let mut duree = format!("{} heures par mois", dites(q));
    if partiel {
        let plein = if let Some(r) = reference { format!(", pour {} à temps plein", dites(r)) } else { String::new() };
        let repartition = ecrit(eng, |c| c.repartition_horaire.as_deref()).ok_or_else(|| {
            socle::refus!(
                "Le contrat de {} est à temps partiel ({} heures par mois{}) : il dit « la répartition de la durée du travail entre les jours de la semaine ou les semaines du mois » (L. 3123-6, 1°). L'écrire dans l'engagement (Plus d'options › Répartition des horaires). Rien n'est écrit.",
                nom,
                dites(q),
                plein
            )
        })?;
        duree = format!("{}, à temps partiel, réparties ainsi : {}", duree, repartition);
    } else if legale.is_some_and(|l| q.a_deux_decimales() == l) {
        duree.push_str(", soit la durée légale de trente-cinq heures par semaine (article L. 3121-27 du code du travail)");
    }
    m.insert(Marqueur::ContratDureeTravail, duree);
    Ok(())
}

/// Un organisme que le contrat nomme : son nom, et son adresse quand la donnee la porte.
struct Organisme {
    nom: String,
    adresse: Option<String>,
}

impl Organisme {
    /// « Audiens Retraite, 74 rue Jean Bleuzen, 92177 Vanves Cedex ».
    fn nom_et_adresse(&self) -> Option<String> {
        self.adresse.as_ref().map(|a| format!("{}, {}", self.nom, a))
    }
}

/// Les organismes de la compagnie : ses versements et ses adhesions (`mur::organismes`), et la partie normative
/// livree (`organismes-base.json`), qui porte les adresses et les organismes que la branche designe.
struct Organismes {
    compagnie: droit::organismes::Organismes,
    idcc: Option<droit::fiche::Idcc>,
}

impl Organismes {
    fn lire(ctx: &Contexte, ent: &droit::fiche::ChampsEntreprise) -> R<Organismes> {
        Ok(Organismes { compagnie: mur::organismes(ctx)?, idcc: ent.idcc.clone() })
    }

    /// L'organisme de ce siret : son nom, et l'adresse que la donnee livree lui donne.
    fn par_siret(&self, siret: &droit::organismes::IdentifiantDOrganisme) -> Option<Organisme> {
        let v = self.compagnie.base.versement(siret)?;
        Some(Organisme { nom: v.nom.clone(), adresse: v.adresse.clone() })
    }

    /// La caisse de retraite complementaire : l'organisme a qui la compagnie verse la cotisation du regime unifie
    /// Agirc-Arrco (code 131 du bloc S21.G00.81, `organismes-base.json`).
    fn retraite(&self) -> Option<Organisme> {
        let v = self.compagnie.versements().iter().find(|v| v.codes81.iter().any(|c| *c == droit::code_cotisation::CodeCotisation81::AgircArrco.into()))?;
        self.par_siret(&v.siret)
    }

    /// L'organisme de l'adhesion `cle` (la prevoyance, la sante) : celui que la compagnie a enregistre, sinon celui que
    /// la branche designe (`organisme_fixe` des contrats de `organismes-base.json`). `None` : elle n'a pas ce contrat.
    fn adhesion(&self, cle: &droit::organismes::CleDeContrat) -> Option<Organisme> {
        let enregistre = self.compagnie.adhesions_prevoyance.iter().find(|a| a.cle == *cle).map(|a| &a.delegataire);
        let designe = || {
            self.compagnie.base.contrats_de(self.idcc.as_ref()).filter(|c| c.cle == *cle && c.organisme_fixe).find_map(|c| c.organisme.as_ref())
        };
        self.par_siret(enregistre.or_else(designe)?)
    }
}

/// Les valeurs que tout contrat ecrit porte, quelle que soit sa nature : la categorie d'emploi (R1221-34, 3°), le motif
/// d'un contrat d'usage, la periode d'essai (L1242-12, 6° ; R1221-34, 7°), les organismes de retraite complementaire et
/// de prevoyance (L1242-12, 8° ; R1221-34, 14°), les mentions de renvoi (R1221-34, 8° a 10° et 14°, que R1221-35 permet
/// de dire par un renvoi aux textes), et les clauses particulieres de l'engagement, s'il en dit (le modele les imprime
/// par un alinea `[si contrat.clauses_particulieres]`). `redaction` : le texte d'un contrat qu'on conclut, ou d'un
/// contrat deja conclu (`Redaction`).
pub fn poser_les_mentions(ctx: &Contexte, ent: &droit::fiche::ChampsEntreprise, sal: &droit::fiche::ChampsSalarie, eng: &Engagement, nat: &Nature, redaction: Redaction, m: &mut Valeurs) -> R<()> {
    let nom = qui(m)?;
    // LA CATEGORIE D'EMPLOI : le classement conventionnel (S21.G00.40.002), sinon le statut cadre ou non cadre de la
    // retraite complementaire (S21.G00.40.003), sinon le statut du spectacle (artiste, technicien).
    // Celle d'un mannequin : sa categorie dans la classification de la convention (CCN 3252, annexe V, art. 3.2.3, A, 2°,
    // et 3.3.2), que sa carte dit.
    let categorie_a_dire = engagement::carte::CarteValide::cases_de(nat.cle).iter().any(|(c, _)| *c == engagement::saisie::Champ::CategorieMannequin);
    let categorie = match (eng.ecrit.categorie_mannequin, categorie_a_dire) {
        (Some(c), _) => c.au_contrat(),
        (None, true) => {
            return Err(socle::refus!(
                "Le contrat de {} comporte « la catégorie du mannequin au regard de la classification » de la convention (CCN 3252, annexe V, art. 3.2.3, A, 2°). La choisir sur la carte de l'engagement (case « {} »). Rien n'est écrit.",
                nom,
                engagement::carte::libelle(engagement::saisie::Champ::CategorieMannequin)
            ))
        }
        (None, false) => match sal.statut_conventionnel.dite().map(|c| natures::categorie_d_emploi(*c, sal.statut.dite().copied())).transpose()?.flatten() {
            Some(c) => c,
            None => match sal.statut_categoriel_rc.dite() {
                Some(droit::fiche::StatutCategorielRc::Cadre | droit::fiche::StatutCategorielRc::Extension) => "cadre".to_string(),
                Some(droit::fiche::StatutCategorielRc::NonCadre) => "non cadre".to_string(),
                None => sal.statut.code().map(str::to_string).ok_or_else(|| {
                    socle::refus!("La fiche de {} ne dit pas sa catégorie d'emploi, que le contrat écrit porte (R. 1221-34, 3°) : choisir son métier dans la liste, ou saisir son classement conventionnel sur sa fiche. Rien n'est écrit.", nom)
                })?,
            },
        },
    };
    m.insert(Marqueur::SalarieCategorie, categorie);
    // LES PHRASES DE RENVOI de la nature (R. 1221-35) : une nature sans contrat ecrit n'en fait pas.
    let phrases = nat.phrases().ok_or_else(|| socle::refus!("La nature {} n'a pas de contrat écrit.", nat.libelle))?;
    if let Some(motif) = &phrases.motif {
        m.insert(Marqueur::ContratMotif, motif.clone());
    }
    m.insert(
        Marqueur::ContratPeriodeEssai,
        match periode_essai(eng) {
            Some(j) => format!("{} jour{}", j, if j == "1" { "" } else { "s" }),
            None => "aucune".into(),
        },
    );
    // LES ORGANISMES : le nom ET l'adresse (L1242-12, 8°) ; une adresse que la donnee ne porte pas ne se devine pas.
    let org = Organismes::lire(ctx, ent)?;
    let retraite = org.retraite().ok_or_else(|| socle::echec::refus_avec(format!("Le contrat de {} nomme sa caisse de retraite complémentaire (L. 1242-12, 8°), et la table livrée des versements n'en nomme aucune : le signaler au développeur. Rien n'est écrit.", nom), socle::echec::Lieu { fichier: Some(droit::organismes::BASE), cle: Some("131".into()), ..Default::default() }))?;
    let manque_adresse = |o: &Organisme| socle::refus!("Le contrat de {} donne « le nom et l'adresse » de {} (L. 1242-12, 8°), et cette adresse n'est pas connue du logiciel. Rien n'est écrit.", nom, o.nom);
    m.insert(Marqueur::OrganismesRetraite, retraite.nom_et_adresse().ok_or_else(|| manque_adresse(&retraite))?);
    use droit::organismes::{INTERBRANCHE, PREVOYANCE_PERMANENTS, SANTE_PERMANENTS, TSINTERMITTENTS};
    // Une nature hors de la prevoyance interbranche des intermittents (le mannequin, `Nature::hors_de_l_interbranche`)
    // n'en nomme aucune : son contrat dit l'organisme de prevoyance « le cas échéant » (CCN 3252, annexe V, art.
    // 3.2.3, A, 5°), et ses cotisations n'y vont pas.
    let (cle_prevoyance, cle_sante) = if nat.permanent() {
        (Some(&PREVOYANCE_PERMANENTS), Some(&SANTE_PERMANENTS))
    } else if !nat.hors_de_l_interbranche() {
        (Some(&INTERBRANCHE), Some(&TSINTERMITTENTS))
    } else {
        (None, None)
    };
    let prevoyance = cle_prevoyance.and_then(|c| org.adhesion(c));
    m.insert(
        Marqueur::OrganismesPrevoyance,
        match &prevoyance {
            Some(p) => p.nom_et_adresse().ok_or_else(|| manque_adresse(p))?,
            None => "aucun".into(),
        },
    );
    m.insert(Marqueur::MentionsFormation, phrases.formation.clone());
    // LA FIN ET LA RUPTURE : celles du CDD a objet defini, qui prend fin avec la realisation de son objet apres un delai
    // de prevenance (L1243-5) et peut se rompre a la date anniversaire (L1243-1, al. 2 ; L1242-12-1, 6° et 7°), sont les
    // siennes ; une nature qui offre ce motif sans les dire se signale au developpeur. L'accord qui l'institue les fixe
    // parfois autrement que la loi (3252, annexe IV, art. 2.6 : la rupture pour un motif reel et serieux a l'issue du 18e
    // ou du 24e mois seulement) : le contrat dit alors les siennes (`CddAObjetDefini::rupture`).
    let rupture = if a_objet_defini(eng, nat, redaction) {
        match droit::clauses::cdd_a_objet_defini(ent.idcc.dite())?.and_then(|c| c.rupture) {
            Some(r) => r,
            None => phrases.rupture_objet_defini.clone().ok_or_else(|| socle::echec::livree(&natures::BASE, "contrat_ecrit.phrases.rupture_objet_defini"))?,
        }
    } else {
        phrases.rupture.clone()
    };
    m.insert(Marqueur::MentionsRupture, rupture);
    let conges = phrases.conges.clone();
    let conges = if conges.contains("{congesspectacles}") { conges.replace("{congesspectacles}", &crate::conges_spectacles::adherent(ent)?) } else { conges };
    m.insert(Marqueur::MentionsConges, conges);
    // LES REGIMES OBLIGATOIRES ET LA PROTECTION SOCIALE COMPLEMENTAIRE (R1221-34, 14°) : le regime de base que la nature
    // declare (S21.G00.40.018, 200 : le regime general), la retraite complementaire, et les contrats collectifs.
    const REGIME_DE_BASE: natures::RubriqueDeLaNorme = natures::RubriqueDeLaNorme::du_moteur("S21.G00.40.018");
    let regime = match nat.code(REGIME_DE_BASE).as_deref() {
        Some("200") => "Le salarié est affilié au régime général de la sécurité sociale".to_string(),
        Some(autre) => return Err(socle::refus!("Le contrat de {} : le régime de base {} de la nature {} n'a pas de libellé pour le contrat écrit.", nom, autre, nat.libelle)),
        None => return Err(socle::refus!("Le contrat de {} : la nature {} ne dit pas son régime de base (S21.G00.40.018).", nom, nat.libelle)),
    };
    let aupres = |nom: &str| format!("auprès {}{}", de_devant(nom), nom);
    let mut protection = format!("{} ; sa retraite complémentaire est celle du régime Agirc-Arrco, {}", regime, aupres(&retraite.nom));
    let sante = cle_sante.and_then(|c| org.adhesion(c));
    let collectifs: Vec<String> = match (&prevoyance, &sante) {
        (Some(p), Some(s)) if p.nom == s.nom => vec![format!("de prévoyance et de frais de santé {}", aupres(&p.nom))],
        _ => [prevoyance.as_ref().map(|p| format!("de prévoyance {}", aupres(&p.nom))), sante.as_ref().map(|s| format!("de frais de santé {}", aupres(&s.nom)))].into_iter().flatten().collect(),
    };
    if !collectifs.is_empty() {
        protection.push_str(&format!(". Il bénéficie des garanties collectives {}, prévues par la convention collective", et(&collectifs)));
    }
    protection.push('.');
    m.insert(Marqueur::MentionsProtectionSociale, protection);
    if let Some(c) = ecrit(eng, |c| c.clauses_particulieres.as_deref()) {
        m.insert(Marqueur::ContratClausesParticulieres, c);
    }
    poser_ce_que_dit_le_contrat_d_un_mannequin(eng, nat, phrases, &nom, m)
}

/// CE QUE LE CONTRAT D'UN MANNEQUIN COMPORTE EN PLUS, pour une nature dont les mentions le demandent
/// (`contrat_ecrit.mentions` de `contrats-base.json`) : la definition precise de son objet (L. 7123-5,
/// `atelier/reference/sources/code-du-travail-numerique/ctn-L7123-5-20261217.txt`), la date de delivrance du contrat de
/// mise a disposition, la clause de rapatriement, les conditions de la vente ou de l'exploitation de l'enregistrement de
/// sa presentation, les essayages et preparations (CCN 3252, annexe V, art. 3.2.3, A, 1°, 4°, 6° et 7°,
/// KALIARTI000051948473). Une valeur que la carte ne dit pas ne s'ecrit pas : une mention due (ni `si_dite`) se refuse
/// alors en nommant sa case ; une mention `si_dite` ne s'imprime que dite.
fn poser_ce_que_dit_le_contrat_d_un_mannequin(eng: &Engagement, nat: &Nature, phrases: &natures::Phrases, nom: &str, m: &mut Valeurs) -> R<()> {
    use engagement::saisie::Champ;
    let dues: Vec<Marqueur> = nat.mentions_obligatoires().into_iter().flatten().filter(|x| x.si_dite != Some(true)).map(|x| x.marqueur).collect();
    let saisies: [(Marqueur, Option<String>, Champ, &str); 3] = [
        (Marqueur::ContratObjetPrestation, ecrit(eng, |c| c.objet_prestation.as_deref()), Champ::ObjetPrestation, "la définition précise de son objet » (L. 7123-5)"),
        (Marqueur::ContratMiseADisposition, eng.ecrit.mise_a_disposition.map(|j| j.jj_mm_aaaa()), Champ::MiseADisposition, "la date de délivrance du contrat de mise à disposition » (CCN 3252, annexe V, art. 3.2.3, A, 1°)"),
        (Marqueur::ContratPreparations, ecrit(eng, |c| c.preparations.as_deref()), Champ::Preparations, "les essayages, les répétitions, les préparations » qui s'imposent au mannequin (CCN 3252, annexe V, art. 3.2.3, A, 7°)"),
    ];
    for (marqueur, valeur, case, quoi) in saisies {
        match valeur {
            Some(v) => {
                m.insert(marqueur, v);
            }
            None if dues.contains(&marqueur) => {
                return Err(socle::refus!("Le contrat de {} comporte « {} L'écrire sur la carte de l'engagement (case « {} »). Rien n'est écrit.", nom, quoi, engagement::carte::libelle(case)));
            }
            None => {}
        }
    }
    let renvois: [(Marqueur, &Option<String>, &str); 2] = [
        (Marqueur::MentionsRapatriement, &phrases.rapatriement, "contrat_ecrit.phrases.rapatriement"),
        (Marqueur::MentionsEnregistrement, &phrases.enregistrement, "contrat_ecrit.phrases.enregistrement"),
    ];
    for (marqueur, phrase, cle) in renvois {
        match phrase {
            Some(p) => {
                m.insert(marqueur, p.clone());
            }
            // Une nature qui exige la mention sans en dire la phrase : un defaut de la donnee livree.
            None if dues.contains(&marqueur) => return Err(socle::echec::livree(&natures::BASE, cle)),
            None => {}
        }
    }
    Ok(())
}

/// UN MODELE DE CONTRAT TEL QU'IL SERT A UN CONTRAT : comment une phrase le nomme (« le modèle de base « … » », « le
/// modèle « Tournée » »), s'il est la base de sa nature, son texte lu, et celui de son avenant.
#[derive(Debug, Clone)]
pub struct ModeleDuContrat {
    pub nom: String,
    pub base: bool,
    pub lu: ModeleLu,
    pub avenant: ModeleLu,
}

/// La phrase de L. 1221-3 que le verificateur rappelle : il ne detecte aucune langue, il dit la regle
/// (`atelier/reference/sources/legifrance-versions-datees/legifrance-ct-L1221-3-20080501.txt`).
pub const EN_FRANCAIS: &str = "Le contrat de travail écrit est rédigé en français (code du travail, L. 1221-3) : une traduction peut s'ajouter au texte français, jamais le remplacer.";

/// Les valeurs qui peuvent etre vides : un modele ne les cite que dans un alinea qui commence par `[si ce.marqueur]`.
const PEUVENT_ETRE_VIDES: [Marqueur; 14] = [
    Marqueur::EmployeurCertification,
    Marqueur::ContratMiseADisposition,
    Marqueur::ContratPreparations,
    Marqueur::SpectacleNumeroObjet,
    Marqueur::SpectaclePremiere,
    Marqueur::RemunerationPeriode,
    Marqueur::RemunerationHorsBrut,
    Marqueur::ContratPersonneRemplacee,
    Marqueur::ContratClausesParticulieres,
    Marqueur::ContratFinPrevisible,
    Marqueur::ContratObjetDefiniAccord,
    Marqueur::ContratObjetDefiniProjet,
    Marqueur::ContratObjetDefiniTaches,
    Marqueur::ContratObjetDefiniFin,
];

/// LA VALEUR `x` PEUT-ELLE ETRE VIDE dans ce contrat ? Celles de `PEUVENT_ETRE_VIDES`, de tout contrat ; et le terme
/// (`contrat.fin`) quand il est vide (`sans_terme`) : celui d'un CDD a objet defini, qui n'a pas de terme precis, mais
/// une fin previsible (L1242-7, 6°). Un modele qui cite le terme sans condition fait tous les autres contrats : il
/// n'est refuse que pour celui-la (`sans_terme`, `manques`).
fn peut_etre_vide(sans_terme: bool, x: Marqueur) -> bool {
    PEUVENT_ETRE_VIDES.contains(&x) || (x == Marqueur::ContratFin && sans_terme)
}

/// Les mentions que la loi exige d'un contrat de cette nature (`Nature::mentions_obligatoires`), chacune par son
/// marqueur, le texte qui l'exige, et si elle n'est due que dite.
pub fn mentions(nat: &Nature) -> R<Vec<(Marqueur, String, bool)>> {
    Ok(nat.mentions_obligatoires().into_iter().flatten().map(|x| (x.marqueur, x.texte.clone(), x.si_dite == Some(true))).collect())
}

/// LE VERIFICATEUR D'UN MODELE DE CONTRAT, paragraphe par paragraphe : sa grammaire ; dans chaque article (et le
/// preambule, le titre, les signatures), chaque champ cite connu du logiciel et permis a un contrat, chaque condition
/// `[si …]` sur un champ connu, chaque valeur qui peut etre vide dans un alinea conditionne par elle ; puis chaque mention
/// que la loi exige de sa nature (`contrat_ecrit.mentions`) citee dans un alinea qui s'ecrit (sans condition, ou
/// conditionne par elle-meme), et de meme les clauses particulieres de l'engagement (`CLAUSES_EXIGEES`). Une mention
/// `si_dite` (la personne remplacee, les clauses) n'est due que si sa valeur est dite :
/// `valeurs` celles d'un contrat ; `None`, un modele qu'on ecrit, ou chacune se demande comme si elle l'etait, sauf
/// celles qui ne valent que pour le CDD a objet defini (`natures::Mention::objet_defini` : un modele ne les doit qu'au
/// contrat de ce motif, qui les dit). Rend les manques, chacun une phrase qui nomme le paragraphe ou la donnee ; vide :
/// le modele est bon.
pub fn manques(nat: &Nature, texte: &str, valeurs: Option<&Valeurs>) -> R<Vec<String>> {
    let m = match fabrique_pdf::modele::lire_modele(texte, "le modèle") {
        Ok(m) => m,
        Err(r) => return Ok(vec![format!("Ce modèle ne se lit pas : {}.", r.phrase)]),
    };
    // Le terme est vide pour le contrat d'un CDD a objet defini (sa nature l'offre, et ses valeurs n'en disent pas) ; un
    // modele qu'on ecrit (`None`) fait aussi les autres contrats, qui en ont un.
    let sans_terme = nat.offre_un_objet_defini() && valeurs.is_some_and(|v| v.get(&Marqueur::ContratFin).is_none_or(|x| x.trim().is_empty()));
    let (mut dits, ecrits) = champs_cites(&m, sans_terme, &crate::marqueurs::DU_REMPLACEMENT, &[]);
    for mention in nat.mentions_obligatoires().into_iter().flatten() {
        let (cle, pourquoi) = (mention.marqueur, &mention.texte);
        let due = match valeurs {
            None if mention.objet_defini == Some(true) => false,
            None => true,
            Some(v) => mention.si_dite != Some(true) || v.get(&cle).is_some_and(|x| !x.trim().is_empty()),
        };
        if due && !ecrits.iter().any(|(x, c)| *x == cle && c.is_none_or(|c| c == cle)) {
            dits.push(format!("Il manque {}, que la loi exige d'un {} ({}).", ce_qu_il_imprime(cle)?, nat.nom_du_contrat(), pourquoi));
        }
    }
    // Les clauses de l'engagement, exigees de tout modele comme une mention due si elle est dite.
    let cle = Marqueur::ContratClausesParticulieres;
    let dites = valeurs.is_none_or(|v| v.get(&cle).is_some_and(|x| !x.trim().is_empty()));
    if dites && !ecrits.iter().any(|(x, c)| *x == cle && c.is_none_or(|c| c == cle)) {
        dits.push(format!("Il manque les clauses particulières de l'engagement : {}.", CLAUSES_EXIGEES));
    }
    Ok(dits)
}

/// Ce qu'imprime le champ `cle`, en mots (`CHAMPS`) : un manque le nomme ainsi, comme la liste des champs le montre.
fn ce_qu_il_imprime(cle: Marqueur) -> R<&'static str> {
    CHAMPS.iter().find(|(k, _, _)| *k == cle).map(|(_, quoi, _)| *quoi).ok_or_else(|| socle::refus!("Une mention que la loi exige n'est pas un champ des modèles ({}).", cle.nom()))
}

/// Pourquoi tout modele de contrat cite les clauses particulieres de l'engagement : un choix de l'editeur (une seule
/// facon de personnaliser un contrat), pas un texte de loi. Elles ne s'impriment que par lui ; un modele qui ne le
/// citerait pas les tairait sans le dire.
const CLAUSES_EXIGEES: &str = "les clauses particulières qu'un engagement dit ne s'impriment que par lui, dans un alinéa [si contrat.clauses_particulieres] ; un modèle qui ne le cite pas les perdrait sans le dire";

/// LES CHAMPS QU'UN MODELE CITE, lieu par lieu (le titre, le preambule, la phrase d'annulation, le bloc de modification,
/// chaque article, les signatures) : les manques de grammaire des champs (un champ inconnu, ou que ce modele ne porte
/// pas ; une condition sur un champ inconnu ; une valeur qui peut etre vide hors de son alinea `[si …]`), et chaque champ
/// cite avec la condition de son alinea. Un contrat porte les champs de `CHAMPS` ; `annulation` : ceux que sa phrase
/// d'annulation ajoute ; `partout` : ceux qu'un avenant ajoute. `sans_terme` : le contrat n'a pas de terme, qui peut
/// alors etre vide (`peut_etre_vide`).
fn champs_cites(m: &fabrique_pdf::modele::Modele, sans_terme: bool, annulation: &[Marqueur], partout: &[Marqueur]) -> (Vec<String>, Vec<(Marqueur, Option<Marqueur>)>) {
    let permis = |c: &Marqueur| CHAMPS.iter().any(|(k, _, _)| k == c) || partout.contains(c);
    let mut lieux: Vec<(String, &[String], &[Marqueur])> = vec![
        ("le titre".into(), m.titre.as_slice(), &[]),
        ("le sous-titre".into(), m.soustitre.as_slice(), &[]),
        ("le préambule".into(), &m.preambule, &[]),
        ("la phrase d'annulation".into(), &m.annule, annulation),
        ("le bloc de modification".into(), &m.modification, &[]),
    ];
    for (n, (titre, alineas)) in m.articles.iter().enumerate() {
        lieux.push((format!("l'article {} « {} »", n + 1, titre), alineas, &[]));
    }
    lieux.push(("les signatures".into(), &m.signatures, &[]));
    let (mut dits, mut ecrits) = (Vec::new(), Vec::new());
    for (ou, alineas, en_plus) in &lieux {
        for a in alineas.iter() {
            let (condition, corps) = match fabrique_pdf::modele::condition(a) {
                Some((c, t)) => match Marqueur::lire(c).filter(|x| permis(x)) {
                    Some(x) => (Some(x), t),
                    None => {
                        dits.push(format!("Dans {}, la condition [si {}] ne nomme pas un champ du logiciel.", ou, c));
                        continue;
                    }
                },
                None => (None, a.as_str()),
            };
            for cite in crate::marqueurs::cites(corps) {
                match cite {
                    Ok(x) if permis(&x) || en_plus.contains(&x) => {
                        if peut_etre_vide(sans_terme, x) && condition != Some(x) {
                            if x == Marqueur::ContratFin && !PEUVENT_ETRE_VIDES.contains(&x) {
                                dits.push(format!(
                                    "Dans {}, {} est vide pour un CDD à objet défini, qui n'a pas de terme précis mais une fin prévisible ({{{{{}}}}}) : écrire {} dans un alinéa qui commence par [si {}].",
                                    ou,
                                    x,
                                    Marqueur::ContratFinPrevisible.nom(),
                                    x,
                                    x.nom()
                                ));
                            } else {
                                dits.push(format!("Dans {}, {} peut être vide : l'écrire dans un alinéa qui commence par [si {}].", ou, x, x.nom()));
                            }
                        }
                        ecrits.push((x, condition));
                    }
                    Ok(x) => dits.push(format!("Dans {}, {} n'est pas un champ de ce modèle.", ou, x)),
                    Err(inconnu) => dits.push(format!("Dans {}, {{{{{}}}}} n'est pas un champ du logiciel : le corriger d'après la liste des champs, ou l'écrire en texte.", ou, inconnu)),
                }
            }
        }
    }
    (dits, ecrits)
}

/// LE VERIFICATEUR D'UN MODELE D'AVENANT, le meme que celui du contrat (`champs_cites`), ses champs en plus
/// (`CHAMPS_DE_L_AVENANT`) : il a un bloc MODIFICATION:, qui dit ce qui change (R. 1221-40 pour un permanent :
/// `atelier/reference/sources/code-du-travail/xml/R1221-40.xml`), et ce bloc porte `modification.phrase`, seul a s'ecrire
/// pour un contrat signe hors du logiciel, dont aucun article ne se cite. Rend les manques ; vide : le modele est bon.
pub fn manques_de_l_avenant(texte: &str) -> Vec<String> {
    let m = match fabrique_pdf::modele::lire_modele(texte, "le modèle d'avenant") {
        Ok(m) => m,
        Err(r) => return vec![format!("Ce modèle d'avenant ne se lit pas : {}.", r.phrase)],
    };
    let (mut dits, _) = champs_cites(&m, false, &crate::marqueurs::DU_REMPLACEMENT, &CHAMPS_DE_L_AVENANT.map(|(c, _)| c));
    if m.modification.is_empty() {
        dits.push("L'avenant n'a pas de bloc MODIFICATION: : c'est lui qui dit, article par article, ce qui change.".into());
    } else if !m.modification.iter().any(|b| crate::marqueurs::cites(b).contains(&Ok(Marqueur::ModificationPhrase))) {
        dits.push(format!("Le bloc de modification de l'avenant ne cite pas {} : un contrat signé hors du logiciel n'a pas d'article à citer, l'avenant y dit ce qui change en clair.", Marqueur::ModificationPhrase));
    }
    dits
}

/// LE MODELE `m` FAIT-IL CE CONTRAT ? (`manques`, avec ses valeurs). Le refus, `ModeleIncomplet`, dit chaque manque et
/// quoi faire.
pub fn refuser_un_modele_incomplet(m: &ModeleDuContrat, nat: &Nature, valeurs: &Valeurs) -> R<()> {
    let dits = manques(nat, &m.lu.texte, Some(valeurs)).map_err(|e| e.reclasser(Classe::ModeleIncomplet))?;
    if dits.is_empty() {
        return Ok(());
    }
    let phrase = |quoi_faire: &str| format!("{} ne fait pas ce contrat : {} {} Rien n'est écrit.", m.nom, dits.join(" "), quoi_faire);
    Err(if m.base {
        erreur(Classe::ModeleIncomplet, phrase("C'est un défaut du logiciel : le signaler."))
    } else {
        droit::fiche::CaseARemplir::page(droit::fiche::OuRemplir::ModelesContrat)
            .refus(Classe::ModeleIncomplet, phrase("Corriger ce modèle, ou choisir un autre modèle pour ce contrat."))
    })
}

const TOUS: &[NatureDeContrat] = &NatureDeContrat::TOUTES;
const CDDU: &[NatureDeContrat] = &[NatureDeContrat::CdduSpectacle];
const CDD: &[NatureDeContrat] = &[NatureDeContrat::Cdd];
const AU_TERME: &[NatureDeContrat] = &[NatureDeContrat::CdduSpectacle, NatureDeContrat::Cdd, NatureDeContrat::Mannequin];
/// Les contrats a duree determinee, qui disent leur motif (L. 1242-12) ; le contrat du mannequin est conclu hors de ces
/// motifs (CCN 3252, annexe V, art. 3.2.3, A).
const A_DUREE_DETERMINEE: &[NatureDeContrat] = &[NatureDeContrat::CdduSpectacle, NatureDeContrat::Cdd];
const PERMANENTS: &[NatureDeContrat] = &[NatureDeContrat::Cdd, NatureDeContrat::Cdi];
/// Les natures payees a leurs lignes, jour par jour, dont le contrat dit les dates de travail.
const AUX_LIGNES: &[NatureDeContrat] = &[NatureDeContrat::CdduSpectacle, NatureDeContrat::Mannequin];
const MANNEQUIN: &[NatureDeContrat] = &[NatureDeContrat::Mannequin];

/// LES CHAMPS QU'UN MODELE PEUT CITER, et ce que chacun imprime : ce que l'ecran montre a qui ecrit le modele de sa
/// compagnie. `(marqueur, ce qu'il imprime, natures ou il vaut)`.
pub const CHAMPS: &[(Marqueur, &str, &[NatureDeContrat])] = &[
    (Marqueur::EmployeurRaisonSociale, "la raison sociale de la compagnie", TOUS),
    (Marqueur::EmployeurAdresse, "l'adresse de la compagnie (la rue)", TOUS),
    (Marqueur::EmployeurCodePostal, "le code postal de la compagnie", TOUS),
    (Marqueur::EmployeurCommune, "la commune de la compagnie", TOUS),
    (Marqueur::EmployeurSiret, "le SIRET de la compagnie", TOUS),
    (Marqueur::EmployeurNaf, "le code APE de la compagnie", TOUS),
    (Marqueur::EmployeurLicence, "la licence d'entrepreneur de spectacles de la compagnie", CDDU),
    (Marqueur::EmployeurIdcc, "le numéro (IDCC) de la convention collective de la compagnie", TOUS),
    (Marqueur::EmployeurConvention, "l'intitulé de la convention collective de la compagnie", TOUS),
    (Marqueur::EmployeurCongesspectacles, "le numéro d'adhérent de la compagnie aux Congés Spectacles", CDDU),
    (Marqueur::EmployeurCertification, "le numéro de certification sociale de la compagnie, au contrat d'un CDD à objet défini quand l'accord qui l'institue le veut ; vide sinon", CDD),
    (Marqueur::EmployeurSignataire, "le prénom et le nom de qui signe pour la compagnie", TOUS),
    (Marqueur::EmployeurSignataireFonction, "la fonction de qui signe pour la compagnie", TOUS),
    (Marqueur::EmployeurQualiteDe, "« d' » ou « de », à écrire juste avant la fonction de qui signe (« en qualité d'administratrice »)", TOUS),
    (Marqueur::SalarieNomComplet, "le prénom et le nom du salarié", TOUS),
    (Marqueur::SalarieNom, "le nom du salarié", TOUS),
    (Marqueur::SalariePrenom, "le prénom du salarié", TOUS),
    (Marqueur::SalarieDateNaissance, "la date de naissance du salarié", TOUS),
    (Marqueur::SalarieLieuNaissance, "le lieu de naissance du salarié", TOUS),
    (Marqueur::SalarieAdresse, "l'adresse du salarié (la rue)", TOUS),
    (Marqueur::SalarieCodePostal, "le code postal du salarié", TOUS),
    (Marqueur::SalarieCommune, "la commune du salarié", TOUS),
    (Marqueur::SalarieNir, "le numéro de sécurité sociale du salarié", TOUS),
    (Marqueur::SalarieEmploi, "l'emploi du salarié (le métier de l'engagement)", TOUS),
    (Marqueur::SalarieQualiteDe, "« d' » ou « de », à écrire juste avant l'emploi du salarié (« en qualité d'actrice »)", TOUS),
    (Marqueur::SalarieCategorie, "la catégorie d'emploi du salarié (son classement dans la convention)", TOUS),
    (Marqueur::ContratNumero, "le numéro du contrat", TOUS),
    (Marqueur::ContratDebut, "la date d'embauche", TOUS),
    (Marqueur::ContratFin, "la date du terme ; vide pour un CDD à objet défini, qui n'a pas de terme précis", AU_TERME),
    (Marqueur::ContratFinPrevisible, "la date de fin prévisible d'un CDD à objet défini ; vide sinon", CDD),
    (Marqueur::ContratObjetDefiniAccord, "l'intitulé et les références de l'accord qui institue le CDD à objet défini, pour ce contrat ; vide sinon", CDD),
    (Marqueur::ContratObjetDefiniProjet, "le projet d'un CDD à objet défini ; vide sinon", CDD),
    (Marqueur::ContratObjetDefiniTaches, "les tâches pour lesquelles un CDD à objet défini est conclu ; vide sinon", CDD),
    (Marqueur::ContratObjetDefiniFin, "l'évènement ou le résultat qui met fin à un CDD à objet défini ; vide sinon", CDD),
    (Marqueur::ContratMotif, "le motif du contrat à durée déterminée", A_DUREE_DETERMINEE),
    (Marqueur::ContratPersonneRemplacee, "le nom et la qualification de la personne remplacée, pour un remplacement ; vide sinon", CDD),
    (Marqueur::ContratDatesTravail, "les dates de travail, et le lieu de chacune", AUX_LIGNES),
    (Marqueur::ContratObjetPrestation, "la définition précise de l'objet du contrat d'un mannequin", MANNEQUIN),
    (Marqueur::ContratMiseADisposition, "la date du contrat de mise à disposition du mannequin ; vide sans mise à disposition", MANNEQUIN),
    (Marqueur::ContratPreparations, "les essayages, répétitions et préparations qui s'imposent au mannequin ; vide sans eux", MANNEQUIN),
    (Marqueur::MentionsRapatriement, "la clause de rapatriement du mannequin, pour une mission hors du territoire métropolitain", MANNEQUIN),
    (Marqueur::MentionsEnregistrement, "les conditions de la vente ou de l'exploitation de l'enregistrement de la présentation du mannequin", MANNEQUIN),
    (Marqueur::ContratLieu, "le lieu de travail", TOUS),
    (Marqueur::ContratDatePaiement, "la date du paiement", TOUS),
    (Marqueur::ContratPaiement, "la périodicité et le mode de paiement", PERMANENTS),
    (Marqueur::ContratDureeTravail, "la durée du travail (et, à temps partiel, sa répartition)", PERMANENTS),
    (Marqueur::ContratPeriodeEssai, "la durée de la période d'essai, ou « aucune »", TOUS),
    (Marqueur::ContratClausesParticulieres, "les clauses particulières que l'engagement dit ; vide sinon", TOUS),
    (Marqueur::RemunerationDetail, "la rémunération et ses composantes", TOUS),
    (Marqueur::RemunerationHorsBrut, "ce qui est versé en plus du brut (défraiements) ; vide sans eux", TOUS),
    (Marqueur::RemunerationBrut, "le brut du (premier) mois", TOUS),
    (Marqueur::RemunerationNetEstime, "le net à payer estimé du (premier) mois", TOUS),
    (Marqueur::RemunerationPeriode, "« le mois de … » quand le contrat se poursuit après le mois ; vide sinon", AUX_LIGNES),
    (Marqueur::RemunerationCachets, "le nombre de cachets", CDDU),
    (Marqueur::RemunerationTauxCachet, "le taux du cachet, quand le contrat paie des cachets", CDDU),
    (Marqueur::SpectacleTitre, "le titre du spectacle", CDDU),
    (Marqueur::SpectacleNumeroObjet, "le numéro d'objet France Travail du spectacle ; vide sans numéro", CDDU),
    (Marqueur::SpectaclePremiere, "la date de la première représentation prévue du spectacle, quand le contrat n'a que des répétitions et que le spectacle n'a pas encore été joué ; vide sinon", CDDU),
    (Marqueur::OrganismesRetraite, "le nom et l'adresse de la caisse de retraite complémentaire", TOUS),
    (Marqueur::OrganismesPrevoyance, "le nom et l'adresse de l'organisme de prévoyance, ou « aucun »", TOUS),
    (Marqueur::MentionsFormation, "le droit à la formation (un renvoi au code du travail)", TOUS),
    (Marqueur::MentionsConges, "les congés payés", TOUS),
    (Marqueur::MentionsRupture, "comment le contrat prend fin", TOUS),
    (Marqueur::MentionsProtectionSociale, "les régimes obligatoires et la protection sociale complémentaire", TOUS),
];

/// Ce que l'avenant ajoute aux champs du contrat, et ce que chacun imprime : les siens, et ceux de chaque modification
/// (le bloc MODIFICATION: se repete pour chacune).
pub const CHAMPS_DE_L_AVENANT: [(Marqueur, &str); 10] = [
    (Marqueur::AvenantNumero, "le numéro de l'avenant (1, 2… par contrat)"),
    (Marqueur::AvenantDateContrat, "le jour où le contrat modifié a été signé"),
    (Marqueur::AvenantReference, "le contrat modifié : « n° … du … », ou « commencé le … » s'il a été signé ailleurs"),
    (Marqueur::AvenantEffet, "la date d'effet de l'avenant"),
    (Marqueur::AvenantDate, "le jour où l'avenant est établi"),
    (Marqueur::ModificationNumero, "le numéro de l'article modifié"),
    (Marqueur::ModificationArticle, "le titre de l'article modifié"),
    (Marqueur::ModificationAvant, "un alinéa du contrat signé, tel qu'il s'y lit"),
    (Marqueur::ModificationApres, "le même alinéa, à jour"),
    (Marqueur::ModificationPhrase, "ce qui change en clair, pour un contrat signé ailleurs"),
];

/// Les champs d'un modele de cette nature, chacun avec ce qu'il imprime et, s'il est obligatoire, le texte qui l'exige ;
/// ceux d'un avenant (`avenant`) : les memes, aucun obligatoire, et les siens.
pub fn champs_des_modeles(nat: &Nature, avenant: bool) -> R<Vec<ChampDeModele>> {
    let mut mentions = if avenant { Vec::new() } else { mentions(nat)? };
    if !avenant {
        mentions.push((Marqueur::ContratClausesParticulieres, CLAUSES_EXIGEES.to_string(), true));
    }
    let du_contrat = CHAMPS.iter().filter(|(_, _, ou)| ou.contains(&nat.cle)).map(|(cle, quoi, _)| (*cle, *quoi));
    let siens = CHAMPS_DE_L_AVENANT.iter().filter(|_| avenant).copied();
    Ok(du_contrat
        .chain(siens)
        .map(|(cle, quoi)| {
            let exige = mentions.iter().find(|(m, _, _)| *m == cle);
            ChampDeModele { marqueur: cle.to_string(), condition: cle.nom(), quoi, obligatoire: exige.is_some(), texte: exige.map(|(_, t, _)| t.clone()), si_dite: exige.is_some_and(|(_, _, s)| *s) }
        })
        .collect())
}

/// Un champ qu'un modele peut citer : son marqueur, son nom tel qu'une condition d'alinea l'ecrit (`[si nom]`,
/// `fabrique_pdf::modele::condition`), ce qu'il imprime, s'il est obligatoire et le texte qui l'exige (nul
/// sinon), s'il n'est du que dit.
#[derive(Debug, Clone, Serialize)]
pub struct ChampDeModele {
    pub marqueur: String,
    pub condition: &'static str,
    pub quoi: &'static str,
    pub obligatoire: bool,
    pub texte: Option<String>,
    pub si_dite: bool,
}

/// LE TITRE QUE PORTE UN CONTRAT OU UN AVENANT QUE PUPPETPAIE FABRIQUE : celui du modele de base de sa nature (`TITRE:`
/// du fichier livre que nomme `contrat_ecrit` de `contrats-base.json`), que le PDF garde dans ses proprietes
/// (`fabrique_pdf::modele::texte_brut` : le titre du fichier). Un modele special le garde aussi : il ne s'ecrit que
/// paragraphe par paragraphe (`routes::modeles_contrat`). Chaque marqueur y tient la place d'un texte non vide (le
/// numero d'un avenant) ; le reste se lit tel quel, sans son gras.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TitreDeContrat {
    /// Les textes fixes du titre, un de plus que ses marqueurs : ce qui precede le premier, ce qui separe deux marqueurs,
    /// ce qui suit le dernier.
    textes: Vec<String>,
}

impl TitreDeContrat {
    fn du_modele(titre: &str) -> TitreDeContrat {
        let mut textes = Vec::new();
        let (mut i, mut depuis) = (0, 0);
        while let Some(k) = titre[i..].find("{{") {
            let a = i + k;
            match fabrique_pdf::modele::marqueur_en(titre, a) {
                Some((_, fin)) => {
                    textes.push(titre[depuis..a].replace("**", ""));
                    (i, depuis) = (fin, fin);
                }
                None => i = a + 2,
            }
        }
        textes.push(titre[depuis..].replace("**", ""));
        TitreDeContrat { textes }
    }

    /// Le titre `titre` d'un PDF est-il celui-ci, chaque marqueur tenu par un texte non vide ?
    pub fn est(&self, titre: &str) -> bool {
        let Some((premier, suite)) = self.textes.split_first() else { return false };
        let Some(mut reste) = titre.strip_prefix(premier.as_str()) else { return false };
        for (n, t) in suite.iter().enumerate() {
            let dernier = n + 1 == suite.len();
            // Le marqueur tient au moins un caractere : le texte qui le suit se cherche apres lui.
            let Some(c) = reste.chars().next() else { return false };
            let apres = &reste[c.len_utf8()..];
            let trouve = if dernier { apres.ends_with(t.as_str()).then(|| apres.len() - t.len()) } else { apres.find(t.as_str()) };
            let Some(p) = trouve else { return false };
            reste = &apres[p + t.len()..];
        }
        reste.is_empty()
    }
}

/// Les titres des contrats et des avenants que PuppetPaie fabrique : ceux des modeles de base de chaque nature qui a un
/// contrat ecrit. Un modele livre qui ne se lit pas, ou sans titre, se refuse : c'est un defaut du logiciel.
pub fn titres_des_contrats() -> R<Vec<TitreDeContrat>> {
    let mut titres: Vec<TitreDeContrat> = Vec::new();
    for nat in natures::natures()?.iter() {
        for nom in [nat.modele_contrat(), nat.modele_avenant()].into_iter().flatten() {
            let chemin = socle::fichiers::dossier_du_code().join("modeles").join(&nom);
            let lu = ModeleLu::du_fichier(&chemin)?.decoupe(&nom.to_string())?;
            let titre = lu.titre.ok_or_else(|| erreur(Classe::Illisible, format!("Le modèle livré {} n'a pas de titre (TITRE:) : le signaler au développeur.", nom)))?;
            let t = TitreDeContrat::du_modele(&titre);
            if !titres.contains(&t) {
                titres.push(t);
            }
        }
    }
    Ok(titres)
}
