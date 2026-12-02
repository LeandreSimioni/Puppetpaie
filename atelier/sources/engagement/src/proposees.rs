//! LES RUBRIQUES QU'UNE CARTE PROPOSE (Leandre, 02/12/2026 : « Toutes les rubriques accessibles, ça doit être la règle.
//! Juste pas dans celle avant la barre », « au-dessus de la barre, celles qui concernent le salarié par la loi ou la
//! convention », « celles le plus citées dans la convention en début ») : une seule barre. Au-dessus, celles qui
//! concernent le salarie : par la convention, celles que son releve prevoit pour le metier de la carte
//! (`minima::rubriques_prevues`) ; par la loi, sur une carte au mois, celles qui s'y saisissent (`se_saisit_au_mois`).
//! Quand rien ne le concerne ainsi (la carte ne dit pas encore de metier, ou la convention ne prevoit rien pour lui),
//! au-dessus, celles que ce genre de carte emploie. Elles s'y rangent la rubrique d'une ligne neuve en tete, puis par le
//! nombre de metiers de la convention de la compagnie dont le releve les prevoit (`minima::metiers_qui_prevoient`), du
//! plus grand au plus petit, a egalite dans l'ordre du releve du metier puis du catalogue. En dessous, toutes les autres
//! qui se saisissent, par ordre alphabetique de leur libelle.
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

use droit::catalogue::{catalogue, Rubrique};
use droit::clauses;
use droit::contexte::Contexte;
use droit::fiche::Lue as _;
use socle::date::Jour;
use socle::echec::R;

use crate::saisie::Carte;

/// Ce que la carte d'un engagement propose : les codes de ses rubriques, dans leur ordre, celles qui concernent le
/// salarie d'abord (`au_dessus` : combien elles sont ; la barre les separe des autres), et celle d'une ligne neuve.
#[derive(Debug, Clone, serde::Serialize)]
pub struct Proposees {
    pub rubriques: Vec<droit::catalogue::CodeDeRubrique>,
    pub au_dessus: usize,
    pub par_defaut: Option<droit::catalogue::CodeDeRubrique>,
}

impl Proposees {
    /// Celles qui sont au-dessus de la barre.
    pub fn au_dessus_de_la_barre(&self) -> &[droit::catalogue::CodeDeRubrique] {
        &self.rubriques[..self.au_dessus]
    }
}

/// Les rubriques que la nature (`mensuelle` : payee au mois ; `None` : pas encore dite), le statut et le metier de la
/// paie (`droit::emplois::metier_paye` ; `None` : pas encore dits) d'un engagement prennent, au catalogue de la
/// compagnie a `jour`.
pub fn proposees(ctx: &Contexte, mensuelle: Option<bool>, statut: Option<droit::fiche::Statut>, metier: Option<&droit::emplois::Metier>, jour: &Jour) -> R<Proposees> {
    let cat = catalogue(&ctx.racine, jour)?;
    let ent = &ctx.entreprise;
    let prime = clauses::prime_anciennete_possible(ent.idcc.dite(), ent.annexe_convention.dite().copied(), metier, statut)?;
    // Une rubrique de la piece d'un salarie au mois ne se saisit pas : son calcul la compose (`rubrique_a_saisir`).
    // Une rubrique sortie des choix (`Rubrique::hors_des_choix`) ne se propose plus : une ligne qui la porte la garde.
    let se_saisit = |r: &&Rubrique| !r.saisie.is_empty() && !r.hors_des_choix && r.piece.is_none();
    let au_mois = mensuelle == Some(true);
    let employee = |r: &Rubrique| {
        let forme = mensuelle.is_none_or(|m| if m { crate::se_saisit_au_mois(&r.code) } else { r.reservee_a() != Some(droit::natures::Paie::Mensuelle) && r.code != crate::ABONNEMENT_TRANSPORT });
        forme && statut.is_none_or(|s| r.reservee_au_statut().is_none_or(|v| v == s)) && (prime || r.code != clauses::RUBRIQUE_PRIME_ANCIENNETE)
    };
    let saisissables: Vec<&Rubrique> = cat.iter().filter(se_saisit).collect();
    let prevues = match metier {
        Some(m) => crate::minima::rubriques_prevues(ctx, &m.code, *jour)?,
        None => Vec::new(),
    };
    // Celles que ce genre de carte emploie, celles que la convention prevoit pour le metier en tete, dans l'ordre de son
    // releve, puis les autres dans l'ordre du catalogue.
    let mut employees: Vec<&Rubrique> = saisissables.iter().copied().filter(|r| employee(r)).collect();
    // Celles que le releve ne prevoit pas (`None`) apres les autres.
    employees.sort_by_key(|r| {
        let rang = prevues.iter().position(|c| *c == r.code);
        (rang.is_none(), rang)
    });
    let par_defaut = match mensuelle {
        Some(true) => employees.first().copied(),
        _ => employees.iter().copied().find(|r| r.nature == droit::catalogue::NatureDeRubrique::Salaire),
    };
    let concernent: Vec<&Rubrique> = employees.iter().copied().filter(|r| prevues.contains(&r.code) || (au_mois && crate::se_saisit_au_mois(&r.code))).collect();
    let mut dessus = if concernent.is_empty() { employees } else { concernent };
    if let Some(d) = par_defaut {
        if !dessus.iter().any(|r| r.code == d.code) {
            dessus.insert(0, d);
        }
    }
    let citees = crate::minima::metiers_qui_prevoient(ctx, *jour)?;
    dessus.sort_by_key(|r| (par_defaut.is_none_or(|d| d.code != r.code), std::cmp::Reverse(citees.get(&r.code).copied())));
    let mut dessous: Vec<&Rubrique> = saisissables.into_iter().filter(|r| !dessus.iter().any(|d| d.code == r.code)).collect();
    dessous.sort_by_cached_key(|r| socle::texte::cle_recherche(&r.libelle));
    Ok(Proposees {
        par_defaut: par_defaut.map(|r| r.code.clone()),
        au_dessus: dessus.len(),
        rubriques: dessus.iter().chain(dessous.iter()).map(|r| r.code.clone()).collect(),
    })
}

/// Les rubriques d'une carte qui ne se calcule pas encore, lues sur sa saisie comme la paie les lira : sa nature si elle
/// la dit ; son metier, sinon celui de la fiche de son salarie ; son statut ecrit, sinon celui de son metier, sinon
/// celui de la fiche de son salarie.
pub fn de_la_carte(ctx: &Contexte, carte: &Carte, jour: &Jour) -> R<Proposees> {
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
    proposees(ctx, mensuelle, statut, metier.as_ref(), jour)
}
