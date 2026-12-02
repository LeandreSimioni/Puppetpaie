//! LES RUBRIQUES QU'UNE CARTE PROPOSE (Leandre, 02/12/2026 : « Toutes les rubriques accessibles, ça doit être la règle.
//! Juste pas dans celle avant la barre », « Les plus cités pour le métier / catégorie / loi, et qui correspond au
//! métier », « on garantit que ce qui y est est ce qui est cité », « En dessous de la ligne tout alphabétique. Si une
//! compagnie utilise un jour une [rubrique] elle monte sous la barre par nombre d'occurrences dans les paies ») : une
//! seule barre.
//!
//! Au-dessus, rien que ce qui est cite pour le salarie : par la convention, celles que son releve prevoit pour le metier
//! de la carte, etage par etage (le metier, sa categorie, tout le personnel : `minima::rubriques_prevues`) ; par la loi,
//! sur une carte au mois, celles qui s'y saisissent (`se_saisit_au_mois`). La rubrique d'une ligne neuve en tete quand
//! elle y est, puis cet ordre. Une carte sans metier, ou dont la convention ne prevoit rien pour le metier, n'a rien
//! au-dessus : pas de barre. En dessous, toutes les autres qui se saisissent : d'abord celles que la compagnie a
//! employees dans ses paies, de la plus employee a la moins employee (`lignes_par_rubrique`), puis les autres, chaque
//! groupe par ordre alphabetique de son libelle.
//!
//! Les faits qui decident de celles que ce genre de carte emploie sont ceux que le calcul lit : la nature du contrat (la
//! forme de paie : un contrat d'usage paie son activite, une carte au mois ne porte que ses frais, `se_saisit_au_mois` ;
//! `Rubrique::reservee_a`), le statut que son metier lui donne (le service et le cachet, unites des seuls artistes :
//! `Rubrique::reservee_au_statut`, que `unites_du_statut` refuse sinon), et, pour la prime d'anciennete, la convention et
//! l'annexe de la compagnie et le metier de la carte (`droit::clauses::prime_anciennete_possible`, les conditions de
//! `droit::clauses::prime_anciennete`). Une rubrique que la convention prevoit mais que le calcul ne paie pas a ce genre
//! de carte ne concerne pas le salarie sur elle : elle reste sous la barre. L'abonnement de transport d'un intermittent
//! passe sous la barre (Leandre, 01/12/2026 : ses transports se defraient au reel). Ce que la carte ne dit pas encore ne
//! retire rien. Une rubrique sous la barre que le calcul ne paie pas a ce genre de carte se refuse a son calcul, en
//! disant quoi faire, pour sa carte seule. La rubrique d'une ligne neuve est la premiere de salaire de celles que la
//! carte emploie, sur une carte au mois son premier frais, celles que la convention prevoit pour le metier en tete.

use std::collections::BTreeMap;

use droit::catalogue::{catalogue, CodeDeRubrique, Rubrique};
use droit::clauses;
use droit::contexte::Contexte;
use droit::fiche::Lue as _;
use socle::date::Jour;
use socle::echec::R;

use crate::saisie::Carte;

/// Ce que la carte d'un engagement propose : les codes de ses rubriques, dans leur ordre, celles qui sont citees pour le
/// salarie d'abord (`au_dessus` : combien elles sont ; la barre les separe des autres, aucune barre quand il n'y en a
/// pas), et celle d'une ligne neuve.
#[derive(Debug, Clone, serde::Serialize)]
pub struct Proposees {
    pub rubriques: Vec<CodeDeRubrique>,
    pub au_dessus: usize,
    pub par_defaut: Option<CodeDeRubrique>,
}

/// COMBIEN DE LIGNES DES PAIES DE LA COMPAGNIE PORTENT CHAQUE RUBRIQUE : celles de ses paies ecrites
/// (`paies::compter_les_lignes`), puis celles des paies que ses pieces importees disent, chaque ligne rattachee a une
/// rubrique (`importe::LigneImprimee::rubrique`). Une rubrique qu'aucune ligne ne porte n'y est pas. Il se lit une fois
/// par geste, pour toutes les cartes qu'il rend (`proposees`).
pub fn lignes_par_rubrique(racine: &std::path::Path) -> R<RubriquesDesPaies> {
    let mut compte = BTreeMap::new();
    crate::paies::compter_les_lignes(racine, &mut compte)?;
    for i in crate::importe::tous(racine)? {
        for l in i.paies().values().flat_map(|p| &p.lignes) {
            if let Some(code) = &l.rubrique {
                *compte.entry(code.clone()).or_insert(0) += 1;
            }
        }
    }
    Ok(RubriquesDesPaies(compte))
}

/// LES RUBRIQUES QUE LA COMPAGNIE EMPLOIE DANS SES PAIES, et combien de lignes de paie portent chacune
/// (`lignes_par_rubrique`) : sous la barre, elles viennent d'abord, de la plus employee a la moins employee.
#[derive(Debug, Clone, Default)]
pub struct RubriquesDesPaies(BTreeMap<CodeDeRubrique, usize>);

impl RubriquesDesPaies {
    /// Combien de lignes de paie portent `code` ; aucune : `None`.
    pub fn lignes(&self, code: &CodeDeRubrique) -> Option<usize> {
        self.0.get(code).copied()
    }
}

/// Les rubriques que ce genre de carte emploie, celles que la convention prevoit pour le metier en tete, etage par
/// etage, puis les autres dans l'ordre du catalogue ; et la rubrique d'une ligne neuve.
struct Employees<'c> {
    saisissables: Vec<&'c Rubrique>,
    employees: Vec<&'c Rubrique>,
    prevues: Vec<CodeDeRubrique>,
    par_defaut: Option<&'c Rubrique>,
}

/// Ce que la nature (`mensuelle` : payee au mois ; `None` : pas encore dite), le statut et le metier de la paie
/// (`droit::emplois::metier_paye` ; `None` : pas encore dits) d'un engagement emploient, au catalogue `cat` de la
/// compagnie a `jour`.
fn employees<'c>(ctx: &Contexte, cat: &'c [Rubrique], mensuelle: Option<bool>, statut: Option<droit::fiche::Statut>, metier: Option<&droit::emplois::Metier>, jour: &Jour) -> R<Employees<'c>> {
    let ent = &ctx.entreprise;
    let prime = clauses::prime_anciennete_possible(ent.idcc.dite(), ent.annexe_convention.dite().copied(), metier, statut)?;
    // Une rubrique de la piece d'un salarie au mois ne se saisit pas : son calcul la compose (`rubrique_a_saisir`).
    // Une rubrique sortie des choix (`Rubrique::hors_des_choix`) ne se propose plus : une ligne qui la porte la garde.
    let se_saisit = |r: &&Rubrique| !r.saisie.is_empty() && !r.hors_des_choix && r.piece.is_none();
    let emploie = |r: &Rubrique| {
        let forme = mensuelle.is_none_or(|m| if m { crate::se_saisit_au_mois(&r.code) } else { r.reservee_a() != Some(droit::natures::Paie::Mensuelle) && r.code != crate::ABONNEMENT_TRANSPORT });
        forme && statut.is_none_or(|s| r.reservee_au_statut().is_none_or(|v| v == s)) && (prime || r.code != clauses::RUBRIQUE_PRIME_ANCIENNETE)
    };
    let saisissables: Vec<&Rubrique> = cat.iter().filter(se_saisit).collect();
    let prevues = match metier {
        Some(m) => crate::minima::rubriques_prevues(ctx, &m.code, *jour)?,
        None => Vec::new(),
    };
    let mut employees: Vec<&Rubrique> = saisissables.iter().copied().filter(|r| emploie(r)).collect();
    // Celles que le releve ne prevoit pas (`None`) apres les autres.
    employees.sort_by_key(|r| {
        let rang = prevues.iter().position(|c| *c == r.code);
        (rang.is_none(), rang)
    });
    let par_defaut = match mensuelle {
        Some(true) => employees.first().copied(),
        _ => employees.iter().copied().find(|r| r.nature == droit::catalogue::NatureDeRubrique::Salaire),
    };
    Ok(Employees { saisissables, employees, prevues, par_defaut })
}

/// Les rubriques que la nature (`mensuelle` : payee au mois ; `None` : pas encore dite), le statut et le metier de la
/// paie (`droit::emplois::metier_paye` ; `None` : pas encore dits) d'un engagement prennent, au catalogue de la
/// compagnie a `jour` ; `dans_les_paies` : combien de lignes de ses paies portent chacune (`lignes_par_rubrique`).
pub fn proposees(ctx: &Contexte, mensuelle: Option<bool>, statut: Option<droit::fiche::Statut>, metier: Option<&droit::emplois::Metier>, jour: &Jour, dans_les_paies: &RubriquesDesPaies) -> R<Proposees> {
    let cat = catalogue(&ctx.racine, jour)?;
    let Employees { saisissables, employees, prevues, par_defaut } = employees(ctx, &cat, mensuelle, statut, metier, jour)?;
    let au_mois = mensuelle == Some(true);
    let mut dessus: Vec<&Rubrique> = employees.into_iter().filter(|r| prevues.contains(&r.code) || (au_mois && crate::se_saisit_au_mois(&r.code))).collect();
    if let Some(i) = par_defaut.and_then(|d| dessus.iter().position(|r| r.code == d.code)) {
        let d = dessus.remove(i);
        dessus.insert(0, d);
    }
    let mut dessous: Vec<&Rubrique> = saisissables.into_iter().filter(|r| !dessus.iter().any(|d| d.code == r.code)).collect();
    dessous.sort_by_cached_key(|r| (std::cmp::Reverse(dans_les_paies.lignes(&r.code)), socle::texte::cle_recherche(&r.libelle)));
    Ok(Proposees {
        par_defaut: par_defaut.map(|r| r.code.clone()),
        au_dessus: dessus.len(),
        rubriques: dessus.iter().chain(dessous.iter()).map(|r| r.code.clone()).collect(),
    })
}

/// LES RUBRIQUES QUE CE GENRE DE CARTE EMPLOIE (`employees`), au metier `metier` et a son statut, quelle que soit sa
/// nature : celles que la convention prevoit pour lui en tete, puis les autres dans l'ordre du catalogue.
pub fn que_ce_genre_de_carte_emploie(ctx: &Contexte, statut: Option<droit::fiche::Statut>, metier: Option<&droit::emplois::Metier>, jour: &Jour) -> R<Vec<CodeDeRubrique>> {
    let cat = catalogue(&ctx.racine, jour)?;
    Ok(employees(ctx, &cat, None, statut, metier, jour)?.employees.into_iter().map(|r| r.code.clone()).collect())
}

/// Ce qu'une carte qui ne se calcule pas encore lit sur sa saisie, comme la paie le lira : sa nature si elle la dit ; son
/// metier, sinon celui de la fiche de son salarie ; son statut ecrit, sinon celui de son metier, sinon celui de la fiche
/// de son salarie.
pub(crate) fn lu_sur_la_carte(ctx: &Contexte, carte: &Carte) -> R<(Option<bool>, Option<droit::fiche::Statut>, Option<droit::emplois::Metier>)> {
    let mensuelle = match carte.nature {
        Some(n) => Some(n.proprietes()?.mensuelle()),
        None => None,
    };
    let fiche = carte.salarie.as_ref().and_then(|c| ctx.salaries.get(c));
    let lu = carte.metier_lu(&ctx.racine)?;
    let metier = droit::emplois::metier_paye(lu.as_ref(), fiche.and_then(|f| f.code_emploi_ft.dite()))?;
    let du_metier = lu.as_ref().map(droit::emplois::Metier::statut);
    let de_la_fiche = fiche.and_then(|f| f.statut.dite()).copied();
    let statut = carte.emploi.as_ref().and_then(|e| e.statut).or(du_metier).or(de_la_fiche);
    Ok((mensuelle, statut, metier))
}

/// Les rubriques d'une carte qui ne se calcule pas encore, lues sur sa saisie (`lu_sur_la_carte`) ; `dans_les_paies` :
/// comme `proposees`.
pub fn de_la_carte(ctx: &Contexte, carte: &Carte, jour: &Jour, dans_les_paies: &RubriquesDesPaies) -> R<Proposees> {
    let (mensuelle, statut, metier) = lu_sur_la_carte(ctx, carte)?;
    proposees(ctx, mensuelle, statut, metier.as_ref(), jour, dans_les_paies)
}

/// La rubrique d'une ligne neuve d'une carte qui ne se calcule pas encore, lue sur sa saisie (`lu_sur_la_carte`).
pub fn par_defaut_de_la_carte(ctx: &Contexte, carte: &Carte, jour: &Jour) -> R<Option<CodeDeRubrique>> {
    let (mensuelle, statut, metier) = lu_sur_la_carte(ctx, carte)?;
    let cat = catalogue(&ctx.racine, jour)?;
    Ok(employees(ctx, &cat, mensuelle, statut, metier.as_ref(), jour)?.par_defaut.map(|r| r.code.clone()))
}
