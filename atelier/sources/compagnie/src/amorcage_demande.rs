//! Demander a la DGFiP le taux de PAS d'un salarie qui n'en a pas de valide : qui (`a_combler`), si une demande est deja
//! partie sans reponse (`en_cours`), et le signalement d'amorcage qui la porte (`ecrire`).
//!
//! Deux usages : le motif 01 (embauche effective), qui part avec la DPAE (`depot_acte::deposer_dpae` : les signalements
//! s'ecrivent et se deposent dans le geste du depot) ; le motif 07 (changement de logiciel declaratif), que l'outil de
//! l'atelier ecrit sans le deposer (`produire`). UN SIGNALEMENT, UN INDIVIDU, UN FICHIER.
//!
//! UNE DEMANDE, UNE FOIS : un salarie dont l'engagement n'a pas de taux valide au jour de son versement est demande, sauf
//! si une demande est partie depuis le dernier taux recu pour lui et que sa reponse est encore attendue (`en_cours`). Ce qui
//! ne se demande pas se dit : un salarie sans NIR, une demande deja partie.

use socle::echec::Classe;
use std::path::PathBuf;

use engagement::calcul::Paie;
use engagement::variables::VariablesDeLaCompagnie;
use droit::contexte::{Contexte, IdSalarie};
use droit::nature_declaration::NatureDEvenementDeclencheur;
use declarations::dsn_ecrite::TraceDeLaDsn;
use droit::type_declaration::TypeDeLaDeclaration;
use socle::date::Jour;
use socle::echec::{erreur, R};
use socle::mode::Mode;
use socle::mois::Mois;

/// Ce qu'on demande de produire (l'outil de l'atelier).
pub struct Demande<'a> {
    pub motif: NatureDEvenementDeclencheur,
    /// Le mois de paie ou lire le contrat a declarer.
    pub mois: Mois,
    /// `--salarie` : seulement ceux-la (`None` : tous ceux qui ont un taux a demander).
    pub salaries: Option<&'a [droit::contexte::IdSalarie]>,
    pub mode: Mode,
    pub forcer: bool,
    pub constitution: Jour,
}

/// Un salarie dont le taux manque, et le contrat qui le declarerait.
pub struct Ligne {
    pub salarie: droit::contexte::IdSalarie,
    pub libelle: String,
    /// Le numero du contrat qui porte la demande, s'il en a un.
    pub contrat: Option<engagement::numeros::NumeroContrat>,
    /// Pourquoi ce salarie ne part pas ; vide : il part.
    pub pourquoi_pas: String,
    indice: usize,
}

/// Ce que `produire` vient d'ecrire : un fichier par individu.
pub struct Lot {
    pub motif: NatureDEvenementDeclencheur,
    pub dossier: PathBuf,
    pub fichiers: Vec<PathBuf>,
    pub lignes: Vec<Ligne>,
    pub ecartes: Vec<Ligne>,
    pub recapitulatif: PathBuf,
}

/// Une demande partie, dont la reponse n'est pas encore la.
pub struct EnCours {
    pub quand: Jour,
    /// La DGFiP repond « dans un délai qui ne devrait pas excéder 5 jours ouvrés » (BOI-IR-PAS-30-10-20, § 30,
    /// `atelier/reference/sources/bofip/BOI-IR-PAS-30-10-20-extrait-taux.md`).
    pub avant: Jour,
}

/// `"%-Ns" % texte`.
fn gauche(t: &str, n: usize) -> String {
    format!("{}{}", t, " ".repeat(n.saturating_sub(t.chars().count())))
}

/// Le delai de la reponse de la DGFiP : « un délai qui ne devrait pas excéder 5 jours ouvrés » (BOI-IR-PAS-30-10-20, § 30),
/// ni samedi, ni dimanche, ni fete legale.
fn delai_de_la_reponse() -> R<socle::date::JoursOuvres> {
    Ok(droit::regles::regles()?.reponse_de_la_dgfip.delai)
}

/// LA DEMANDE DE TAUX DU SALARIE `cle` QUI ATTEND SA REPONSE : le dernier signalement d'amorcage reel parti pour lui
/// (accepte, et pas refuse au bilan : regle 5), s'il est parti apres le dernier taux recu pour lui, et tant que le delai
/// de la reponse n'est pas passe (« un délai qui ne devrait pas excéder 5 jours ouvrés », BOI-IR-PAS-30-10-20, § 30).
/// Passe ce delai, elle n'attend plus rien : sa paie prend la grille (§ 10, « à défaut, le taux résultant de
/// l'application d'une grille de taux par défaut ») et le taux se demande de nouveau, comme la premiere fois (§ 20 :
/// « peuvent demander [...] par anticipation ») ; INFERENCE : le texte ne dit pas ce que devient une demande restee sans
/// reponse, il ne la fait pas attendre au-dela du delai. Il se lit au journal de ce qui est parti ; rien d'autre ne le
/// garde.
pub fn en_cours(ctx: &Contexte, cle: &IdSalarie) -> R<Option<EnCours>> {
    let lignes = envois::journal::lu(&ctx.racine).map_err(|e| e.reclasser(Classe::Disque))?.lignes;
    let pour_lui = |l: &envois::journal::Ligne| l.versions().is_some_and(|v| v.iter().any(|x| x.salarie == *cle));
    let derniere = envois::journal::filtrer(&lignes, Some(documents::Acte::Dsn), None, Some(Mode::Reel))
        .filter(|l| l.accepte() && l.nature_dsn() == Some(declarations::amorcage::NATURE) && pour_lui(l) && !envois::etats::refuse_par_un_retour(l))
        .last();
    let Some(l) = derniere else { return Ok(None) };
    // L'heure de la demande ; un jour seul compte de son debut.
    let partie = match l.quand() {
        socle::paris::InstantOuJour::Instant(i) => Some(i),
        socle::paris::InstantOuJour::Jour(j) => socle::paris::Moment::a_paris(j, socle::paris::HeureDuJour::MINUIT),
    }
    .ok_or_else(|| erreur(Classe::Illisible, socle::mots!("Le jour d'une demande de taux partie ne se lit pas au journal.")))?;
    // Un taux recu depuis la demande y a repondu.
    let recus = droit::pas::recus(ctx, cle).map_err(|e| e.reclasser(Classe::Illisible))?;
    if recus.last().map(|r| r.mis_a_disposition).is_some_and(|d| d >= partie) {
        return Ok(None);
    }
    let jour = l.quand().jour();
    let delai = delai_de_la_reponse()?;
    let avant = socle::feries::compte_du_calendrier(droit::feries::feries, |f| delai.apres(jour, f))?;
    Ok((ctx.aujourdhui <= avant).then_some(EnCours { quand: jour, avant }))
}

/// QUI A BESOIN D'UN TAUX, et par quel contrat on le demanderait : un salarie dont un engagement de `paies` n'a pas de taux
/// DGFiP valide au jour de son versement (`droit::pas::situation`, `Engagement::date_du_versement`). Rend la liste
/// ENTIERE, ecartes compris : chacun dit pourquoi il part ou ne part pas. Un contrat par individu : le signalement en
/// porte un (1,1). `forcer` : demander encore, une demande deja partie (le signalement rejete par la plate-forme).
pub fn a_combler(ctx: &Contexte, paies: &[Paie], motif: NatureDEvenementDeclencheur, forcer: bool) -> R<Vec<Ligne>> {
    use declarations::amorcage as am;
    let cle_de = |p: &Paie| p.salarie.id.clone();
    let mut cles: Vec<droit::contexte::IdSalarie> = Vec::new();
    for p in paies {
        let c = cle_de(p);
        if !cles.contains(&c) {
            cles.push(c);
        }
    }
    cles.sort();
    let mut lignes = Vec::new();
    for cle in &cles {
        let mut besoin: Option<(usize, droit::pas::Situation)> = None;
        for (i, p) in paies.iter().enumerate().filter(|(_, p)| cle_de(p) == *cle) {
            let verse = p.engagement.date_du_versement().map_err(|e| e.reclasser(Classe::Illisible))?;
            let s = droit::pas::situation(ctx, cle, Some(verse), Some(p.engagement.mois))?;
            if s.situation == droit::pas::SituationDuTaux::SansNir || s.a_demander {
                besoin = Some((i, s));
                break;
            }
        }
        let Some((i, s)) = besoin else { continue };
        // SANS NIR, LA DGFiP N'A PERSONNE A QUI REPONDRE : la demande ne part pas, et cela se dit.
        if s.situation == droit::pas::SituationDuTaux::SansNir {
            lignes.push(Ligne { salarie: cle.clone(), libelle: s.libelle.to_string(), contrat: None, pourquoi_pas: concat!("sans NIR sur sa fiche (", droit::page!(Salaries), "), la DGFiP n'a personne à qui répondre").into(), indice: i });
            continue;
        }
        let p = &paies[i];
        let mut l = Ligne {
            salarie: cle.clone(),
            libelle: s.libelle.to_string(),
            contrat: p.engagement.numero.clone(),
            pourquoi_pas: String::new(),
            indice: i,
        };
        match en_cours(ctx, cle)? {
            Some(d) if !forcer => {
                l.pourquoi_pas = format!("demande déjà partie le {}, réponse attendue avant le {}", d.quand.jj_mm_aaaa(), d.avant.jj_mm_aaaa());
            }
            _ => {
                if let Err(e) = am::verifier(p, motif, TypeDeLaDeclaration::Normale, None) {
                    match e {
                        declarations::fctu::Echec::Impossible(m) => l.pourquoi_pas = m.phrase,
                        autre => return Err(autre.en_classe(Classe::Refuse)),
                    }
                }
            }
        }
        lignes.push(l);
    }
    Ok(lignes)
}

/// ECRIT LE SIGNALEMENT D'AMORCAGE de chaque ligne retenue, dans `dossier` (celui de sa piece, sous les sorties du mois
/// que leur porte donne, `SortiesDuMois::ecrire`), un fichier par individu
/// (`Amorcage<motif>_<salarie>_<AAAAMMJJ>.dsn`), constitue le jour `constitution`. UN NUMERO D'ORDRE PAR FICHIER, a la
/// suite de tous les signalements deja partis : la sequence ne se remet jamais a zero (cahier technique DSN, p. 136), et
/// deux signalements au meme ordre ne passent pas (p. 14) ; ecrits ensemble, ils se suivent. Ils se notent au journal
/// des pieces ecrites une fois ranges (`noter`), hors de l'ecriture des sorties du mois.
pub fn ecrire(
    ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, paies: &[Paie], retenues: &[Ligne], motif: NatureDEvenementDeclencheur, dossier: &std::path::Path, constitution: Jour, mode: Mode,
) -> R<Vec<(PathBuf, TraceDeLaDsn)>> {
    use declarations::amorcage as am;
    let premier = droit::natures::NumeroDOrdre::suivant(envois::journal::dernier_ordre_des_signalements(&ctx.racine).map_err(|e| e.reclasser(Classe::Refuse))?)?;
    let departs = envois::journal::lu(&ctx.racine).map(|j| j.departs).map_err(|e| e.reclasser(Classe::Disque))?;
    let mut fichiers = Vec::new();
    let mut ordre: Option<droit::natures::NumeroDOrdre> = None;
    for l in retenues {
        let o = match ordre {
            Some(precedent) => droit::natures::NumeroDOrdre::suivant(Some(precedent))?,
            None => premier,
        };
        ordre = Some(o);
        let options = am::Options {
            motif,
            type_declaration: TypeDeLaDeclaration::Normale,
            ordre: o,
            remplace: None,
            mode,
            date_constitution: Some(constitution),
        };
        let (texte, trace) = am::generer(ctx, compagnie, &paies[l.indice], &options, &departs).map_err(|e| e.en_classe(Classe::Refuse))?;
        let cible = dossier.join(format!("{}{}_{}_{}.dsn", documents::SorteDePieceProduite::Amorcage.prefixe(), motif, l.salarie, constitution.aaaammjj()));
        crate::pieces_ecrites::refuser_si_partie(&ctx.racine, &cible)?;
        declarations::dsn::ecrire(&texte, &cible).map_err(|e| e.reclasser(Classe::Disque))?;
        fichiers.push((cible, trace));
    }
    Ok(fichiers)
}

/// NOTE AU JOURNAL DES PIECES ECRITES les signalements `fichiers` qu'`ecrire` a poses, chacun avec ce que son en-tete
/// porte, une fois ranges dans les sorties de leur mois (en vrac, ou dans l'archive de l'exercice d'une annee close).
pub fn noter(ctx: &Contexte, fichiers: &[(PathBuf, TraceDeLaDsn)]) -> R<()> {
    for (f, trace) in fichiers {
        crate::pieces_ecrites::noter_piece_ecrite(&ctx.racine, &crate::pieces_ecrites::cle_de_piece(f), None, None, Some(trace.clone()))?;
    }
    Ok(())
}

/// `produire` (l'outil de l'atelier) : ecrit un signalement par individu qui a un taux a demander, et son
/// recapitulatif ; rien ne se depose. `ecrits` : les fichiers poses, au fur et a mesure.
pub fn produire(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, paies: &[Paie], d: &Demande, ecrits: &mut Vec<PathBuf>) -> R<Lot> {
    use declarations::amorcage as am;
    let mut lignes = a_combler(ctx, paies, d.motif, d.forcer)?;
    if let Some(voulus) = d.salaries {
        let mut inconnus: Vec<&droit::contexte::IdSalarie> = voulus.iter().filter(|v| !lignes.iter().any(|l| &l.salarie == *v)).collect();
        if !inconnus.is_empty() {
            inconnus.sort();
            inconnus.dedup();
            return Err(erreur(
                Classe::Refuse,
                socle::mots!(
                    "Ces salariés n'ont pas de taux à demander, ou n'ont pas de contrat à déclarer dans le mois retenu : {}. Rien n'est écrit.",
                    inconnus.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", ")
                ),
            ));
        }
        lignes.retain(|l| voulus.iter().any(|v| l.salarie == *v));
    }
    let (retenus, ecartes): (Vec<Ligne>, Vec<Ligne>) = lignes.into_iter().partition(|l| l.pourquoi_pas.is_empty());
    // Aucun taux a demander : rien ne s'ecrit, et il n'y a rien a dire.
    if retenus.is_empty() && ecartes.is_empty() {
        return Ok(Lot { motif: d.motif, dossier: PathBuf::new(), fichiers: Vec::new(), lignes: Vec::new(), ecartes, recapitulatif: PathBuf::new() });
    }
    if retenus.is_empty() {
        let raisons: Vec<String> = ecartes.iter().map(|l| format!("{} ({})", l.salarie, l.pourquoi_pas)).collect();
        return Err(erreur(Classe::AmorcageImpossible, socle::mots!("Taux de PAS non demandé : {}.", raisons.join(" ; "))));
    }
    let mois = d.mois;
    // Les signalements et leur note s'ecrivent dans les sorties du mois, par leur porte (en vrac, ou dans l'archive de
    // l'exercice d'une annee close).
    let lot = documents::sorties_du_mois::SortiesDuMois::du_mois(&ctx.racine, mois)?.ecrire(|sorties| {
    let dossier = documents::PieceDuMois::Amorcage.dossier().sous(sorties);
    let ecrites = ecrire(ctx, compagnie, paies, &retenus, d.motif, &dossier, d.constitution, d.mode)?;
    let fichiers: Vec<PathBuf> = ecrites.iter().map(|(f, _)| f.clone()).collect();
    ecrits.extend(fichiers.iter().cloned());
    // Le recapitulatif : ce qu'on lit avant de deposer -- et apres, pour savoir ce qu'on attend.
    let jour = d.constitution.aaaammjj();
    let mut out: Vec<String> = vec![
        "SIGNALEMENTS D'AMORCAGE DES DONNEES VARIABLES (nature 08)".into(),
        format!("Motif {} - {}", d.motif, am::libelle_motif(d.motif).map_err(|e| e.reclasser(Classe::Illisible))?),
        format!("Constitués le {}", d.constitution.jj_mm_aaaa()),
        String::new(),
        format!("Un signalement par individu : {} fichier(s) à déposer.", retenus.len()),
        "La DGFiP répond sous cinq jours ouvrés, par un compte-rendu métier de".into(),
        "nature 94 que la relève des retours ramassera comme les autres.".into(),
        String::new(),
        "DEMANDES :".into(),
    ];
    for l in &retenus {
        let contrat = engagement::numeros::numero_dit(l.contrat.as_ref(), "contrat ", "", "sans numéro de contrat");
        out.push(format!("  {} {} {} ({})", gauche(l.salarie.as_str(), 14), gauche(&l.libelle, 22), contrat, mois));
    }
    if !ecartes.is_empty() {
        out.push(String::new());
        out.push("NON DEMANDES :".into());
        for l in &ecartes {
            out.push(format!("  {} {}", gauche(l.salarie.as_str(), 14), l.pourquoi_pas));
        }
    }
    let recap = dossier.join(format!("{}{}_{}_recapitulatif.txt", documents::SorteDePieceProduite::Amorcage.prefixe(), d.motif, jour));
    std::fs::write(&recap, format!("{}\n", out.join("\n"))).map_err(|e| socle::echec::du_disque(&recap, &e).reclasser(Classe::Disque))?;
    Ok((Lot { motif: d.motif, dossier, fichiers, lignes: retenus, ecartes, recapitulatif: recap }, ecrites))
    })?;
    let (lot, ecrites) = lot;
    noter(ctx, &ecrites)?;
    Ok(lot)
}
