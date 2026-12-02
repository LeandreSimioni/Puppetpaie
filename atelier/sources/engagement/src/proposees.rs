//! LES RUBRIQUES QU'UNE CARTE PROPOSE (Leandre, 02/12/2026 : « Toutes les rubriques accessibles, ça doit être la règle.
//! Juste pas dans celle avant la barre ») : celles que ce genre de carte emploie au-dessus de la barre, les autres en
//! dessous : sur une carte au mois toutes les autres qui se saisissent, sur celle d'un intermittent l'abonnement de
//! transport (voir `proposees`). Les faits qui decident de celles qu'elle emploie sont ceux que le
//! calcul lit : la nature du contrat (la forme de paie : un contrat d'usage paie son activite, une carte au mois ne
//! porte que ses frais, `se_saisit_au_mois` ; `Rubrique::reservee_a`), le statut que son metier lui donne (le service et
//! le cachet, unites des seuls artistes : `Rubrique::reservee_au_statut`, que `unites_du_statut` refuse sinon), et, pour la
//! prime d'anciennete, la convention et l'annexe de la compagnie et le metier de la carte
//! (`droit::clauses::prime_anciennete_possible`, les conditions de `droit::clauses::prime_anciennete`). L'abonnement de
//! transport d'un intermittent passe sous la barre (Leandre, 01/12/2026 : ses transports se defraient au reel). Ce que la
//! carte ne dit pas encore ne retire rien. Une rubrique sous la barre que le calcul ne paie pas a ce genre de carte se
//! refuse a son calcul, en disant quoi faire, pour sa carte seule. La rubrique d'une ligne neuve est la premiere de
//! salaire de celles qu'elle emploie, sur une carte au mois son premier frais, dans leur ordre : celles que la
//! convention prevoit pour le metier en tete (`minima::rubriques_prevues`), puis les autres, dans l'ordre du catalogue.

use droit::catalogue::{catalogue, Rubrique};
use droit::clauses;
use droit::contexte::Contexte;
use droit::fiche::Lue as _;
use socle::date::Jour;
use socle::echec::R;

use crate::saisie::Carte;

/// Ce que la carte d'un engagement propose : les codes de ses rubriques, celles qu'elle emploie d'abord (`employees` :
/// combien elles sont ; la barre les separe des autres), parmi elles celles que la convention prevoit pour le metier en
/// tete (`prevues` : combien elles sont ; un petit trait les separe des suivantes), et celle d'une ligne neuve.
#[derive(Debug, Clone, serde::Serialize)]
pub struct Proposees {
    pub rubriques: Vec<droit::catalogue::CodeDeRubrique>,
    pub prevues: usize,
    pub employees: usize,
    pub par_defaut: Option<droit::catalogue::CodeDeRubrique>,
}

impl Proposees {
    /// Celles que ce genre de carte emploie, au-dessus de la barre.
    pub fn qu_elle_emploie(&self) -> &[droit::catalogue::CodeDeRubrique] {
        &self.rubriques[..self.employees]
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
    let employee = |r: &Rubrique| {
        let forme = mensuelle.is_none_or(|m| if m { crate::se_saisit_au_mois(&r.code) } else { r.reservee_a() != Some(droit::natures::Paie::Mensuelle) && r.code != crate::ABONNEMENT_TRANSPORT });
        forme && statut.is_none_or(|s| r.reservee_au_statut().is_none_or(|v| v == s)) && (prime || r.code != clauses::RUBRIQUE_PRIME_ANCIENNETE)
    };
    // Sous la barre d'une carte au mois, toutes les autres : une ligne que son calcul ne paie pas se refuse en disant quoi
    // faire (`frais_d_un_mois_paye`). Sous celle d'une carte d'intermittent, l'abonnement seul : le calcul d'un contrat
    // d'usage n'a pas de refus qui dise qu'une rubrique d'un salarie au mois n'est pas la sienne.
    let sous_la_barre = |r: &Rubrique| mensuelle == Some(true) || r.code == crate::ABONNEMENT_TRANSPORT;
    let (mut siennes, autres): (Vec<&Rubrique>, Vec<&Rubrique>) = cat.iter().filter(se_saisit).filter(|r| employee(r) || sous_la_barre(r)).partition(|r| employee(r));
    // Celles que la convention prevoit pour le metier viennent en tete, dans l'ordre de son releve ; les autres suivent,
    // toutes possibles.
    let prevues = match metier {
        Some(m) => crate::minima::rubriques_prevues(ctx, &m.code, *jour)?,
        None => Vec::new(),
    };
    siennes.sort_by_key(|r| match prevues.iter().position(|c| *c == r.code) {
        Some(i) => i,
        None => prevues.len(),
    });
    let par_defaut = match mensuelle {
        Some(true) => siennes.first(),
        _ => siennes.iter().find(|r| r.nature == droit::catalogue::NatureDeRubrique::Salaire),
    };
    let prevues = siennes.iter().filter(|r| prevues.contains(&r.code)).count();
    Ok(Proposees {
        par_defaut: par_defaut.map(|r| r.code.clone()),
        prevues,
        employees: siennes.len(),
        rubriques: siennes.iter().chain(autres.iter()).map(|r| r.code.clone()).collect(),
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
