//! L'IMPORT QUI PARAMETRE LA COMPAGNIE : ce que les DSN reprises disent de la configuration et que la fiche Employeur ne
//! porte pas, pose apres l'ecriture des fiches (`ecrite::importer`). La fiche Employeur recoit deja des DSN ce qu'elle
//! declare (`declarations::dsn_lue::lire` : l'entreprise, le compte qui paie, le numero Conges Spectacles, la licence, le
//! contact DSN, la medecine du travail interne) ; ici se pose ce qui vit ailleurs :
//!
//! - LE CODE RISQUE ET LE TAUX AT/MP (S21.G00.40.040, .043 ; `norme-dsn/texte/bloc-S21.G00.40.txt` l. 1224-1315) dans la
//!   case de la fiche Employeur (`taux_atmp`, `routes::atmp`), une ligne au 1er janvier de chaque annee dont une DSN est
//!   reprise, si aucune ne vaut deja a partir de ce jour ; puis, pour l'annee en cours, le taux collectif de l'arrete pour
//!   un risque « TC » (`routes::atmp::inscrire_l_arrete`).
//! - LES ORGANISMES ET LES CONTRATS DE LA DSN (`config/organismes.json`, `compagnie::organismes`) : chaque contrat
//!   que l'ecran attend encore (`organismes-contrats`, ceux des permanents des que la compagnie en emploie : `poser_organismes_repris`) recoit la reference
//!   (S21.G00.15.001) et l'organisme (S21.G00.15.002) d'une adhesion de la derniere DSN (`norme-dsn/texte/bloc-S21.G00.15.txt`).
//!   Un contrat dont la reference est fixee (celui de la branche) n'a rien a recevoir ; un contrat a saisir recoit
//!   l'adhesion de la DSN qu'aucun contrat fixe ne porte, s'il n'y en a qu'une et qu'un seul contrat l'attend (inference :
//!   c'est la sienne), ou celle dont le libelle nomme ce que le contrat couvre (`poser_organismes`) ; sinon rien ne se
//!   choisit, cela se dit, et « Pour demarrer » le demande.
//!
//! Tout cela suit l'ecriture des fiches et des engagements : ce qui ne se pose pas se dit, en phrases, et l'import reste
//! fait.

use import::dsn_aem::LectureDsn;
use declarations::dsn_lue::Adhesion;
use droit::contexte::Contexte;
use droit::organismes::{Ligne, RoleDuContrat};

/// Le libelle d'un contrat attendu, s'il en dit un.
fn libelle_de(l: &Ligne) -> Option<String> {
    l.libelle.as_deref().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string)
}

/// Le code risque et le taux AT/MP des DSN reprises (voir l'en-tete), chacun dans la case de son annee, a partir de son
/// 1er janvier (`routes::fiches::inscrire_taux_atmp`) ; une annee dont la case dit deja un taux n'en recoit pas. Rend
/// ce qui s'est inscrit, ou pourquoi rien, en phrases.
fn poser_atmp(ctx: &Contexte, lecture: &LectureDsn, faits: &mut Vec<String>) {
    for (an, (mois, code, taux)) in &lecture.atmp {
        if *an > ctx.aujourdhui.annee() {
            continue;
        }
        let janvier = an.premier_jour();
        if ctx.entreprise_au(&janvier).taux_atmp.and_then(|t| t.depuis).is_some_and(|d| d >= janvier) {
            continue;
        }
        let en_clair = mois.libelle(socle::mois::Graphie::Accentuee);
        let t = droit::fiche::TauxAtmp {
            code_risque: Some(code.clone()),
            valeur: taux.map(socle::grandeurs::courte),
            depuis: Some(janvier),
            provenance: Some(droit::fiche::ProvenanceAtmp::Import),
            notification: None,
        };
        // Le code et le taux sont les rubriques S21.G00.40.040 et S21.G00.40.043 de la DSN ; la note le dit en mots.
        let source = format!("Lu dans la DSN {} reprise par l'import.", socle::texte::de(&en_clair));
        let ecrit = match droit::bareme::taux_atmp_refuse(&t) {
            Ok(None) => crate::fiches::inscrire_taux_atmp(ctx, t, &source).map(|restent| restent.into_iter().flatten().collect::<Vec<_>>()).map_err(|e| e.phrase),
            Ok(Some(m)) => Err(m),
            Err(m) => Err(m.phrase),
        };
        let dit = match taux {
            Some(v) => format!("taux {} %", socle::texte::virgule(*v)),
            None => "sans taux (pas encore de notification)".to_string(),
        };
        faits.push(match ecrit {
            Ok(restent) => std::iter::once(format!("Accidents du travail {} : code risque {}, {}, lus dans la DSN {}.", an, code, dit, socle::texte::de(&en_clair))).chain(restent).collect::<Vec<_>>().join(" "),
            Err(m) => format!("Accidents du travail {} : le code risque {} et le {} de la DSN {} ne s'inscrivent pas. {}", an, code, dit, socle::texte::de(&en_clair), m),
        });
    }
    // L'annee en cours : le taux collectif de l'arrete pour un risque « TC », comme a l'ouverture.
    match crate::atmp::inscrire_l_arrete(ctx, ctx.aujourdhui.annee()) {
        Ok((dits, a_l_ancien)) => faits.extend(dits.into_iter().chain(a_l_ancien)),
        Err(e) => faits.push(format!("Accidents du travail {} : le taux collectif de l'arrêté ne s'inscrit pas. {}", ctx.aujourdhui.annee(), e.phrase)),
    }
}

/// Le role d'un contrat attendu (`role` de `organismes-base.json` : `prevoyance`, `sante`) que le libelle d'une adhesion
/// nomme, et lui seul : « SANTE CCNEAC » nomme la sante, « PREVOYANCE CCNEAC » la prevoyance, « CCNEAC » rien.
fn role_nomme(libelle: &str) -> Option<RoleDuContrat> {
    let mots = import::bulletin_lu::jetons(libelle);
    let a = |m: &str| mots.iter().any(|x| x == m);
    match (a("prevoyance"), a("sante")) {
        (true, false) => Some(RoleDuContrat::Prevoyance),
        (false, true) => Some(RoleDuContrat::Sante),
        _ => None,
    }
}

/// Les organismes et les contrats de la DSN (voir l'en-tete), pour les contrats que l'ecran attend encore. Un contrat
/// deja saisi a son libelle et n'attend plus rien.
///
/// QUEL CONTRAT DE LA DSN EST LE SIEN : la DSN dit la reference du contrat et son organisme (S21.G00.15.001, .002), pas
/// ce qu'il couvre (`bloc-S21.G00.15.txt` : « Référence du contrat de Prévoyance » vaut pour la prevoyance, la sante et
/// la retraite supplementaire ; ni le bloc S21.G00.70 ni les composants S21.G00.79 ne distinguent la sante). Un seul
/// contrat a saisir et une seule adhesion libre : c'est la sienne. Sinon, un contrat a saisir de role prevoyance ou
/// sante recoit l'adhesion libre dont le libelle nomme ce role, et elle seule (inference : la compagnie a nomme son
/// contrat par ce qu'il couvre). Ce qui ne se rattache pas ainsi se dit, et « Pour demarrer » le demande.
fn poser_organismes(ctx: &Contexte, lecture: &LectureDsn, faits: &mut Vec<String>) -> socle::echec::R<()> {
    if lecture.adhesions.is_empty() {
        return Ok(());
    }
    let (ecran, attendus) = match (compagnie::organismes::lire(ctx, None), droit::organismes::attendus(ctx)) {
        (Ok(e), Ok(a)) => (e, a),
        (Err(e), _) | (_, Err(e)) => {
            faits.push(format!("Les contrats de la DSN reprise ne se posent pas : {}", e.phrase));
            return Ok(());
        }
    };
    let lignes = ecran.lignes();
    let fixes: Vec<String> = lignes.iter().filter_map(libelle_de).map(|l| l.to_uppercase()).collect();
    // Une reference que la convention propose n'est pas saisie : elle attend encore, si aucune adhesion de la DSN ne la porte.
    let portee = |r: &str| lecture.adhesions.iter().any(|a| a.libelle.trim().eq_ignore_ascii_case(r));
    let a_saisir: Vec<&Ligne> = lignes.iter().filter(|l| libelle_de(l).is_none_or(|r| l.libelle_propose && !portee(&r))).collect();
    let libelle = |a: &Adhesion| a.libelle.trim().to_string();
    let libres: Vec<&Adhesion> =
        lecture.adhesions.iter().filter(|a| !libelle(a).is_empty() && !fixes.contains(&libelle(a).to_uppercase())).collect();
    if a_saisir.is_empty() || libres.is_empty() {
        return Ok(());
    }
    // Le role du contrat attendu d'une ligne (`prevoyance`, `sante`), s'il en a un.
    let role_de = |l: &Ligne| attendus.iter().find(|s| s.cle == l.cle).and_then(|s| s.role);
    let mut paires: Vec<(&Ligne, &Adhesion, bool)> = Vec::new();
    if let ([l], [a]) = (a_saisir.as_slice(), libres.as_slice()) {
        paires.push((l, a, false));
    } else {
        for l in &a_saisir {
            let r = role_de(l);
            let siens: Vec<&&Adhesion> = libres.iter().filter(|a| r.is_some() && role_nomme(&libelle(a)) == r).collect();
            let rivaux = a_saisir.iter().filter(|x| role_de(x) == r).count();
            if let ([a], 1) = (siens.as_slice(), rivaux) {
                paires.push((l, a, true));
            }
        }
    }
    let organisme = |a: &Adhesion| a.organisme.as_ref().map(|o| o.to_string());
    // La saisie est celle de l'ecran (`organismes-enregistrer`), lue par sa porte (`Saisie::lue`).
    let mut saisies = std::collections::BTreeMap::new();
    let mut lues = Ok(());
    for (l, a, _) in &paires {
        match droit::organismes::Saisie::lue(Some(&libelle(a)), organisme(a).as_deref()) {
            Ok(s) => {
                saisies.insert(l.cle.clone(), s);
            }
            Err(e) => {
                lues = Err(e);
                break;
            }
        }
    }
    let enregistre = match (lues, saisies.is_empty()) {
        (Err(e), _) => {
            faits.push(format!("Les contrats de la DSN reprise ne s'enregistrent pas : {}", e.phrase));
            false
        }
        (Ok(()), true) => false,
        (Ok(()), false) => match compagnie::organismes::enregistrer(ctx, compagnie::organismes::ChargeEnregistrer::des_contrats(saisies)) {
            Ok(_) => true,
            Err(e) => {
                faits.push(format!("Les contrats de la DSN reprise ne s'enregistrent pas : {}", e.phrase));
                false
            }
        },
    };
    if enregistre {
        for (l, a, par_libelle) in &paires {
            // Le contrat se lit dans S21.G00.15.001 (sa reference) et S21.G00.15.002 (son organisme).
            let chez: String = organisme(a).iter().map(|o| format!(" chez {}", o)).collect();
            faits.push(format!(
                "{} : contrat {}{}, lu dans la DSN reprise{}.",
                l.quoi,
                libelle(a),
                chez,
                if *par_libelle { ", rattaché par ce que son libellé nomme" } else { "" }
            ));
        }
    } else {
        paires.clear();
    }
    let restes: Vec<String> = libres.iter().filter(|a| !paires.iter().any(|(_, p, _)| std::ptr::eq(*p, **a))).map(|a| libelle(a)).collect();
    let attendent = a_saisir.iter().any(|l| !paires.iter().any(|(p, _, _)| std::ptr::eq(*p, *l)));
    if attendent && !restes.is_empty() {
        faits.push(format!(
            concat!("Contrats de la DSN reprise que rien ne rattache à un contrat attendu : {} ; à choisir dans ", droit::page!(Organismes), "."),
            restes.join(", ")
        ));
    }
    Ok(())
}

/// Ce que les DSN reprises de la compagnie (`historique/bulletins/`) disent de sa configuration, pose ; rend ce qui l'a ete.
pub(crate) fn parametrer(ctx: &Contexte) -> Vec<String> {
    let lecture = match import::dsn_aem::lire_dsn(&import::mois::dossier_des_bulletins(&ctx.racine)) {
        Ok(l) => l,
        Err(e) => return vec![e.phrase],
    };
    if lecture.fichiers == 0 {
        return Vec::new();
    }
    let mut faits = Vec::new();
    poser_atmp(ctx, &lecture, &mut faits);
    // Ce qui ne se pose pas se dit, et l'import reste fait (voir l'en-tete).
    if let Err(e) = poser_organismes(ctx, &lecture, &mut faits) {
        faits.push(format!("Les contrats de la DSN reprise ne se posent pas : {}", e.phrase));
    }
    poser_taux_pas(ctx, &mut faits);
    faits
}

/// CE QUE L'IMPORT A REPRIS, pour ranger ce qui manque a la configuration (`declarations::demarrage::route`) : rien
/// (aucun engagement importe, `engagement::importe`), une DSN au moins parmi les copies que l'import garde
/// (`historique/bulletins/`, celles que `parametrer` lit : `bulletins::une_dsn_reprise`, par leur nom), ou des pieces
/// sans DSN : alors, les annees dont une paie est reprise (une DSN de ces annees-la peut exister) et les salaries dont un
/// contrat repris attend sa nature (`nature::salaries_a_dire`). Le stock se lit une fois. Ce qui ne se lit pas (le
/// stock, le dossier des copies) est une panne : elle remonte.
pub(crate) fn ce_que_l_import_a_repris(ctx: &Contexte) -> socle::echec::R<declarations::demarrage::CeQueLImportARepris> {
    use declarations::demarrage::CeQueLImportARepris;
    let importes = engagement::importe::tous(&ctx.lu)?;
    if importes.is_empty() {
        return Ok(CeQueLImportARepris::Rien);
    }
    if crate::importation::bulletins::une_dsn_reprise(&ctx.racine)? {
        return Ok(CeQueLImportARepris::AvecDsn);
    }
    Ok(CeQueLImportARepris::SansDsn {
        annees: importes.iter().flat_map(|i| i.paies().keys().map(|m| m.annee())).collect(),
        natures_a_dire: crate::importation::nature::salaries_a_dire(&importes)?,
    })
}

/// LE TAUX DE PRELEVEMENT A LA SOURCE que la DGFiP a transmis a la compagnie et que ses DSN reprises appliquent
/// (S21.G00.50.006 a .008) : au magasin du PAS, comme un taux recu, date du jour du versement qui
/// l'applique (`compagnie::taux_pas::derniers_taux_des_dsn`, une inference). La validite se lit ensuite comme pour tout taux recu (`droit::pas`).
fn poser_taux_pas(ctx: &Contexte, faits: &mut Vec<String>) {
    let dossier = import::mois::dossier_des_bulletins(&ctx.racine);
    let lus = match compagnie::taux_pas::derniers_taux_des_dsn(ctx, &dossier) {
        Ok(r) => r,
        Err(e) => return faits.push(e.phrase),
    };
    let changes = match crate::gestes::taux_pas::enregistrer(ctx, &compagnie::taux_pas::TauxDUneDsn::transmis(&lus), "DSN reprises par l'import") {
        Ok(c) => c,
        Err(e) => return faits.push(format!("Les taux de prélèvement à la source des DSN reprises ne s'enregistrent pas : {}", e.phrase)),
    };
    let qui = |cle: &droit::contexte::IdSalarie| match ctx.salaries.get(cle).and_then(|s| s.nomme()).filter(|q| !q.is_empty()) {
        Some(q) => q,
        None => cle.to_string(),
    };
    for l in &lus {
        match l {
            compagnie::taux_pas::TauxDUneDsn::Transmis(salarie, recu) => {
                if !changes.iter().any(|c| c.starts_with(&format!("{} :", salarie))) {
                    continue;
                }
                // Le taux se lit dans S21.G00.50.006 a .008. Le mois du versement qui l'applique (`mis_a_disposition`, le jour du versement) : celui que la DSN declare.
                let mois = recu.mise_a_disposition().mois_civil().libelle(socle::mois::Graphie::Accentuee);
                faits.push(format!("Prélèvement à la source de {} : taux {} % transmis par la DGFiP, appliqué dans la DSN {}.", qui(salarie), socle::texte::a_virgule(recu.taux.taux()), socle::texte::de(&mois)));
            }
            // Le taux que S21.G00.50.006 n'ecrit pas comme la norme.
            compagnie::taux_pas::TauxDUneDsn::Illisible { salarie, verse_le } => {
                let mois = verse_le.mois_civil().libelle(socle::mois::Graphie::Accentuee);
                faits.push(format!("Prélèvement à la source de {} : la DSN {} applique un taux transmis par la DGFiP qu'elle n'écrit pas comme la norme : il ne se lit pas, et sa fiche reste comme elle était.", qui(salarie), socle::texte::de(&mois)));
            }
        }
    }
}

/// Les contrats des permanents que les DSN reprises portent, poses quand la compagnie se met a employer un permanent
/// (la nature d'un contrat repris dite, `import::nature::dire`) : l'ecran ne les attendait pas encore a l'import.
pub(crate) fn poser_organismes_repris(ctx: &Contexte) -> socle::echec::R<Vec<String>> {
    let lecture = import::dsn_aem::lire_dsn(&import::mois::dossier_des_bulletins(&ctx.racine))?;
    let mut faits = Vec::new();
    if lecture.fichiers > 0 {
        poser_organismes(ctx, &lecture, &mut faits)?;
    }
    Ok(faits)
}

