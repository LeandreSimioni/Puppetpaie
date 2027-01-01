//! Le certificat de travail et le reçu pour solde de tout compte d'un contrat qui se termine : deux papiers que la
//! compagnie remet au salarié, rien ne part nulle part. Ils se fabriquent depuis la paie validée de l'engagement.
//!
//! Le certificat se délivre à l'expiration du contrat (L1234-19) et porte les mentions de D1234-6, et le maintien des
//! garanties collectives de prévoyance et de santé que CSS L. 911-8, 6° lui fait signaler (`mention`, `engagement::portabilite`) ; le reçu
//! fait l'inventaire des sommes versées (L1234-20), ligne à ligne, et s'établit en double exemplaire (D1234-7).
//!
//! Un stagiaire n'a ni l'un ni l'autre : la compagnie lui remet son attestation de stage (`ecrire_l_attestation_de_stage`).

use droit::fiche::Lue as _;
use std::path::{Path, PathBuf};

use fabrique_pdf::forme::{Document, Style};

use crate::bulletin::identite_de;
use socle::texte::chiffres_en_euros;
use crate::marqueurs::{ModeleLu, Valeurs};
use droit::avis::{Avis, Selon};
use droit::marqueurs::Marqueur;
use droit::{detail, dit};
use droit::contexte::Contexte;
use engagement::calcul::Paie;
use socle::date::Jour;
use socle::echec::{erreur, Classe, R};

/// Ce qu'il faut savoir du reçu et du certificat en les remettant.
pub fn avis_de_remise() -> R<Vec<Avis>> {
    let textes = droit::avis::textes()?;
    let calculs = droit::grammaire::calculs()?;
    let recu = &calculs.mesures.recu_pour_solde_de_tout_compte;
    Ok(vec![
        Avis::info(dit!("Le reçu s'établit en double : un exemplaire pour le salarié, un pour la compagnie."), &textes.double_du_recu)
            .en_detail(detail!("Il se signe de la main du salarié, avec la mention « pour solde de tout compte ».")),
        Avis::info(dit!("Le salarié peut dénoncer le reçu, par lettre recommandée, dans les {} qui suivent sa signature.", recu.denonce_dans), Selon::from(&recu.source).avec(&textes.recu_denonce))
            .en_detail(detail!("Passé ce délai, le reçu libère la compagnie des seules sommes qui y sont inscrites.")),
        Avis::info(dit!("Le certificat dit les dates, les emplois occupés et, s'il y a lieu, le maintien des garanties."), Selon::from(&textes.certificat_de_travail).avec(&textes.maintien_des_garanties))
            .en_detail(detail!("Le maintien vaut pour un salarié qui avait droit aux garanties d'une prévoyance ou d'une complémentaire santé collective, sauf faute lourde. L'organisme assureur apprend la fin du contrat par la DSN : rien d'autre à lui envoyer.")),
    ])
}

/// LE MAINTIEN DES GARANTIES QUE LE CERTIFICAT SIGNALE (CSS L. 911-8,
/// `atelier/reference/sources/code-de-la-securite-sociale/xml/L911-8.xml`, 6° : « L'employeur signale le maintien de ces
/// garanties dans le certificat de travail » ; les accords santé des permanents de la 1285 et de la 3090 le redisent :
/// `kali-1285-accord-frais-de-sante-20260130-20261011.md`, l. 201, `kali-3090-accord-sante-permanents-20240719-20261011.md`,
/// l. 153), en mots, depuis ce que l'engagement en dit (`engagement::portabilite`). La garantie santé des intermittents
/// est une adhésion individuelle, hors de L. 911-8 : seule leur prévoyance s'y lit.
fn mention(m: &engagement::portabilite::Portabilite, nom: &str, fin: &Jour) -> R<String> {
    let duree = droit::avis::textes()?.duree_des_garanties.source.citations().join(" ");
    let garanties = match (m.prevoyance, m.sante) {
        (true, true) => "de prévoyance (décès, incapacité de travail, invalidité) et de complémentaire santé",
        (true, false) => "de prévoyance (décès, incapacité de travail, invalidité)",
        _ => "de complémentaire santé",
    };
    Ok(format!(
        "Maintien des garanties (article L. 911-8 du code de la sécurité sociale) : si la cessation de son contrat de \
travail lui ouvre droit à une prise en charge par l'assurance chômage, {} bénéficie du maintien à titre gratuit des \
garanties collectives {} en vigueur dans l'entreprise, à compter du {}. La loi en fixe la durée : « {} ». Il faut \
justifier de ces conditions auprès de l'organisme assureur, à l'ouverture et au cours de la période de maintien.",
        nom,
        garanties,
        fin.jj_mm_aaaa(),
        duree
    ))
}

/// Écrit les deux papiers de la paie `p` (dont l'engagement finit), établis le `date`, dans le dossier de leur sorte sous
/// les sorties du mois `sortie` (`sorties/<mois>/`) : le certificat
/// puis le reçu ; les deux ou aucun (un reçu qui ne s'écrit pas emporte le certificat déjà posé).
pub fn ecrire(ctx: &Contexte, p: &Paie, date: Jour, sortie: &Path) -> R<[PathBuf; 2]> {
    let e = &p.engagement;
    let Some(numero) = e.numero.as_ref() else {
        return Err(erreur(Classe::Illisible, socle::mots!("Certificat de travail : le contrat n'a pas de numéro, il n'est pas validé. Le valider d'abord.")));
    };
    let Some(fin) = e.contrat().fin() else {
        return Err(erreur(
            Classe::Illisible,
            socle::mots!("Certificat de travail : le contrat {} n'a pas de date de fin. Il se délivre à la fin du contrat.", numero),
        )
        .selon(&droit::avis::textes()?.certificat_de_travail));
    };
    let cle = p.salarie.id.to_string();
    let ent = ctx.entreprise_et_gabarits();
    let poste = ctx.gabarits();
    let piece = |p: crate::PieceDuMois| p.dossier().sous(sortie).join(format!("{}{}_{}.pdf", p.sorte().prefixe(), cle, fin.aaaammjj()));
    let certificat = piece(crate::PieceDuMois::CertificatDeTravail);
    let recu = piece(crate::PieceDuMois::RecuSoldeToutCompte);
    let mut valeurs_cert = marqueurs_communs(&date, p, numero, fin, &ent)?;
    let mut valeurs = valeurs_cert.clone();
    let nom = format!("{} {}", p.salarie.prenom.ecrite(&p.salarie, droit::fiche::CaseSalarie::Prenom)?, p.salarie.nom.ecrite(&p.salarie, droit::fiche::CaseSalarie::Nom)?);
    let maintien = engagement::portabilite::de(ctx, p, numero)?;
    // LE MODELE DU CERTIFICAT : celui de la compagnie (ses `gabarits/`, une copie qu'elle a pu modifier) ou celui livre.
    // Quand un maintien est du, un modele qui ne cite pas sa mention la tairait sans le dire : il se refuse.
    let chemin_cert = disque::fichiers::modele_de(&const { socle::fichiers::NomDeFichier::du_moteur("certificat-travail.modele") }, Some(&ent.gabarits), &poste);
    let lu_cert = ModeleLu::du_fichier(&chemin_cert)?;
    if maintien.is_some() && !lu_cert.cite(Marqueur::CertificatPortabilite) {
        return Err(erreur(
            Classe::ModeleIncomplet,
            socle::mots!(
                "Le modèle du certificat de travail ({}) ne cite pas {} : le maintien des garanties de {} se tairait. Ajoutez {} au modèle, sur sa propre ligne avant les signatures (le modèle livré le \
fait). Rien n'est écrit.",
                socle::fichiers::NomDeFichier::du(&chemin_cert)?,
                Marqueur::CertificatPortabilite,
                nom,
                Marqueur::CertificatPortabilite
            ),
        )
        .selon(&droit::avis::textes()?.maintien_des_garanties));
    }
    // Sans maintien du (aucune garantie collective, ou faute lourde), L911-8, 6° n'a rien a faire signaler : le
    // paragraphe du modele reste vide.
    let dite: String = maintien.iter().map(|m| mention(m, &nom, &fin)).collect::<R<_>>()?;
    valeurs_cert.insert(Marqueur::CertificatPortabilite, dite);
    valeurs.insert(Marqueur::SoldeInventaire, inventaire(p));
    valeurs.insert(Marqueur::SoldeNet, chiffres_en_euros(p.net_a_payer_verse()));
    let lu_recu = ModeleLu::du_fichier(&disque::fichiers::modele_de(&const { socle::fichiers::NomDeFichier::du_moteur("recu-solde-de-tout-compte.modele") }, Some(&ent.gabarits), &poste))?;
    ecrire_papier(&lu_cert, valeurs_cert, &certificat, &ent, true)?;
    if let Err(e) = ecrire_papier(&lu_recu, valeurs, &recu, &ent, false) {
        return Err(disque::fichiers::effacer_apres(e, &certificat));
    }
    Ok([certificat, recu])
}

/// Écrit l'attestation du stage que finit la paie `p`, établie le `date`, dans le dossier de sa sorte sous les sorties du
/// mois `sortie` : la durée effective et la gratification de tout le stage (`engagement::stage::total_du_stage`).
pub fn ecrire_l_attestation_de_stage(ctx: &Contexte, p: &Paie, total: &engagement::stage::TotalDuStage, date: Jour, sortie: &Path) -> R<PathBuf> {
    let e = &p.engagement;
    let Some(numero) = e.numero.as_ref() else {
        return Err(erreur(Classe::Illisible, socle::mots!("Attestation de stage : le stage n'est pas validé. Le valider d'abord.")));
    };
    let Some(fin) = e.contrat().fin() else {
        return Err(erreur(Classe::Illisible, socle::mots!("Attestation de stage : saisissez la date de fin du stage, sous « Contrat ».")));
    };
    let ent = ctx.entreprise_et_gabarits();
    let mut valeurs = marqueurs_communs(&date, p, numero, fin, &ent)?;
    valeurs.insert(Marqueur::StageHeures, socle::texte::virgule(socle::grandeurs::courte(total.heures)));
    valeurs.insert(Marqueur::StageGratification, chiffres_en_euros(total.gratification));
    let modele = disque::fichiers::modele_de(&const { socle::fichiers::NomDeFichier::du_moteur("attestation-stage.modele") }, Some(&ent.gabarits), &ctx.gabarits());
    let sorte = crate::PieceDuMois::AttestationDeStage;
    let chemin = sorte.dossier().sous(sortie).join(format!("{}{}_{}.pdf", sorte.sorte().prefixe(), p.salarie.id, fin.aaaammjj()));
    ecrire_papier(&ModeleLu::du_fichier(&modele)?, valeurs, &chemin, &ent, true)?;
    Ok(chemin)
}

/// Les mentions communes du certificat de travail, du reçu et de l'attestation de stage, du contrat `numero` qui finit le `fin`.
fn marqueurs_communs(date: &Jour, p: &Paie, numero: &engagement::numeros::NumeroContrat, fin: Jour, ent: &droit::fiche::ChampsEntreprise) -> R<Valeurs> {
    let s = &p.salarie;
    let e = &p.engagement;
    let sig = ent.signataire.exigee(&ent, droit::fiche::CaseEntreprise::Signataire)?;
    let aujourdhui = date.jj_mm_aaaa();
    let mut m = Valeurs::new();
    let mut poser = |k: Marqueur, v: String| {
        m.insert(k, v);
    };
    poser(Marqueur::EmployeurRaisonSociale, ent.raison_sociale.ecrite(&ent, droit::fiche::CaseEntreprise::RaisonSociale).map(str::to_string)?);
    poser(Marqueur::EmployeurAdresse, droit::fiche::avec_complement(ent.adresse.ecrite(&ent, droit::fiche::CaseEntreprise::Adresse).map(str::to_string)?, ent.complement_adresse.remplie()));
    poser(Marqueur::EmployeurCodePostal, ent.code_postal.ecrite(&ent, droit::fiche::CaseEntreprise::CodePostal).map(str::to_string)?);
    poser(Marqueur::EmployeurCommune, ent.commune.ecrite(&ent, droit::fiche::CaseEntreprise::Commune).map(str::to_string)?);
    poser(Marqueur::EmployeurSiret, ent.siret.ecrite(&ent, droit::fiche::CaseEntreprise::Siret).map(str::to_string)?);
    poser(Marqueur::EmployeurNaf, ent.naf.ecrite(&ent, droit::fiche::CaseEntreprise::Naf).map(str::to_string)?);
    poser(Marqueur::EmployeurSignataire, format!("{} {}", sig.prenom.ecrite(&droit::fiche::LeSignataire, droit::fiche::CaseSignataire::Prenom).map(str::to_string)?, sig.nom.ecrite(&droit::fiche::LeSignataire, droit::fiche::CaseSignataire::Nom).map(str::to_string)?));
    poser(Marqueur::EmployeurSignataireFonction, sig.fonction.ecrite(&droit::fiche::LeSignataire, droit::fiche::CaseSignataire::Fonction).map(str::to_string)?);
    poser(Marqueur::SalarieNomComplet, format!("{} {}", s.prenom.ecrite(&s, droit::fiche::CaseSalarie::Prenom).map(str::to_string)?, s.nom.ecrite(&s, droit::fiche::CaseSalarie::Nom).map(str::to_string)?));
    poser(Marqueur::SalarieAccord, crate::avenant::accord(s.sexe()).to_string());
    poser(Marqueur::SalarieDateNaissance, s.date_naissance.exigee(&s, droit::fiche::CaseSalarie::DateNaissance)?.jj_mm_aaaa());
    poser(Marqueur::SalarieLieuNaissance, crate::avenant::lisible(&s.lieu_naissance_affichage, &s.lieu_naissance, &s, droit::fiche::CaseSalarie::LieuNaissance)?);
    poser(Marqueur::SalarieAdresse, s.adresse.ecrite(&s, droit::fiche::CaseSalarie::Adresse).map(str::to_string)?);
    // En France, le code postal et la commune ; a l'etranger, le code de distribution, la localite et le pays.
    let (code, ville) = s.ville_de_residence(s.commune.portee())?;
    poser(Marqueur::SalarieCodePostal, code);
    poser(Marqueur::SalarieCommune, ville);
    poser(Marqueur::ContratNumero, numero.to_string());
    poser(Marqueur::ContratDebut, e.contrat().debut().jj_mm_aaaa());
    poser(Marqueur::ContratFin, fin.jj_mm_aaaa());
    poser(Marqueur::ContratEmploi, s.emploi.ecrite(&s, droit::fiche::CaseSalarie::Emploi).map(str::to_string)?);
    poser(Marqueur::ContratNature, e.nat()?.libelle.clone());
    poser(Marqueur::CertificatDate, aujourdhui.clone());
    poser(Marqueur::RecuDate, aujourdhui);
    Ok(m)
}

/// Le détail des sommes, ligne à ligne -- pas un total -- : celles du mois, puis celles de chaque rappel versé avec elles.
fn inventaire(p: &Paie) -> String {
    let mut lignes = Vec::new();
    let mut inscrire = |remuneration: &[engagement::calcul::LigneBrut], cotisations: &[engagement::calcul::LigneCotisation], au_titre: &str| {
        lignes.extend(remuneration.iter().map(|l| format!("{}{} : {}", l.libelle, au_titre, socle::texte::euros(l.montant))));
        lignes.extend(cotisations.iter().map(|l| (l, l.montant_sal.au_centime())).filter(|(_, m)| !m.est_nul()).map(|(l, m)| format!("{}{} : -{}", l.libelle, au_titre, socle::texte::euros(m))));
    };
    inscrire(&p.remuneration, &p.lignes, "");
    for r in &p.rappels {
        inscrire(&r.remuneration, &r.lignes, &format!(" (au titre {})", socle::texte::de(&r.mois_rappele.libelle(socle::mois::Graphie::Accentuee))));
    }
    lignes.join("\n")
}

/// Le papier du modèle lu `lu`, par la fabrique (style « attestation »). `signe` : le certificat s'établit signé de
/// l'employeur.
fn ecrire_papier(lu: &ModeleLu, valeurs: Valeurs, chemin: &Path, ent: &droit::contexte::EntrepriseDuDocument, signe: bool) -> R<()> {
    let mut un = crate::contrat::document_modele(lu, &valeurs);
    if signe {
        un.signature_employeur = identite_de(&ent.gabarits, "signature")?.as_deref().map(crate::bulletin::chemin_net);
    }
    let d = crate::contrat::enveloppe(Style::Attestation, ent, crate::contrat::Pages::AuCorpsOrdinaire, vec![Document::Modele(un)])?;
    crate::fabrique::ecrire_pdf(&d, chemin)?;
    Ok(())
}
