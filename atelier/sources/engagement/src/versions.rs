//! LES VERSIONS D'UN ENGAGEMENT, DITES EN MOTS. Un engagement modifie apres un envoi garde la version sur laquelle l'envoi
//! est parti (`etats`) ; l'ecran de l'engagement montre alors une ligne (« Modifié le 12/11, après l'envoi du contrat »)
//! qui ouvre la frise : par version, sa date, ce qui a change depuis la precedente (« Cachets : 4 → 5 ») et ce qui est
//! parti sur elle. Un engagement jamais modifie apres un envoi n'a pas de frise.

use crate::LignePaie;
use crate::calcul::{LigneBrut, Paie};
use crate::ligne::TauxDeLigne;
use socle::grandeurs::Montant;

use crate::departs::{Depart, Departs, Envoi};
use crate::etats::{ses_departs, ARefaire, Valide};
use crate::saisie::{Carte, Champ, Groupe, Valeur};
use crate::stock::{Saisie, Version};
use crate::variables::VariablesDeLaCompagnie;
use droit::catalogue::Unite;
use droit::contexte::Contexte;
use socle::date::{Jour, PeriodeOuverte};
use socle::mois::{Graphie, Mois};
use socle::echec::R;
use socle::texte::euros;


/// Ce qui change dans les jours d'une ligne, et seulement cela : « Jours : + 16/11 », « Jours : − 14/11 »,
/// « Jours : + 16/11 · − 14/11 ». `None` si la ligne a les memes jours.
fn jours_changes(x: &LignePaie, y: &LignePaie) -> Option<String> {
    let js = |l: &LignePaie| {
        let mut j: Vec<Jour> = l.dates().iter().map(|d| d.jour()).collect();
        j.sort();
        j.dedup();
        j
    };
    let (a, b) = (js(x), js(y));
    let dire = |signe: &str, xs: Vec<&Jour>| (!xs.is_empty()).then(|| format!("{} {}", signe, xs.iter().map(|d| d.jj_mm()).collect::<Vec<_>>().join(", ")));
    let parts: Vec<String> = [dire("+", b.iter().filter(|d| !a.contains(d)).collect()), dire("−", a.iter().filter(|d| !b.contains(d)).collect())]
        .into_iter()
        .flatten()
        .collect();
    (!parts.is_empty()).then(|| format!("Jours : {}", parts.join(" · ")))
}

/// « 14/11 » d'une borne ; rien si elle n'est pas dite.
fn borne_courte(j: Option<Jour>) -> String {
    j.map(|j| j.jj_mm()).into_iter().collect()
}

/// Le libelle d'une rubrique au catalogue, et son unite.
fn libelle(ctx: &Contexte, code: &droit::catalogue::CodeDeRubrique) -> R<(String, Unite)> {
    let r = ctx.lu.catalogues()?.rubrique(code, &ctx.lue_au)?;
    Ok((r.libelle, r.unite))
}

/// « Cachets », « Heures de travail », « Services de répétition » : le premier mot du libelle au pluriel.
fn au_pluriel(libelle: &str) -> String {
    let (premier, reste) = match libelle.split_once(' ') {
        Some(p_r) => p_r,
        None => (libelle, ""),
    };
    let pluriel = if premier.ends_with(['s', 'x', 'z']) { premier.to_string() } else { format!("{}s", premier) };
    if reste.is_empty() { pluriel } else { format!("{} {}", pluriel, reste) }
}

/// Ce que dit le taux d'une rubrique : « Salaire du cachet », « Salaire de l'heure » ; le libelle pour un forfait.
fn nom_du_taux(libelle: &str, unite: Unite) -> String {
    match unite {
        Unite::Cachet => "Salaire du cachet".into(),
        Unite::Heure => "Salaire de l'heure".into(),
        Unite::Jour => "Salaire de la journée".into(),
        Unite::Semaine => "Salaire de la semaine".into(),
        Unite::Service => "Salaire du service".into(),
        Unite::Mois | Unite::Forfait | Unite::Pourcentage => format!("{}, montant", libelle),
    }
}

/// Les clauses de l'engagement hors lignes et bornes : leur nom a l'ecran.
const CLAUSES: [(Champ, &str); 15] = [
    (Champ::Salarie, "Salarié"),
    (Champ::Spectacle, "Spectacle"),
    (Champ::Lieu, "Lieu"),
    (Champ::Etablissement, "Établissement"),
    (Champ::Nature, "Nature du contrat"),
    (Champ::MotifRecours, "Motif de recours"),
    (Champ::SalaireMensuel, "Salaire mensuel"),
    (Champ::QuotiteContrat, "Quotité du contrat"),
    (Champ::ModaliteTempsTravail, "Temps de travail"),
    (Champ::Metier, "Métier"),
    (Champ::Emploi, "Emploi"),
    (Champ::Numero, "Numéro du contrat"),
    (Champ::PeriodeEssaiJours, "Période d'essai (jours)"),
    (Champ::PersonneRemplacee, "Personne remplacée"),
    (Champ::ClausesParticulieres, "Clauses particulières"),
];

/// Une valeur en mots : en euros (`euros`), un nombre a la virgule, un oui-non, un texte ; « — » sans valeur.
fn en_mots(v: Option<&Valeur>, en_euros: bool) -> String {
    match v {
        None => "—".into(),
        Some(Valeur::Oui(b)) => if *b { "oui" } else { "non" }.into(),
        Some(Valeur::Coefficient(c)) => socle::texte::virgule(*c),
        Some(Valeur::Heures(h)) => socle::texte::virgule(*h),
        Some(Valeur::Montant(m)) => euros(*m),
        Some(Valeur::MontantUnitaire(m)) if en_euros => euros(*m),
        Some(Valeur::MontantUnitaire(m)) => socle::texte::virgule(*m),
        Some(Valeur::Jours(j)) => socle::texte::virgule(*j),
        Some(Valeur::Duree(d)) => d.jours_a_ecrire().to_string(),
        Some(Valeur::Texte(t)) => t.clone(),
        Some(Valeur::Nature(n)) => n.to_string(),
    }
}

/// La quantite d'une ligne de paie (`unite` : celle de sa rubrique), ou la base d'une ligne en pourcentage, en mots, a
/// la virgule et sans son unite (« 151,67 ») ; « — » quand elle n'est pas dite.
fn quantite_en_mots(l: &LignePaie, unite: droit::catalogue::Unite) -> String {
    use socle::texte::virgule;
    match (l.quantite(unite), l.base(unite)) {
        (Some(q), _) => q.dit(),
        (None, Some(b)) => virgule(b),
        (None, None) => "—".into(),
    }
}

/// Le taux d'une ligne de paie, en mots (`TauxDeLigne::dit` : « 120,00 € », « 10,00 % ») ; « — » quand il n'est pas dit.
fn taux_en_mots(t: Option<TauxDeLigne>) -> String {
    match t {
        None => "—".into(),
        Some(t) => t.dit(),
    }
}

/// Une version, ou un mois d'une version, que l'autre n'a pas (avant la premiere, un mois de plus) ne dit rien : `rien`.
fn ou_rien<'a, T>(x: Option<&'a T>, rien: &'a T) -> &'a T {
    match x {
        Some(x) => x,
        None => rien,
    }
}

/// CE QUI A CHANGE d'une saisie a l'autre, en mots, dans l'ordre ou l'on lit un engagement : les bornes, chaque ligne
/// (son nombre, son taux, ses jours, son lieu), puis les autres clauses ; chaque terme qui change a une date (« À partir
/// du 01/09 : Salaire mensuel : … → … ») ; et les faits de chaque mois suivant d'un contrat qui deborde.
pub fn changements(ctx: &Contexte, avant: Option<&Saisie>, apres: Option<&Saisie>) -> R<Vec<String>> {
    let vide = Saisie::default();
    let (a, b) = (ou_rien(avant, &vide), ou_rien(apres, &vide));
    let mut out = changements_du_mois(ctx, &a.carte, &b.carte)?;
    // Les termes au `jour` : ceux du premier mois, et chaque avenant venu jusqu'a lui.
    let au = |s: &Saisie, jour: &Jour| {
        let mut c = s.carte.du_groupe(&[Groupe::Terme]);
        for x in s.avenants.iter().filter(|x| x.depuis <= *jour) {
            c.recouvrir(&x.termes);
            for k in &x.retires {
                c.ote(*k);
            }
        }
        c
    };
    let mut jours: Vec<Jour> = a.avenants.iter().chain(&b.avenants).map(|x| x.depuis).collect();
    jours.sort();
    jours.dedup();
    for jour in jours {
        // Les termes que l'un ou l'autre change ce jour-la, tels qu'ils sont ce jour-la.
        let termes: Vec<Champ> = a
            .avenants
            .iter()
            .chain(&b.avenants)
            .filter(|x| x.depuis == jour)
            .flat_map(|x| Champ::des(&[Groupe::Terme]).filter(|k| x.termes.dit(*k)).chain(x.retires.iter().copied()).collect::<Vec<_>>())
            .collect();
        let tels = |s: &Saisie| {
            let (tous, mut c) = (au(s, &jour), Carte::default());
            for k in &termes {
                c.prendre(&tous, *k);
            }
            c
        };
        for c in changements_du_mois(ctx, &tels(a), &tels(b))? {
            out.push(format!("À partir du {} : {}", jour.jj_mm(), c));
        }
    }
    let mut mois: Vec<&socle::mois::Mois> = a.faits.keys().chain(b.faits.keys()).collect();
    mois.sort();
    mois.dedup();
    let rien = Carte::default();
    for m in mois {
        for c in changements_du_mois(ctx, ou_rien(a.faits.get(m), &rien), ou_rien(b.faits.get(m), &rien))? {
            out.push(format!("En {} : {}", m.libelle(Graphie::Accentuee), c));
        }
    }
    Ok(out)
}

/// Un terme du contrat qui change a un jour : sa valeur convenue jusque-la (`avant`) et la nouvelle (`apres`) ; `None` :
/// le terme n'est pas dit.
#[derive(Debug, Clone, PartialEq)]
pub struct TermeChange {
    pub terme: Champ,
    pub jour: Jour,
    pub avant: Option<Valeur>,
    pub apres: Option<Valeur>,
}

/// LES TERMES QUI CHANGENT entre la saisie sur laquelle le contrat a ete convenu (`convenue`) et celle d'aujourd'hui
/// (`presente`), jour par jour : chaque jour ou un terme du contrat (`etats::CLAUSES` qu'un avenant peut dater) ne
/// vaut pas ce qui etait convenu. L'ancienne valeur est celle que le contrat disait ce jour-la, ou celle qu'un changement
/// plus tot du meme terme vient de poser ; un changement qui ne change rien ne se dit pas.
pub fn termes_changes(convenue: &Saisie, presente: &Saisie) -> Vec<TermeChange> {
    // Les jours ou un avenant de `s` change le terme `k`, et la valeur qu'il lui donne.
    let datees = |s: &Saisie, k: Champ| -> Vec<(Jour, Option<Valeur>)> {
        s.avenants.iter().filter(|x| x.termes.dit(k) || x.retires.contains(&k)).map(|x| (x.depuis, x.termes.valeur_du(k))).collect()
    };
    let au = |s: &Saisie, k: Champ, jour: &Jour| -> Option<Valeur> {
        match datees(s, k).into_iter().filter(|(d, _)| d <= jour).last() {
            Some((_, v)) => v,
            None => s.carte.valeur_du(k),
        }
    };
    let pareil = |a: &Option<Valeur>, b: &Option<Valeur>| socle::ecriture::canonique(a) == socle::ecriture::canonique(b);
    let mut out = Vec::new();
    for k in crate::etats::CLAUSES.iter().copied().filter(|k| k.groupe() == Groupe::Terme) {
        let mut jours: Vec<Jour> = datees(convenue, k).into_iter().chain(datees(presente, k)).map(|(d, _)| d).collect();
        jours.sort();
        jours.dedup();
        let mut dernier: Option<(Jour, Option<Valeur>)> = None;
        for j in jours {
            let (c, p) = (au(convenue, k, &j), au(presente, k, &j));
            let avant = match &dernier {
                Some((dj, v)) if pareil(&au(convenue, k, dj), &c) => v.clone(),
                _ => c,
            };
            if pareil(&avant, &p) {
                continue;
            }
            out.push(TermeChange { terme: k, jour: j, avant, apres: p.clone() });
            dernier = Some((j, p));
        }
    }
    out.sort_by_key(|t| t.jour);
    out
}

/// UNE LIGNE DE LA PAIE DONT LE MONTANT CHANGE d'une version de l'engagement a l'autre, son libelle tel que le bulletin
/// l'imprime : une ligne de remuneration (`calcul::LigneBrut`), ou le net a payer. Ce que la paie compte, et rien de
/// ce qui est ecrit dans les cases de la saisie.
#[derive(Debug, Clone, PartialEq)]
pub enum LigneChangee {
    /// Elle est dans les deux paies, a deux montants.
    Change { libelle: String, avant: Montant, apres: Montant },
    /// Elle n'est que dans la paie presente.
    Ajoutee { libelle: String, montant: Montant },
    /// Elle n'est que dans la paie partie.
    Retiree { libelle: String, montant: Montant },
}

impl LigneChangee {
    /// « Cachet de représentation : 420,00 € → 450,00 € », « Repas : ajouté (35,70 €) », « Nuitée : retiré (70,28 €) ».
    pub fn dit(&self) -> String {
        match self {
            LigneChangee::Change { libelle, avant, apres } => format!("{} : {} → {}", libelle, euros(*avant), euros(*apres)),
            LigneChangee::Ajoutee { libelle, montant } => format!("{} : ajouté ({})", libelle, euros(*montant)),
            LigneChangee::Retiree { libelle, montant } => format!("{} : retiré ({})", libelle, euros(*montant)),
        }
    }
}

/// LES LIGNES DONT LE MONTANT CHANGE de la paie partie (`avant`) a la paie presente (`apres`) d'un meme mois : chaque
/// ligne de remuneration, rapprochee par sa rubrique dans l'ordre (la deuxieme ligne de cachets de l'une va avec la
/// deuxieme de l'autre), puis le net a payer apres impot, tel que le bulletin l'imprime (« MONTANT NET À PAYER »), quand
/// les deux paies en ont un. Une paie absente (`None`) n'a aucune ligne.
fn lignes_changees(avant: Option<&Paie>, apres: Option<&Paie>) -> Vec<LigneChangee> {
    fn rem(p: Option<&Paie>) -> Vec<&LigneBrut> {
        p.into_iter().flat_map(|p| p.remuneration.iter()).collect()
    }
    let (la, lb) = (rem(avant), rem(apres));
    let mut codes: Vec<&droit::catalogue::CodeDeRubrique> = Vec::new();
    for l in la.iter().chain(lb.iter()) {
        if !codes.contains(&&l.code) {
            codes.push(&l.code);
        }
    }
    let mut out = Vec::new();
    for c in codes {
        let xs: Vec<&&LigneBrut> = la.iter().filter(|l| &l.code == c).collect();
        let ys: Vec<&&LigneBrut> = lb.iter().filter(|l| &l.code == c).collect();
        for k in 0..xs.len().max(ys.len()) {
            match (xs.get(k), ys.get(k)) {
                (Some(x), Some(y)) if x.montant != y.montant => out.push(LigneChangee::Change { libelle: y.libelle.clone(), avant: x.montant, apres: y.montant }),
                (Some(x), None) => out.push(LigneChangee::Retiree { libelle: x.libelle.clone(), montant: x.montant }),
                (None, Some(y)) => out.push(LigneChangee::Ajoutee { libelle: y.libelle.clone(), montant: y.montant }),
                _ => {}
            }
        }
    }
    // Le net a payer apres impot (`documents::bulletin`, « MONTANT NET À PAYER (en Euros) ») : le net avant impot, rappels
    // compris, moins l'impot retenu ; une paie sans prelevement ecrit n'en a pas.
    let net = |p: Option<&Paie>| p.and_then(|p| p.pas.as_ref().map(|v| (p.net_a_payer_verse() - v.impot_retenu()).au_centime()));
    if let (Some(a), Some(b)) = (net(avant), net(apres)) {
        if a != b {
            out.push(LigneChangee::Change { libelle: "Net à payer".into(), avant: a, apres: b });
        }
    }
    out
}

/// CE QUI A CHANGE DEPUIS LA VERSION `n` de l'engagement valide `v` jusqu'a son present, pour la paie de `mois`, en
/// mots : ce que dit le renvoi des documents partis sur la version `n`. Les bornes du contrat quand elles changent, puis
/// ce que la paie compte (`lignes_changees`) : la paie que la version `n` a ecrite contre la paie presente. Ce qui est
/// ecrit dans une case sans changer un montant ne se dit pas. Vide si `n` est le present ; une version que l'engagement
/// n'a pas se refuse.
pub fn depuis(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, v: &Valide, n: crate::stock::VersionDeLEngagement, mois: Mois) -> R<Vec<String>> {
    let (passee, present, presente) = match (v.version_numero(n), &v.objet().brut.valide, v.version()) {
        (Some(_), Some(_), Some(p)) if p == n => return Ok(Vec::new()),
        (Some(passee), Some(present), Some(p)) => (passee, present, p),
        (None, _, _) | (Some(_), None, _) | (Some(_), Some(_), None) => {
            return Err(socle::refus!(
                "Un document parti nomme la version {} d'un engagement validé qui ne l'a pas : le signaler au développeur.",
                n
            ))
        }
    };
    let vide = Saisie::default();
    let mut out = bornes_changees(&ou_rien(passee.saisie(), &vide).carte, &ou_rien(present.saisie.as_ref(), &vide).carte)?;
    let paie = |x| crate::etats::paie_de_la_version_n(ctx, compagnie, v.objet(), x, mois);
    let (avant, apres) = (paie(n)?, paie(presente)?);
    out.extend(lignes_changees(avant.as_ref(), apres.as_ref()).iter().map(LigneChangee::dit));
    Ok(out)
}

/// Les bornes du contrat qui changent d'une carte a l'autre : « Début : 14/11 → 16/11 », « Fin : … ».
fn bornes_changees(a: &Carte, b: &Carte) -> R<Vec<String>> {
    let mut out = Vec::new();
    let (ca, cb) = (a.contrat()?, b.contrat()?);
    let (debut, fin) = (|c: Option<PeriodeOuverte>| c.map(|c| c.debut()), |c: Option<PeriodeOuverte>| c.and_then(|c| c.fin()));
    if debut(ca) != debut(cb) {
        out.push(format!("Début : {} → {}", borne_courte(debut(ca)), borne_courte(debut(cb))));
    }
    if fin(ca) != fin(cb) {
        out.push(format!("Fin : {} → {}", borne_courte(fin(ca)), borne_courte(fin(cb))));
    }
    Ok(out)
}

fn changements_du_mois(ctx: &Contexte, a: &Carte, b: &Carte) -> R<Vec<String>> {
    let mut out = bornes_changees(a, b)?;
    let (la, lb) = (a.lignes(), b.lignes());
    let code = |l: &LignePaie| l.rubrique().clone();
    // Les lignes se rapprochent par leur rubrique, dans l'ordre : la deuxieme ligne de cachets de l'une va avec la
    // deuxieme de l'autre.
    let mut vues: Vec<droit::catalogue::CodeDeRubrique> = Vec::new();
    for l in la.iter().chain(lb.iter()) {
        if !vues.contains(&code(l)) {
            vues.push(code(l));
        }
    }
    for c in vues {
        let (lib, unite) = libelle(ctx, &c)?;
        let xs: Vec<&LignePaie> = la.iter().filter(|l| code(l) == c).collect();
        let ys: Vec<&LignePaie> = lb.iter().filter(|l| code(l) == c).collect();
        for k in 0..xs.len().max(ys.len()) {
            match (xs.get(k), ys.get(k)) {
                (Some(_), None) => out.push(format!("{} : retiré", lib)),
                (None, Some(y)) => out.push(format!("{} : ajouté ({})", lib, quantite_en_mots(y, unite))),
                (Some(x), Some(y)) => {
                    if (x.quantite(unite), x.base(unite)) != (y.quantite(unite), y.base(unite)) {
                        out.push(format!("{} : {} → {}", au_pluriel(&lib), quantite_en_mots(x, unite), quantite_en_mots(y, unite)));
                    }
                    let (tx, ty) = (taux_en_mots(x.taux()), taux_en_mots(y.taux()));
                    if tx != ty {
                        out.push(format!("{} : {} → {}", nom_du_taux(&lib, unite), tx, ty));
                    }
                    if let Some(j) = jours_changes(x, y) {
                        out.push(j);
                    }
                    let lieu = |l: &LignePaie| en_mots(l.lieu().map(|t| Valeur::Texte(t.to_string())).as_ref(), false);
                    let (lx, ly) = (lieu(x), lieu(y));
                    if lx != ly {
                        out.push(format!("Lieu : {} → {}", lx, ly));
                    }
                    // Ce que chaque jour inscrit au contrat, jour par jour : son lieu (`ligne::DateDeLigne::lieu`), que l'avenant
                    // reprend, et son detail (`ligne::DateDeLigne::detail`).
                    let par_jour: [(&str, fn(&crate::ligne::DateDeLigne) -> Option<String>); 2] = [("Lieu", crate::ligne::DateDeLigne::lieu), ("Détail", crate::ligne::DateDeLigne::detail)];
                    for (nom, de_la_date) in par_jour {
                        let jour_a_jour = |l: &LignePaie| -> std::collections::BTreeMap<socle::date::Jour, String> { l.dates().iter().filter_map(|d| de_la_date(d).map(|t| (d.jour(), t))).collect() };
                        let (dx, dy) = (jour_a_jour(x), jour_a_jour(y));
                        let jours: std::collections::BTreeSet<&socle::date::Jour> = dx.keys().chain(dy.keys()).collect();
                        for j in jours {
                            let dit = |t: Option<&String>| en_mots(t.map(|t| Valeur::Texte(t.clone())).as_ref(), false);
                            let (a, b) = (dit(dx.get(j)), dit(dy.get(j)));
                            if a != b {
                                out.push(format!("{} du {} : {} → {}", nom, j.jj_mm_aaaa(), a, b));
                            }
                        }
                    }
                }
                (None, None) => {}
            }
        }
    }
    for (cle, nom) in CLAUSES {
        let en_euros = cle == Champ::SalaireMensuel;
        let (x, y) = (en_mots(a.valeur_du(cle).as_ref(), en_euros), en_mots(b.valeur_du(cle).as_ref(), en_euros));
        if x != y {
            out.push(format!("{} : {} → {}", nom, x, y));
        }
    }
    Ok(out)
}

/// Un depart en mots, sans sa date : « le contrat », « l'avenant n° 1 », « la DPAE », « les documents de novembre 2026 ».
/// Une DSN se nomme par le mois de la DSN qui est partie : la correction d'un mois passe portee par la DSN d'un mois
/// suivant (`Depart::par`) est « la DSN de décembre 2026 (correction de novembre 2026) ».
pub(crate) fn quoi_du_depart(d: &Depart) -> String {
    match (d.envoi, d.mois) {
        (Envoi::Contrat, _) => match &d.avenant {
            Some(a) => format!("l'avenant n° {}", a),
            None => "le contrat".to_string(),
        },
        (Envoi::Dpae, _) => "la DPAE".to_string(),
        (Envoi::Documents, Some(m)) => format!("les documents {}", de(&m.libelle(Graphie::Accentuee))),
        (Envoi::Dsn, Some(m)) => match d.par {
            Some(p) => format!("la DSN {} (correction {})", de(&p.libelle(Graphie::Accentuee)), de(&m.libelle(Graphie::Accentuee))),
            None => format!("la DSN {}", de(&m.libelle(Graphie::Accentuee))),
        },
        (Envoi::Signalement, _) => "un signalement".to_string(),
        (_, None) => "un envoi".to_string(),
    }
}

/// « du contrat », « de la DPAE », « des documents de novembre 2026 », « d'un signalement », « de l'avenant n° 1 » :
/// le complement d'« après l'envoi », élidé devant une voyelle.
fn complement(quoi: &str) -> String {
    if let Some(r) = quoi.strip_prefix("le ") {
        format!("du {}", r)
    } else if let Some(r) = quoi.strip_prefix("les ") {
        format!("des {}", r)
    } else {
        de(quoi)
    }
}

/// « le contrat, la DPAE et les documents de novembre 2026 ».
fn enumerer(xs: &[String]) -> String {
    match xs {
        [] => String::new(),
        [x] => x.clone(),
        [debut @ .., dernier] => format!("{} et {}", debut.join(", "), dernier),
    }
}

/// CE QUI EST PARTI SUR LA VERSION `n` de l'engagement valide `v`, hors des papiers a signer (le contrat, un avenant :
/// `contrats::versions_du_contrat` les montre avec leurs gestes), en mots et a son jour (« la DSN de juin 2026, le 01/07 »),
/// sans doublon.
pub fn partis_sur_la_version(v: &Valide, departs: &Departs, n: Option<crate::stock::VersionDeLEngagement>) -> Vec<String> {
    let mut partis: Vec<String> = ses_departs(v.objet(), departs)
        .iter()
        .filter(|d| d.envoi != Envoi::Contrat && Some(d.version) == n)
        .map(|d| format!("{}, le {}", quoi_du_depart(d), d.le.jour().jj_mm()))
        .collect();
    partis.dedup();
    partis
}

/// LA LIGNE SOUS LA CARTE D'UN ENGAGEMENT VALIDE (« Modifié le 02/06, à partir de juillet 2026 »), s'il a ete modifie
/// apres un envoi : `None` sans version passee, ou quand la paie de `mois` est restee celle de la version d'avant (un
/// contrat au mois change a partir d'un mois suivant : ce mois-ci reste tel qu'il est parti). Ses versions se lisent
/// quand on l'ouvre (`contrats::versions_du_contrat`).
pub fn ligne_des_versions(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, v: &Valide, departs: &Departs, mois: Mois) -> R<Option<String>> {
    let passees = v.versions();
    let paie_du_mois = |x: Version| -> R<_> { Ok(crate::etats::paie_ecrite_de_la_version(&ctx.racine, v.objet(), x, mois)?.map(|p| p.paie.clone())) };
    let present = v.objet().brut.valide.as_ref().map(Version::Presente);
    let Some((a, p)) = passees.last().map(Version::Passee).zip(present) else { return Ok(None) };
    let avant = paie_du_mois(a)?;
    if avant.is_some() && avant == paie_du_mois(p)? {
        return Ok(None);
    }
    Ok(Some(phrase_de_la_frise(ctx, compagnie, v, departs, ses_departs(v.objet(), departs))?))
}

/// LA LIGNE SOUS LA CARTE : quand l'engagement a change, a partir de quel mois si ce n'est pas son premier, et ce qui
/// etait parti que le changement touche (`etats::a_refaire`), groupe par sorte, les mois qui se suivent en une etendue :
/// « Modifié le 20/01, à partir de septembre 2025, après l'envoi du contrat, des documents et des DSN de septembre à
/// décembre 2025 ». Le detail, envoi par envoi, est dans la frise.
fn phrase_de_la_frise(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, v: &Valide, departs: &Departs, siens: &[Depart]) -> R<String> {
    let mut phrase = format!("Modifié le {}", v.le().jour_de_paris().jj_mm());
    if let Some(m) = premier_mois_change(&ctx.racine, v)?.filter(|m| *m != v.objet().premier_mois()) {
        phrase.push_str(&format!(", à partir de {}", m.libelle(Graphie::Accentuee)));
    }
    let (mut contrat, mut dpae) = (false, false);
    let (mut documents, mut dsn) = (std::collections::BTreeSet::new(), std::collections::BTreeSet::new());
    for a in crate::etats::a_refaire(ctx, compagnie, v, departs)? {
        match a {
            ARefaire::Contrat { .. } | ARefaire::Avenant { .. } => contrat = true,
            ARefaire::Dpae { .. } => dpae = true,
            ARefaire::Bulletin { mois, .. } => {
                documents.insert(mois);
            }
            ARefaire::Dsn { mois, .. } => {
                dsn.insert(mois);
            }
        }
    }
    let mut quoi = Vec::new();
    // Le contrat, ou son dernier avenant : celui que le changement rend faux.
    if let Some(d) = siens.iter().filter(|d| contrat && d.envoi == Envoi::Contrat).last() {
        quoi.push(complement(&quoi_du_depart(d)));
    }
    if dpae {
        quoi.push(complement("la DPAE"));
    }
    if !documents.is_empty() && documents == dsn {
        quoi.push("des documents".to_string());
        quoi.push(format!("des DSN {}", de_mois(&documents)));
    } else {
        if !documents.is_empty() {
            quoi.push(format!("des documents {}", de_mois(&documents)));
        }
        if !dsn.is_empty() {
            quoi.push(format!("des DSN {}", de_mois(&dsn)));
        }
    }
    if !quoi.is_empty() {
        phrase.push_str(&format!(", après l'envoi {}", enumerer(&quoi)));
    }
    Ok(phrase)
}

/// Le premier mois dont la paie a change au dernier changement de l'engagement valide `v` (sa derniere version passee
/// contre son present) ; `None` si aucune ne se lit autrement, ou sans version passee.
fn premier_mois_change(racine: &std::path::Path, v: &Valide) -> R<Option<Mois>> {
    let (Some(passee), Some(valide)) = (v.versions().last(), v.objet().brut.valide.as_ref()) else { return Ok(None) };
    let (avant, present) = (Version::Passee(passee), Version::Presente(valide));
    let paie = |x: Version, m: Mois| -> R<_> { Ok(crate::etats::paie_ecrite_de_la_version(racine, v.objet(), x, m)?.map(|p| p.paie.clone())) };
    for m in crate::paies::mois_ecrits(racine, v.objet())? {
        if paie(avant, m)? != paie(present, m)? {
            return Ok(Some(m));
        }
    }
    Ok(None)
}

/// « de septembre à décembre 2025 », « d'avril 2025 et de juin 2025 », « de novembre 2025 à février 2026 » : des mois
/// `AAAA-MM`, ceux qui se suivent en une etendue.
fn de_mois(mois: &std::collections::BTreeSet<Mois>) -> String {
    let mut etendues: Vec<(Mois, Mois)> = Vec::new();
    for m in mois {
        match etendues.last_mut() {
            Some((_, fin)) if fin.suivant() == *m => *fin = *m,
            _ => etendues.push((*m, *m)),
        }
    }
    let dites: Vec<String> = etendues
        .iter()
        .map(|(a, b)| {
            let (la, lb) = (a.libelle(Graphie::Accentuee), b.libelle(Graphie::Accentuee));
            let texte = if a == b {
                la
            } else if a.annee() == b.annee() {
                format!("{} à {}", a.nom(Graphie::Accentuee), lb)
            } else {
                format!("{} à {}", la, lb)
            };
            de(&texte)
        })
        .collect();
    enumerer(&dites)
}

/// « de mars 2025 », « d'avril 2025 » : la preposition, elidee devant une voyelle.
fn de(texte: &str) -> String {
    if texte.starts_with(['a', 'e', 'i', 'o', 'u', 'é', 'h']) {
        format!("d'{}", texte)
    } else {
        format!("de {}", texte)
    }
}
