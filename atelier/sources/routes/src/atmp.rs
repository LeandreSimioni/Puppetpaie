//! LE CODE RISQUE ET LE TAUX AT/MP DE LA COMPAGNIE : une case de la configuration, comme les autres, datee. Le siege l'a
//! dans la fiche Employeur (`taux_atmp`), chaque autre etablissement sur sa ligne (`routes::etablissements`) : la meme
//! forme (`droit::fiche::TauxAtmp` : code risque, taux, `depuis`, `provenance`, notification), la meme regle, le meme
//! affichage. La case dit le present : le taux en vigueur aujourd'hui ; sous elle, la ligne d'avant et celle a venir.
//!
//! Chaque source ecrit une ligne datee de la meme case, avec sa provenance (`fiches::inscrire_taux_atmp`, le seul
//! endroit qui l'ecrit pour le siege ; `routes::etablissements::ecrire` pour les autres) :
//! - l'import de la compagnie : le code et le taux que declarent ses DSN reprises (S21.G00.40.040, .043), au 1er janvier de
//!   chaque annee reprise (`import::parametrage`) ;
//! - la notification recue avec les retours de la DSN (`recue`) : a sa date d'effet ; le meme taux n'y change rien, mais
//!   sa provenance s'inscrit. Si la personne a inscrit pour cette annee un autre taux, rien ne s'ecrit : le conflit se dit
//!   a l'ouverture, et c'est a elle de choisir ;
//! - le taux collectif de l'arrete de l'annee, pour un risque « TC » (annexe 1, D. 242-6-14, I ; et pour un autre
//!   etablissement nouvellement cree, D. 242-6-17) : a l'ouverture, au 1er janvier, des que l'arrete de l'annee est livre
//!   (`inscrire_l_arrete` ; un arrete ne tarifie que l'annee qu'il nomme), si aucun taux ne vaut deja a partir de ce jour ; et aussitot qu'un code TC s'inscrit sans
//!   taux ;
//! - la personne : « Inscrire le taux d'une notification », le geste ordinaire de la fiche (`enregistrer-fiche`) ; la
//!   date qu'elle tape fait foi. Si elle change un taux recu par la DSN, l'avertissement le dit.
//!
//! La paie ne lit que la case (`droit::bareme::taux_atmp_de_l_annee`) : sans ligne, ou avec une ligne perimee (un risque
//! sans TC ne vaut pas au-dela du 31 decembre de son annee), le taux se demande ; la paie applique en attendant celui de
//! l'annee d'avant (`droit::bareme::taux_atmp_applique`).
//! Ce que les textes disent (`atelier/reference/sources/tarification-atmp/LISEZ-MOI.md`) : la CARSAT notifie le code
//! risque et le taux ; l'employeur declare 999ZZ tant qu'il n'a pas de notification, sans taux (norme DSN, S21.G00.40.040
//! et .043, `norme-dsn/texte/bloc-S21.G00.40.txt` l. 1224-1315).

use droit::fiche::Lue as _;


use droit::bareme::{self, CodeRisqueAt, RisqueAtmp};
use droit::contexte::Contexte;
use droit::fiche::{Etablissement, FicheEntrepriseDatee, NotificationAtmp, ProvenanceAtmp, TauxAtmp};
use socle::date::Jour;
use socle::mois::{Annee, Graphie, Mois};
use socle::echec::{Classe, R};
use socle::texte::pourcent;

/// Le bareme livre en vigueur au 1er janvier de l'annee, celui de l'arrete de l'annee (`droit::contexte::socle_livre_au`) ;
/// `None` : le bareme livre n'a pas encore de valeur ce jour-la (`SansValeur`) ; un bareme livre qui ne se lit pas se
/// refuse.
fn socle_de(an: Annee) -> R<Option<std::sync::Arc<droit::forme_bareme::Pile>>> {
    Ok(droit::contexte::socle_livre_au(&an.premier_jour()).map_err(|m| m.reclasser(Classe::Illisible))?.ok())
}

// ------------------------------------------------------------------ les sources

/// Ou s'inscrit a la main le taux du siege.
const CASE_DU_SIEGE: &str = concat!(droit::page!(Employeur), ", « Accidents du travail (AT/MP) »");

/// LE CODE ET LE TAUX QUE LA CARSAT NOTIFIE (retour DSN de nature 34, `envois::retours::taux_atmp_d_octets`) s'inscrivent
/// a leur date d'effet, avec la notification (`le` : le jour ou elle a paru), sur l'etablissement que son SIREN et son
/// NIC designent (le taux est determine par etablissement, D. 242-6-1) : le siege (`recue_au_siege`), ou un autre
/// etablissement de la fiche (`recue_par_un_etablissement`). Une ligne que la personne a inscrite pour la meme annee avec
/// un autre code ou un autre taux ne se remplace pas : `Ok(Some(phrase))` dit le conflit, et c'est a elle de choisir.
/// `Ok(Some(phrase))` aussi quand rien ne s'inscrit, en disant pourquoi.
pub(crate) fn recue(ctx: &Contexte, n: &envois::retours::TauxAtmpNotifie, le: Option<Jour>, source: &str) -> R<Option<String>> {
    let t = TauxAtmp {
        code_risque: Some(n.code_risque.clone()),
        valeur: Some(socle::grandeurs::courte(n.taux)),
        depuis: Some(n.date_effet),
        provenance: Some(ProvenanceAtmp::Notification),
        notification: Some(NotificationAtmp { le, calcul: n.date_calcul, effet: Some(n.date_effet) }),
    };
    let au_siege = Some(&n.nic) == ctx.entreprise.nic.dite();
    let ou = match au_siege {
        true => CASE_DU_SIEGE.to_string(),
        false => format!(concat!(droit::page!(Employeur), " › Avancé, « Autres établissements », sur la ligne de l'établissement {}{}"), n.siren, n.nic),
    };
    if n.code_risque == bareme::SANS_NOTIFICATION {
        return Ok(Some(format!("{} : code risque {} ; rien n'est inscrit. Le code et le taux se lisent sur la notification (compte AT/MP sur net-entreprises) et s'inscrivent dans {}.", source, n.code_risque, ou)));
    }
    if let Some(m) = bareme::taux_atmp_refuse(&t).map_err(|m| m.reclasser(Classe::Illisible))? {
        return Ok(Some(format!("{} : {} Rien n'est inscrit ; le code et le taux de la notification (compte AT/MP sur net-entreprises) s'inscrivent dans {}.", source, m, ou)));
    }
    match au_siege {
        true => recue_au_siege(ctx, t, n, source),
        false => recue_par_un_etablissement(ctx, t, n, source, &ou),
    }
}

/// La notification du siege : dans sa case (`fiches::inscrire_taux_atmp`) ; le meme taux n'y change que la provenance.
fn recue_au_siege(ctx: &Contexte, t: TauxAtmp, n: &envois::retours::TauxAtmpNotifie, source: &str) -> R<Option<String>> {
    let fiche = crate::fiches::lire_fichier::<FicheEntrepriseDatee>(ctx)?;
    let deja = fiche.taux_atmp.as_deref().and_then(|l| droit::fiche::valeur_au(l, &n.date_effet));
    if let Some(d) = deja.filter(|d| d.provenance == Some(ProvenanceAtmp::Saisie) && d.depuis.is_some_and(|j| j.annee() == n.date_effet.annee())) {
        if d.code_risque != t.code_risque || d.valeur != t.valeur {
            return Ok(Some(conflit(&d, &t, source, CASE_DU_SIEGE)));
        }
    }
    let restent = crate::fiches::inscrire_taux_atmp(ctx, t, source)?.into_iter().flatten().collect::<Vec<_>>();
    Ok((!restent.is_empty()).then(|| restent.join(" ")))
}

/// La phrase d'un conflit entre la ligne `d` que la personne a inscrite et la ligne `t` de la notification.
fn conflit(d: &TauxAtmp, t: &TauxAtmp, source: &str, ou: &str) -> String {
    format!(
        "Conflit sur le taux AT/MP : vous avez inscrit {} ; la notification de la CARSAT ({}) dit {}. Rien n'est changé : c'est à vous de choisir. Pour prendre celui de la notification, inscrivez-le dans {}.",
        ligne_dite(d),
        source,
        ligne_dite(t),
        ou
    )
}

/// La notification d'un autre etablissement (son NIC n'est pas celui du siege) : sur sa ligne de la derniere liste des
/// etablissements, ecrite comme celles de l'ecran (`fiches::inscrire_etablissements`, qui la date au jour d'effet du
/// taux). Un etablissement que la fiche ne porte pas, ou une liste qui porte encore une valeur illisible (seule sa
/// reponse la remplace, `routes::redire`), ne recoit rien, et cela se dit.
fn recue_par_un_etablissement(ctx: &Contexte, t: TauxAtmp, n: &envois::retours::TauxAtmpNotifie, source: &str, ou: &str) -> R<Option<String>> {
    let fiche = crate::fiches::lire_fichier::<FicheEntrepriseDatee>(ctx)?;
    if droit::fiche::porte_un_illisible(fiche.etablissements.as_deref()) {
        return Ok(Some(format!(
            "{} : le taux {} (code risque {}) est celui de l'établissement {}{} ; la liste des autres établissements porte une valeur illisible : rien n'est inscrit tant qu'elle n'est pas redite.",
            source, socle::texte::virgule(n.taux), n.code_risque, n.siren, n.nic
        )));
    }
    let derniere = fiche.etablissements.as_deref().and_then(|l| droit::fiche::valeurs_datees(l).last().copied());
    // La derniere liste ne se pose au jour d'effet du taux que si elle ne change pas apres lui (la meme garde que le taux
    // collectif, `inscrire_selon`) : une liste datee apres l'effet ecrirait, a l'effet, des etablissements qu'elle n'avait
    // pas encore.
    if let Some(apres) = derniere.and_then(|v| v.depuis).filter(|d| *d > n.date_effet) {
        return Ok(Some(format!(
            "{} : le taux {} (code risque {}) de l'établissement {}{} prend effet le {}, avant la liste des autres établissements datée du {} : rien n'est inscrit ; posez-le dans {}.",
            source, socle::texte::virgule(n.taux), n.code_risque, n.siren, n.nic, n.date_effet.jj_mm_aaaa(), apres.jj_mm_aaaa(), ou
        )));
    }
    let derniere_liste = derniere.and_then(|v| v.valeur.clone());
    let mut liste: Vec<Etablissement> = derniere_liste.into_iter().flatten().collect();
    let Some(e) = liste.iter_mut().find(|e| e.nic.dite() == Some(&n.nic)) else {
        return Ok(Some(format!(
            concat!("{} : le taux {} (code risque {}) est celui de l'établissement {}{}, qui n'est ni le siège ni un des autres établissements de la fiche Employeur. Rien n'est posé ; ajoutez-le dans ", droit::page!(Employeur), " › Avancé, « Autres établissements »."),
            source, socle::texte::virgule(n.taux), n.code_risque, n.siren, n.nic
        )));
    };
    if let Some(d) = e.taux_atmp.as_ref().filter(|d| d.provenance == Some(ProvenanceAtmp::Saisie) && d.depuis.is_some_and(|j| j.annee() == n.date_effet.annee())) {
        if d.code_risque != t.code_risque || d.valeur != t.valeur {
            return Ok(Some(conflit(d, &t, source, ou)));
        }
    }
    e.taux_atmp = Some(t);
    match crate::fiches::inscrire_etablissements(ctx, &liste, n.date_effet, source) {
        Ok(restent) => Ok((!restent.is_empty()).then(|| restent.join(" "))),
        // La ligne que la fiche porte ne s'ecrit plus telle quelle (il lui manque une case que l'ecran demande) : la
        // phrase du refus dit quoi completer, et rien n'est inscrit.
        Err(e) if e.classe == Some(Classe::Refuse) => Ok(Some(format!("{} : {}", source, e.phrase))),
        Err(e) => Err(e),
    }
}

/// LE TAUX COLLECTIF DE L'ARRETE DE L'ANNEE `an` s'inscrit au 1er janvier, des que le socle livre porte l'arrete qui
/// tarifie cette annee (`bareme::arrete_de_l_annee` ; en decembre, la ligne est a venir), pour le siege et pour chaque autre etablissement dont le risque est « TC » (annexe 1,
/// D. 242-6-14, I), ou qui est nouvellement cree (D. 242-6-17, `bareme::etablissement_neuf`) ; hors de l'Alsace-Moselle
/// (art. 4 de l'arrete : l'annexe 3 y vaut, `bareme::taux_de_l_arrete`). Seulement si aucun taux ne vaut deja a partir
/// de ce 1er janvier ou apres (la notification de l'annee, deja recue, ou la saisie) ; une ligne de l'annee qui ne dit que
/// le code se complete a sa date. Le code est celui de la derniere ligne. Appele a l'ouverture, a l'import, et apres
/// l'enregistrement de la case (`SorteDeFiche::apres_ecriture`). Rend, en phrases, ce qui s'est inscrit, et les paies restees a
/// l'ancien taux (`recalculer_au_nouveau_taux`).
pub(crate) fn inscrire_l_arrete(ctx: &Contexte, an: Annee) -> R<(Vec<String>, Vec<String>)> {
    // Une annee sans socle livre n'a pas d'arrete a inscrire ; une annee dont le socle porte encore l'arrete d'une autre
    // non plus : le taux collectif ne vaut que pour l'annee que son arrete nomme (« pour l'année 2026 »).
    let socle = socle_de(an)?.filter(|s| bareme::arrete_de_l_annee(s, an));
    match socle {
        Some(socle) => inscrire_selon(ctx, an, &socle),
        None => Ok((Vec::new(), Vec::new())),
    }
}

fn inscrire_selon(ctx: &Contexte, an: Annee, socle: &droit::forme_bareme::Pile) -> R<(Vec<String>, Vec<String>)> {
    let janvier = an.premier_jour();
    let risques = bareme::risques_de(socle);
    let arrete = match bareme::arrete_atmp(socle) {
        Some(a) => a,
        None => format!("l'arrêté de tarification de {}", an),
    };
    // La note dit d'où vient la ligne, en mots ; le texte (annexe 1, code de la sécurité sociale, art. D. 242-6-14) est
    // dans `atelier/reference/sources/tarification-atmp/`.
    let note = format!("Taux collectif de {}.", arrete);
    // La ligne de l'arrete pour une case dont les lignes sont `lignes` (le siege : toutes ; un autre etablissement : la
    // sienne), si elle lui revient ; le code est celui de la derniere. Rien quand une ligne de cette annee ou d'apres
    // dit un taux, ou est d'une annee d'apres ; une ligne de cette annee qui ne dit que le code (la personne l'a inscrit
    // sans taux) se complete a sa propre date. Une ligne que l'arrete a ecrite ne retient rien : l'arrete de son annee
    // la refait a la meme date, et la meme ligne n'ecrit rien (`fiches::inscrire_taux_atmp`).
    let de_l_arrete = |lignes: &[TauxAtmp], alsace: bool, neuf: bool, depuis: Jour| -> Option<TauxAtmp> {
        // A meme date, la derniere ecrite.
        let l = lignes.iter().filter(|t| !t.est_vide()).max_by_key(|t| t.depuis)?;
        let mut a_completer: Option<Jour> = None;
        for t in lignes.iter().filter(|t| !t.est_vide() && t.provenance != Some(ProvenanceAtmp::Arrete)) {
            let Some(d) = t.depuis.filter(|d| *d >= janvier) else { continue };
            if d.annee() > an || t.valeur.is_some() {
                return None;
            }
            a_completer = Some(match a_completer {
                Some(x) => x.max(d),
                None => d,
            });
        }
        let code = l.code_risque.clone()?;
        let r = risques.iter().find(|r| r.code == code)?;
        let t = bareme::taux_de_l_arrete(r, neuf, alsace)?;
        Some(TauxAtmp {
            code_risque: Some(code),
            valeur: Some(socle::grandeurs::courte(t)),
            depuis: Some(match a_completer {
                Some(d) => d.max(depuis),
                None => depuis,
            }),
            provenance: Some(ProvenanceAtmp::Arrete),
            notification: None,
        })
    };
    let (mut dit, mut a_l_ancien) = (Vec::new(), Vec::new());
    let fiche = crate::fiches::lire_fichier::<FicheEntrepriseDatee>(ctx)?;
    // Le siege. Une case qui porte encore une valeur illisible ne s'ecrit pas : seule sa reponse la remplace
    // (`routes::redire`) ; l'arrete ne s'y inscrit qu'une fois toutes ses valeurs redites.
    let siege: Vec<TauxAtmp> = fiche.taux_atmp.as_deref().filter(|l| !droit::fiche::porte_un_illisible(Some(l))).into_iter().flatten().filter_map(|d| d.valeur.clone()).collect();
    let alsace = bareme::en_alsace_moselle(ctx.entreprise_au(&janvier).code_postal.portee());
    if let Some(t) = de_l_arrete(&siege, alsace, false, janvier) {
        // Bref : la fiche dit le code, la date et l'origine de la ligne ; deux annees peuvent s'inscrire ensemble.
        let phrase = format!("Taux AT/MP {}, siège : {}.", an, taux_collectif_dit(&t));
        if let Some(restent) = crate::fiches::inscrire_taux_atmp(ctx, t, &note)? {
            dit.push(phrase);
            a_l_ancien.extend(restent);
        }
    }
    // Les autres etablissements : la derniere liste, si elle ne change pas apres ce 1er janvier ; un etablissement ouvert
    // dans l'annee, a son ouverture.
    if droit::fiche::porte_un_illisible(fiche.etablissements.as_deref()) {
        return Ok((dit, a_l_ancien));
    }
    let Some(liste) = fiche.etablissements.as_deref().and_then(|l| droit::fiche::valeurs_datees(l).last().copied()).filter(|v| v.depuis.is_none_or(|d| d <= janvier)).and_then(|v| v.valeur.clone()) else {
        return Ok((dit, a_l_ancien));
    };
    let mut changee = false;
    let mut nouvelle = Vec::new();
    for mut e in liste {
        if let Some(ouverture) = e.ouverture {
            let depuis = ouverture.max(janvier);
            let neuf = bareme::etablissement_neuf(&e, an);
            let alsace = bareme::en_alsace_moselle(e.code_postal.portee());
            // La même ligne, déjà écrite, n'écrit rien (comme au siège, `fiches::inscrire_taux_atmp`).
            let de_l_arrete_neuve = e.taux_atmp.as_ref().and_then(|l| de_l_arrete(std::slice::from_ref(l), alsace, neuf, depuis)).filter(|t| e.taux_atmp.as_ref() != Some(t));
            if let Some(t) = de_l_arrete_neuve {
                dit.push(format!("Taux AT/MP {}, établissement {} : {}.", an, nom_de(&e), taux_collectif_dit(&t)));
                e.taux_atmp = Some(t);
                changee = true;
            }
        }
        nouvelle.push(e);
    }
    let liste: Vec<Etablissement> = nouvelle;
    if changee {
        a_l_ancien.extend(crate::fiches::inscrire_etablissements(ctx, &liste, janvier, &note)?);
    }
    Ok((dit, a_l_ancien))
}

/// LA CASE DU TAUX AT/MP D'UN AUTRE ETABLISSEMENT `nic`, en liste datee comme celle du siege : chaque ligne que porte une
/// version de la liste des etablissements, a sa propre date, une fois, avec la note de la version qui l'a portee la
/// premiere.
fn case_d_un_etablissement(versions: &[&droit::fiche::Datee<Vec<Etablissement>>], nic: Option<&droit::fiche::Nic>) -> Vec<droit::fiche::Datee<TauxAtmp>> {
    let mut out: Vec<droit::fiche::Datee<TauxAtmp>> = Vec::new();
    for v in versions {
        for t in v.valeur.iter().flatten().filter(|x| x.nic.dite() == nic).filter_map(|x| x.taux_atmp.clone()).filter(|t| !t.est_vide()) {
            if !out.iter().any(|d| d.valeur.as_ref() == Some(&t)) {
                out.push(droit::fiche::Datee::dite(t.depuis, Some(t), v.note.clone()));
            }
        }
    }
    out
}

/// Le nom d'un etablissement : son libelle, sinon son NIC.
fn nom_de(e: &Etablissement) -> String {
    match (e.libelle.remplie(), e.nic.portee()) {
        (Some(l), _) => l.to_string(),
        (None, Some(n)) => n.to_string(),
        (None, None) => "sans nom".to_string(),
    }
}
// ------------------------------------------------------------------ ce que la fiche Employeur en dit

/// Un taux que l'arrete vient d'inscrire, en bref : la case dit le reste (`ligne_dite`).
fn taux_collectif_dit(t: &TauxAtmp) -> String {
    match t.valeur {
        Some(v) => format!("{} (taux collectif)", pourcent(v)),
        None => "sans taux".to_string(),
    }
}

/// UNE LIGNE DE LA CASE en mots : son taux, son code, sa date, et d'ou elle vient.
fn ligne_dite(t: &TauxAtmp) -> String {
    let d_ou = match (t.provenance, &t.notification) {
        (Some(ProvenanceAtmp::Notification), n) => {
            let le: String = n.as_ref().and_then(|n| n.calcul.or(n.le)).iter().map(|j| format!(" du {}", j.jj_mm_aaaa())).collect();
            format!("reçu par la DSN (notification{})", le)
        }
        (Some(ProvenanceAtmp::Arrete), _) => format!("taux collectif de l'arrêté{}", t.depuis.iter().map(|j| format!(" {}", j.annee())).collect::<String>()),
        (Some(ProvenanceAtmp::Import), _) => "repris à l'import".to_string(),
        (Some(ProvenanceAtmp::Saisie), _) => "inscrit dans PuppetPaie".to_string(),
        (None, _) => "inscrit".to_string(),
    };
    let taux = match t.valeur {
        Some(v) => pourcent(v),
        None => "sans taux".to_string(),
    };
    let code: String = t.code_risque.iter().map(|c| format!(", code risque {}", c)).collect();
    let depuis: String = t.depuis.iter().map(|j| format!(" à partir du {}", j.jj_mm_aaaa())).collect();
    format!("{}{}{} : {}", taux, code, depuis, d_ou)
}

/// LA LIGNE D'AVANT, CELLE EN VIGUEUR `aujourdhui` ET CELLE A VENIR d'une case du taux AT/MP, en mots, telles que
/// `droit::fiche::temps_au` les lit, chacune avec sa note ; une ligne qui ne dit rien est vide, et une ligne du meme
/// code et du meme taux que celle en vigueur, d'ou qu'elle vienne, n'est pas un changement.
fn trois(liste: &[droit::fiche::Datee<TauxAtmp>], aujourdhui: &Jour) -> R<Vec<String>> {
    let liste: Vec<droit::fiche::Datee<TauxAtmp>> = liste.iter().map(|d| droit::fiche::Datee { valeur: d.valeur.clone().filter(|t| !t.est_vide()), ..d.clone() }).collect();
    let taux = |t: &TauxAtmp| t.valeur.map(socle::grandeurs::sans_zero);
    let temps = droit::fiche::temps_au(&liste, aujourdhui, |a, b| a.code_risque == b.code_risque && taux(a) == taux(b)).map_err(|m| m.reclasser(Classe::Illisible))?;
    let dite = |devant: &str, t: Option<&TauxAtmp>, depuis: Option<Jour>, jusqu_au: Option<Jour>, note: Option<String>| -> String {
        let ligne = match t.filter(|t| !t.est_vide()) {
            Some(t) => ligne_dite(t),
            None => format!("aucun taux{}", depuis.iter().map(|j| format!(" à partir du {}", j.jj_mm_aaaa())).collect::<String>()),
        };
        let jusqu: String = jusqu_au.iter().map(|j| format!(", jusqu'au {}", j.jj_mm_aaaa())).collect();
        let note: String = note.iter().map(|n| format!(" ({})", n)).collect();
        format!("{}{}{}{}.", devant, ligne, jusqu, note)
    };
    let mut lignes = Vec::new();
    lignes.extend(temps.avant.map(|a| dite("Avant : ", Some(&a.valeur), None, Some(a.jusqu_au), a.note)));
    lignes.extend(temps.en_vigueur.filter(|e| e.valeur.as_ref().is_some_and(|t| !t.est_vide())).map(|e| dite("En vigueur : ", e.valeur.as_ref(), e.depuis, None, e.note)));
    lignes.extend(temps.a_venir.map(|a| dite("À venir : ", a.valeur.as_ref(), Some(a.depuis), None, a.note)));
    Ok(lignes)
}

/// La phrase du taux de l'annee lu par la paie (`lu` : `bareme::taux_atmp_de_l_annee`), et, quand il manque, ce qui
/// manque et ou le lire (aucune explication : la paie le lit).
fn dire(lu: Option<socle::echec::R<TauxAtmp>>, an: Annee, nom: &Option<String>) -> (String, Option<String>) {
    match lu {
        Some(Ok(t)) => match t.valeur {
            Some(v) => (format!("Taux AT/MP {} : {}{}.", an, pourcent(v), nom.iter().map(|n| format!(", code risque {}", n)).collect::<String>()), None),
            None => (
                format!("Taux AT/MP {} : pas encore de notification (999ZZ).", an),
                Some(format!("999ZZ : la compagnie n'a pas encore reçu de notification de la CARSAT. La DSN le déclare ainsi, sans taux. Aucun texte ne dit quel taux le bulletin cotise en attendant : le logiciel ne calcule pas la paie de {} tant que le code et le taux notifiés ne sont pas inscrits.", an)),
            ),
        },
        Some(Err(m)) => (format!("Taux AT/MP {} : à inscrire.", an), Some(m.phrase.to_string())),
        None => (
            format!("Taux AT/MP {} : pas encore dit.", an),
            Some(format!("Le code risque et le taux AT/MP de {} ne sont pas dits : ils sont sur la notification de la CARSAT, et s'inscrivent ici avec la date à partir de laquelle ils valent.", an)),
        ),
    }
}

/// Ou se lit la notification de la CARSAT.
const OU_LE_LIRE: &str = "La CARSAT notifie à la compagnie son code risque et son taux : la notification se lit dans le compte AT/MP de net-entreprises (compte entreprise › Accidents du travail et maladies professionnelles). Si elle dit un autre taux, changez-le ici.";

/// Le risque tel que l'arrete de l'annee l'ecrit : son code, son libelle et ses precisions.
fn risque_dit(r: &RisqueAtmp) -> String {
    // L'arrete ecrit certains codes autrement que la DSN (`code_arrete`) ; les autres, il les ecrit tels quels.
    let code = match &r.code_arrete {
        Some(c) => c.a_l_arrete(),
        None => r.code.to_string(),
    };
    let precisions: String = r.precisions.iter().map(|p| format!(" ({})", p)).collect();
    format!("Risque {} : {}{}.", code, r.libelle, precisions)
}

/// CE QUE DIT LA CASE DU TAUX AT/MP DU SIEGE, sur la fiche Employeur (route `fiche`) : sous elle, rien quand la paie lit
/// le taux de l'annee (les cases le montrent), et quand il manque, sa phrase et ce qui manque (`dit`) ; dans son « i »,
/// la ligne d'avant, celle en vigueur et celle a venir avec d'ou elles viennent, le risque tel que l'arrete l'ecrit, et
/// ou lire la notification (`info`) ; la date qu'une ligne neuve propose (`propose_depuis`).
pub(crate) struct DitDeLaCase {
    pub(crate) dit: Vec<String>,
    pub(crate) info: String,
    pub(crate) propose_depuis: Jour,
}

/// Les risques que le socle de l'annee connait, et le nom d'un code tel que l'arrete l'ecrit avec son risque.
struct Risques(Vec<RisqueAtmp>);

impl Risques {
    fn de(socle: Option<&droit::forme_bareme::Pile>) -> Risques {
        Risques(socle.iter().flat_map(|s| bareme::risques_de(s)).collect())
    }

    fn nom_de(&self, code: &Option<CodeRisqueAt>) -> (Option<String>, Option<&RisqueAtmp>) {
        let r = code.as_ref().and_then(|c| self.0.iter().find(|r| r.code == *c));
        (r.and_then(|r| r.code_arrete.as_ref().map(CodeRisqueAt::a_l_arrete)).or_else(|| code.as_ref().map(CodeRisqueAt::to_string)), r)
    }
}

/// Ce qu'une case du taux AT/MP dit dans son « i » : ses trois lignes, son risque, et ou le lire.
fn info(lignes: Vec<String>, risque: Option<&RisqueAtmp>) -> String {
    lignes.into_iter().chain(risque.map(risque_dit)).chain(std::iter::once(OU_LE_LIRE.to_string())).collect::<Vec<_>>().join(" ")
}

/// Ce que dit la case du taux AT/MP du siege, aujourd'hui (voir `DitDeLaCase`).
pub(crate) fn dit_de_la_case(ctx: &Contexte) -> R<DitDeLaCase> {
    let aujourdhui = ctx.aujourdhui;
    let an = aujourdhui.annee();
    let socle = socle_de(an)?;
    let risques = Risques::de(socle.as_deref());
    let siege: Vec<droit::fiche::Datee<TauxAtmp>> = ctx.entreprise_brute().taux_atmp.iter().flatten().cloned().collect();
    let lignes = trois(&siege, &aujourdhui)?;
    let code = ctx.entreprise.taux_atmp.as_ref().and_then(|t| t.code_risque.clone());
    let (nom, risque) = risques.nom_de(&code);
    let (phrase, explication) = dire(ctx.taux_atmp_de(an), an, &nom);
    Ok(DitDeLaCase {
        // Le taux de l'annee lu, la case ne dit rien sous elle : ses cases le montrent.
        dit: match explication {
            Some(e) => vec![phrase, e],
            None => Vec::new(),
        },
        info: info(lignes, risque),
        // L'annee dont le taux est attendu ; sinon la suivante, dont la notification viendra.
        propose_depuis: if ctx.taux_atmp_attendu(an).is_some() { an } else { an.suivante()? }.premier_jour(),
    })
}

/// CE QUE DIT LA CASE DES AUTRES ETABLISSEMENTS, dans son « i » : pour chacun, son nom, la phrase du taux de l'annee et
/// ce qui manque, ses trois lignes et son risque (un code laisse vide prend celui de la compagnie,
/// `routes::etablissements`). Rien sans autre etablissement.
pub(crate) fn info_des_etablissements(ctx: &Contexte) -> R<Option<String>> {
    let aujourdhui = ctx.aujourdhui;
    let an = aujourdhui.annee();
    let socle = socle_de(an)?;
    let risques = Risques::de(socle.as_deref());
    let brute = ctx.entreprise_brute();
    // Chaque ligne de chaque version de la liste, par NIC.
    let versions: Vec<&droit::fiche::Datee<Vec<Etablissement>>> = brute.etablissements.iter().flat_map(|l| droit::fiche::valeurs_datees(l)).collect();
    let mut dits = Vec::new();
    for e in ctx.etablissements_dits() {
        let lignes = trois(&case_d_un_etablissement(&versions, e.nic.dite()), &aujourdhui)?;
        let code = e.taux_atmp.as_ref().and_then(|t| t.code_risque.clone());
        let (nom, r) = risques.nom_de(&code);
        let lu = e.taux_atmp.as_ref().and_then(|t| bareme::taux_atmp_de_l_annee(t, an, socle.as_deref(), bareme::en_alsace_moselle(e.code_postal.portee())));
        let (phrase, explication) = dire(lu, an, &nom);
        let tete: Vec<String> = std::iter::once(format!("{} — {}", nom_de(&e), phrase)).chain(explication).chain(lignes).chain(r.map(risque_dit)).collect();
        dits.push(tete.join(" "));
    }
    Ok((!dits.is_empty()).then(|| dits.join(" ")))
}

/// UN TAUX AT/MP QUI CHANGE RECALCULE LES PAIES ECRITES A L'ANCIEN, parties ou non. Apres l'ecriture de la fiche Employeur,
/// ses lignes AT/MP (le siege et chaque autre etablissement) se comparent a celles qu'`avant` lisait ; si l'une a change,
/// chaque salarie rouvre, dans la meme marche, ses paies a partir du mois de la plus ancienne qui n'appliquent pas le taux
/// de leur etablissement (`engagement::etats::rouvrir_a_l_ancien_taux_atmp`). Ce qui est declare se corrige alors comme
/// toute correction ; l'enregistrement le dit (`mois_declares_a_l_ancien_taux`). Rend, en phrases, les paies qui restent a
/// l'ancien taux et pourquoi : elles n'arretent ni celles des autres, ni le taux.
pub(crate) fn recalculer_au_nouveau_taux(avant: &Contexte) -> R<Vec<String>> {
    let relu = mur::relu(avant)?;
    let Some(depuis) = premier_changement(avant.entreprise_brute(), relu.entreprise_brute()) else { return Ok(Vec::new()) };
    let compagnie = engagement::variables::variables_de_la_compagnie(&relu.lu);
    let departs = envois::journal::lu(&relu.racine)?.departs;
    let a_partir_de = depuis.map(|j| Mois::du_jour(&j));
    let attendu = |mois: Mois, salarie: &droit::fiche::SalarieDuContrat| {
        let ent = relu.entreprise_du_mois(mois);
        let nic = bareme::etablissement_de(&ent, salarie)?;
        let lieu = (Some(&nic) != ent.nic_principal()).then_some(nic);
        Ok(taux_du_mois(&relu, mois)?.into_iter().find(|(l, _, _)| *l == lieu).and_then(|(_, _, taux)| taux))
    };
    let restent = match socle::echec::ou_son_refus(engagement::etats::rouvrir_a_l_ancien_taux_atmp(&relu, &compagnie, a_partir_de, attendu, &departs))? {
        Ok(echecs) => echecs,
        Err(e) => vec![e],
    };
    restent.into_iter().map(|e| Ok(format!("Paies restées à l'ancien taux AT/MP. {}", e.trier()?.phrase))).collect()
}

/// CE QUI EST DECLARE A L'ANCIEN TAUX, ET QUELLE DSN LE CORRIGE, se disent quand la ligne AT/MP change : les mois declares
/// dont le taux n'est plus le meme au siege ou dans un autre etablissement (`taux_du_mois`). Tant que la DSN d'un mois se
/// remplace, elle se refait ; sinon la DSN suivante annule le mois et le redeclare (`dsn::lignes_regularisees`) ; celui que
/// l'ancien logiciel a declare n'est pas d'ici (`recalculer_au_nouveau_taux`). Un code risque qui change
/// apres le dernier mois declare se declare de lui-meme (`declarations::changements_contrat`) ; pour un mois deja declare, il
/// demande un bloc « Changements contrat » que la DSN d'ici n'ecrit pas (fiche 863 de net-entreprises, « Le code risque
/// accident du travail a changé ») : il se dit aussi. Une premiere ligne ne change aucun taux declare.
pub(crate) fn mois_declares_a_l_ancien_taux(avant: &Contexte) -> R<Vec<String>> {
    let relu = mur::relu(avant)?;
    if premier_changement(avant.entreprise_brute(), relu.entreprise_brute()).is_none() {
        return Ok(Vec::new());
    }
    let departs = envois::journal::lu(&relu.racine)?.departs;
    let (mut a_refaire, mut a_corriger, mut d_ailleurs, mut du_code) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for mois in engagement::stock::Stock::du_dossier(&relu.racine, &relu.lu.catalogues)?.mois_saisis(Mois::du_jour(&relu.aujourdhui))? {
        let de_l_ancien_logiciel = engagement::importe::dsn_deposee(&relu.lu, mois)?.is_some();
        if !de_l_ancien_logiciel && !departs.dsn_partie(mois) {
            continue;
        }
        let apres = taux_du_mois(&relu, mois)?;
        let change = |quoi: &dyn Fn(&TauxDUnLieu, &TauxDUnLieu) -> bool, avant: &[TauxDUnLieu]| avant.iter().any(|a| !apres.iter().any(|b| a.0 == b.0 && quoi(a, b)));
        let avant = taux_du_mois(avant, mois)?;
        let dit = mois.libelle(Graphie::Accentuee);
        if change(&|a, b| a.1 == b.1, &avant) {
            du_code.push(dit.clone());
        }
        if !change(&|a, b| a.2 == b.2, &avant) {
            continue;
        }
        if de_l_ancien_logiciel {
            d_ailleurs.push(dit);
        } else if declarations::produire_regularisations::se_corrige_ailleurs(&relu, &departs, mois)? {
            a_corriger.push(dit);
        } else {
            a_refaire.push(dit);
        }
    }
    let phrase = |mois: Vec<String>, quoi: &str| (!mois.is_empty()).then(|| format!("{} : {}", quoi, mois.join(", ")));
    Ok([
        phrase(a_refaire, "DSN à refaire au nouveau taux AT/MP, elle remplace celle qui est partie").map(|p| format!("{}.", p)),
        phrase(a_corriger, "Déclaré à l'ancien taux AT/MP").map(|p| {
            format!("{}. La prochaine DSN annule ces montants et les redéclare au nouveau taux ; ce taux ne change pas le net des salariés (guide de l'Urssaf sur les régularisations, § 3.5).", p)
        }),
        phrase(d_ailleurs, "Déclaré à l'ancien taux AT/MP par votre ancien logiciel").map(|p| format!("{}. PuppetPaie ne corrige pas ce que cet ancien logiciel a déclaré : voyez-le avec l'Urssaf (net-entreprises, fiche 863).", p)),
        phrase(du_code, "Le code risque change pour des mois déjà déclarés").map(|p| format!("{}. La DSN ne le dit pas pour eux : voyez-le avec l'Urssaf (net-entreprises, fiche 863).", p)),
    ]
    .into_iter()
    .flatten()
    .collect())
}

/// Le taux d'un lieu (`taux_du_mois`) : l'etablissement (`None` : le siege), son code risque, son taux.
type TauxDUnLieu = (Option<droit::fiche::Nic>, Option<CodeRisqueAt>, Option<socle::grandeurs::Taux>);

/// Le code risque et le taux AT/MP que la paie de `mois` applique (`droit::bareme::taux_atmp_applique`), au siege (`None`)
/// et dans chaque autre etablissement (son NIC) qui en a un.
fn taux_du_mois(ctx: &Contexte, mois: Mois) -> R<Vec<TauxDUnLieu>> {
    let socle = socle_de(mois.annee())?;
    let ent = ctx.entreprise_du_mois(mois);
    let siege = ent.taux_atmp.as_ref().map(|t| (None, t, ent.code_postal.portee()));
    let autres = ent.secondaires().into_iter().filter_map(|e| e.taux_atmp.as_ref().map(|t| (e.nic.dite().cloned(), t, e.code_postal.portee())));
    Ok(siege
        .into_iter()
        .chain(autres)
        .filter_map(|(nic, dit, cp)| match bareme::taux_atmp_applique(dit, mois.annee(), socle.as_deref(), bareme::en_alsace_moselle(cp)) {
            Some(Ok(t)) => Some((nic, t.code_risque, t.valeur)),
            Some(Err(_)) | None => None,
        })
        .collect())
}

/// LE PREMIER JOUR OU UNE LIGNE AT/MP DIFFERE entre deux etats de la fiche Employeur : `None`, aucune ; `Some(None)`, une
/// ligne de tout temps (sans date).
fn premier_changement(a: &FicheEntrepriseDatee, b: &FicheEntrepriseDatee) -> Option<Option<Jour>> {
    fn ecart<T: PartialEq>(a: &[(Option<Jour>, T)], b: &[(Option<Jour>, T)]) -> Option<Option<Jour>> {
        a.iter().filter(|x| !b.contains(x)).chain(b.iter().filter(|x| !a.contains(x))).map(|(d, _)| *d).min()
    }
    let siege = |f: &FicheEntrepriseDatee| -> Vec<(Option<Jour>, Option<TauxAtmp>)> { f.taux_atmp.iter().flatten().map(|d| (d.depuis, d.valeur.clone())).collect() };
    let autres = |f: &FicheEntrepriseDatee| -> Vec<(Option<Jour>, Vec<_>)> {
        f.etablissements.iter().flatten().map(|d| (d.depuis, d.valeur.iter().flatten().map(|e: &Etablissement| (e.nic.clone(), e.taux_atmp.clone())).collect())).collect()
    };
    [ecart(&siege(a), &siege(b)), ecart(&autres(a), &autres(b))].into_iter().flatten().min()
}
