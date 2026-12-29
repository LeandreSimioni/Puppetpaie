//! LES VERSIONS D'UN ENGAGEMENT, DITES EN MOTS. Chaque validation d'un engagement est une version (`etats`) ; l'ecran de
//! l'engagement modifie montre une ligne (« Modifié le 12/11, après l'envoi du contrat ») qui ouvre ses versions : par
//! version, sa date, l'etat de la carte et ce qui est parti sur elle (`routes::contrats`). Ce qui change de l'une a l'autre
//! ne se cherche que pour l'avenant (`convenu`) et le bulletin refait (`depuis`).

use crate::departs::{Depart, Departs, Envoi};
use crate::etats::{ses_departs, ARefaire, Valide};
use crate::saisie::{Carte, Champ, Valeur};
use crate::stock::{Saisie, Version};
use crate::variables::VariablesDeLaCompagnie;
use droit::contexte::Contexte;
use socle::date::{Jour, PeriodeOuverte};
use socle::mois::{Graphie, Mois};
use socle::echec::R;

/// « 14/11 » d'une borne ; rien si elle n'est pas dite.
fn borne_courte(j: Option<Jour>) -> String {
    j.map(|j| j.jj_mm()).into_iter().collect()
}

/// Deux saisies du meme engagement telles qu'elles se comparent : sans leur emploi quand l'emploi ecrit de l'une est la
/// fiche que l'autre lisait (`Saisie::emploi_comparable`).
pub(crate) fn comparables(a: &Saisie, b: &Saisie) -> (Saisie, Saisie) {
    if Saisie::emploi_comparable(a, b) {
        (a.clone(), b.clone())
    } else {
        (a.sans_l_emploi(), b.sans_l_emploi())
    }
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

/// CE QUE DIT LE CONTRAT, dans les termes d'un engagement : son objet, sa remuneration, sa nature et son emploi, sa periode
/// d'essai, la personne qu'il remplace, ses clauses particulieres et la prime d'anciennete qu'il promet. Ce que l'employeur doit ecrire au salarie (C.
/// trav. R1221-34, `code-du-travail/xml/R1221-34.xml` ; la personne remplacee, L1242-12, 1°), et ce que le modele de
/// contrat porte de plus, le spectacle et les clauses particulieres (`donnees/modeles/` :
/// `contrat.periode_essai`, `contrat.personne_remplacee`, `contrat.clauses_particulieres` compris). Son debut, sa fin
/// et ses lignes se comparent a part (`convenu`) ; son salarie et son numero sont ce qui le
/// designe : ils ne changent pas.
const TERMES_DU_CONTRAT: [Champ; 22] = [
    Champ::Spectacle, Champ::Lieu, Champ::Nature, Champ::MotifRecours, Champ::AnneeDApprentissage, Champ::DiplomePrepare,
    Champ::FinDApprentissage, Champ::FinDeProfessionnalisation, Champ::BacPro, Champ::DejaCeNiveau, Champ::QuotiteContrat, Champ::QuotiteReference,
    Champ::ModaliteTempsTravail, Champ::SalaireMensuel, Champ::GratificationHoraire, Champ::Emploi, Champ::Metier, Champ::Statut,
    Champ::PeriodeEssaiJours, Champ::PersonneRemplacee, Champ::ClausesParticulieres, Champ::PrimeAnciennete,
];

/// LES TERMES QUI CHANGENT entre la saisie sur laquelle le contrat a ete convenu (`convenue`) et une autre (`presente`),
/// jour par jour : le jour `debut` ou le contrat commence a les dire, puis chaque jour ou un terme date
/// (`TERMES_DU_CONTRAT`) ne vaut pas ce qui etait convenu. L'ancienne valeur est celle que le contrat disait ce jour-la, ou
/// celle qu'un changement plus tot du meme terme vient de poser ; un changement qui ne change rien ne se dit pas.
pub(crate) fn termes_changes(convenue: &Saisie, presente: &Saisie, debut: Jour) -> Vec<TermeChange> {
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
    for k in TERMES_DU_CONTRAT {
        let mut jours: Vec<Jour> = datees(convenue, k).into_iter().chain(datees(presente, k)).map(|(d, _)| d).filter(|d| *d > debut).chain([debut]).collect();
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

/// LES BORNES DU CONTRAT QUI CHANGENT DEPUIS LA VERSION `n` de l'engagement valide `v` jusqu'a son present (« Début :
/// 14/11 → 16/11 ») : de la saisie, le renvoi des documents partis sur la version `n` ne dit que cela ; ce que la paie
/// compte, le bulletin le compare (`documents::bulletin::lignes_changees`). Vide si `n` est le present. Une version que
/// l'engagement n'a pas, ou que sa validation n'ecrit pas entiere (son numero, sa saisie), se refuse en le disant.
pub fn depuis(ctx: &Contexte, v: &Valide, n: crate::stock::VersionDeLEngagement) -> R<Vec<String>> {
    if let Some(phrase) = v.a_revalider(ctx) {
        return Err(socle::refus!("{}", phrase));
    }
    if v.version() == Some(n) {
        return Ok(Vec::new());
    }
    let presente = v.objet().brut.valide.as_ref().and_then(|p| p.saisie.as_ref());
    match (v.version_numero(n).map(|x| x.saisie()), presente) {
        (Some(Some(passee)), Some(presente)) => bornes_changees(&passee.carte, &presente.carte),
        (None, _) => Err(socle::refus!(
            socle::du_logiciel!("Les documents de ce mois sont partis sur la version {} de cet engagement, qu'il ne garde pas."),
            n
        )),
        (Some(None), _) => Err(socle::refus!(
            socle::du_logiciel!("La version {} de cet engagement, sur laquelle ses documents sont partis, ne garde pas sa saisie."),
            n
        )),
        (Some(Some(_)), None) => Err(socle::refus!(socle::du_logiciel!("La validation de cet engagement ne garde pas sa saisie."))),
    }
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

/// La sorte d'un depart, sans son mois ni son numero : « le contrat », « un avenant », « la DPAE », « la DSN », « les
/// documents », « un signalement ». Six au plus : une liste des sortes d'un engagement tient en une phrase courte.
pub(crate) fn sorte_du_depart(d: &Depart) -> &'static str {
    match d.envoi {
        Envoi::Contrat if d.avenant.is_some() => "un avenant",
        Envoi::Contrat => "le contrat",
        Envoi::Dpae => "la DPAE",
        Envoi::Documents => "les documents",
        Envoi::Dsn => "la DSN",
        Envoi::Signalement => "un signalement",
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

/// LA LIGNE SOUS LA CARTE D'UN ENGAGEMENT VALIDE (« Modifié le 02/06, à partir de juillet 2026 »), s'il a change depuis
/// une version dont quelque chose est parti (`derniere_partie`) : `None` sans elle, ou quand la paie de `mois` est restee
/// la sienne (un contrat au mois change a partir d'un mois suivant : ce mois-ci reste tel qu'il est parti). Ses versions
/// se lisent quand on l'ouvre (`contrats::versions_du_contrat`).
pub fn ligne_des_versions(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, v: &Valide, departs: &Departs, mois: Mois) -> R<Option<String>> {
    let paie_du_mois = |x: Version| -> R<_> { Ok(crate::etats::paie_ecrite_de_la_version(&ctx.racine, v.objet(), x, mois)?.map(|p| p.paie.clone())) };
    let present = v.objet().brut.valide.as_ref().map(Version::Presente);
    let Some((a, p)) = derniere_partie(v, departs).map(Version::Passee).zip(present) else { return Ok(None) };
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
    if let Some(m) = premier_mois_change(&ctx.racine, v, departs)?.filter(|m| *m != v.objet().premier_mois()) {
        phrase.push_str(&format!(", à partir {}", socle::texte::de(&m.libelle(Graphie::Accentuee))));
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

/// LA DERNIERE VERSION PASSEE DONT QUELQUE CHOSE EST PARTI : ce que l'engagement a change se dit contre elle, jamais
/// contre une validation que personne n'a recue (l'historique, lui, les montre toutes).
fn derniere_partie<'a>(v: &'a Valide, departs: &Departs) -> Option<&'a crate::stock::VersionPassee> {
    let siens = ses_departs(v.objet(), departs);
    v.versions().iter().rev().find(|x| siens.iter().any(|d| d.version == x.version))
}

/// Le premier mois dont la paie a change depuis la derniere version partie de l'engagement valide `v`
/// (`derniere_partie`, contre son present) ; `None` si aucune ne se lit autrement, ou sans elle.
fn premier_mois_change(racine: &std::path::Path, v: &Valide, departs: &Departs) -> R<Option<Mois>> {
    let (Some(passee), Some(valide)) = (derniere_partie(v, departs), v.objet().brut.valide.as_ref()) else { return Ok(None) };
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
