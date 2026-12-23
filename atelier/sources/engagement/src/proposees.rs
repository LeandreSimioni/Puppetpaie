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
//! employees dans ses paies, de la plus employee a la moins employee (`RubriquesDesPaies`, fige), puis les autres, chaque
//! groupe par ordre alphabetique de son libelle.
//!
//! Les faits qui decident de celles que ce genre de carte emploie sont ceux que le calcul lit : la nature du contrat (la
//! forme de paie : un contrat d'usage paie son activite, une carte au mois ne porte que ses frais, ses primes et ses avantages en
//! nature, `se_porte_au_mois`, dont seuls ceux que la loi cite pour tout salarie montent au-dessus, `se_saisit_au_mois` ;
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

use droit::catalogue::{CodeDeRubrique, RegleDeRubrique, Rubrique};
use droit::clauses;
use droit::contexte::Contexte;
use droit::fiche::Lue as _;
use socle::date::Jour;
use socle::echec::R;

use crate::saisie::Carte;

/// Ce que la carte d'un engagement propose au-dessus de la barre : les codes des rubriques citees pour le salarie, dans
/// leur ordre (`citees` ; aucune : pas de barre), et celle d'une ligne neuve. Sous la barre, toutes les autres
/// (`sous_la_barre`), les memes pour chaque carte de la compagnie.
#[derive(Debug, Clone, serde::Serialize)]
pub struct Proposees {
    pub citees: Vec<CodeDeRubrique>,
    pub par_defaut: Option<CodeDeRubrique>,
}

/// `config/rubriques-employees.json` : LES RUBRIQUES QUE LA COMPAGNIE EMPLOIE DANS SES PAIES, et combien de lignes de
/// paie portent chacune : sous la barre, elles viennent d'abord, de la plus employee a la moins employee. Le classement
/// est fige (Leandre, 09/12/2026 : « Le classement des rubriques il suffit de le figer ») : il se compte quand une DSN
/// part en reel et a la fin d'un import (`classer`), et chaque geste le lit tel quel (`lire`), sans relire une paie.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RubriquesDesPaies {
    quoi: String,
    lignes: BTreeMap<CodeDeRubrique, usize>,
}

const QUOI_EMPLOYEES: &str = "Combien de lignes des paies de cette compagnie portent chaque rubrique, compté quand une DSN part et à la fin d'un import : l'ordre de la liste d'une ligne de paie, sous la barre. Aucun calcul ne le lit.";

/// Le classement des rubriques, sous la racine.
pub const RUBRIQUES_EMPLOYEES: socle::fichiers::CheminRelatif = socle::fichiers::CheminRelatif::du_moteur("config/rubriques-employees.json");

impl RubriquesDesPaies {
    /// Combien de lignes de paie portent `code` ; aucune : `None`.
    pub fn lignes(&self, code: &CodeDeRubrique) -> Option<usize> {
        self.lignes.get(code).copied()
    }

    /// LA SEULE LECTURE de `config/rubriques-employees.json`, stricte (`Classe::Illisible`) ; absent (aucune DSN partie,
    /// aucun import), aucune rubrique n'est classee : la liste sous la barre suit l'ordre alphabetique. Une panne du
    /// disque remonte.
    pub fn lire(racine: &std::path::Path) -> R<RubriquesDesPaies> {
        let p = RUBRIQUES_EMPLOYEES.dans(racine);
        if !disque::fichiers::existe_lu(&p)? {
            return Ok(RubriquesDesPaies { quoi: QUOI_EMPLOYEES.into(), lignes: BTreeMap::new() });
        }
        disque::forme::lire_fichier(&p, "Le classement des rubriques ne se lit pas : effacez son fichier ; il se refait au prochain envoi d'une DSN.")
            .map_err(|m| m.reclasser(socle::echec::Classe::Illisible))
    }

    /// LE CLASSEMENT SE COMPTE ET S'ECRIT : les lignes des paies ecrites (`paies::compter_les_lignes`), puis celles des
    /// paies que les pieces importees disent, chaque ligne rattachee a une rubrique (`importe::LigneImprimee::rubrique`).
    /// Une rubrique qu'aucune ligne ne porte n'y est pas.
    pub fn classer(lu: &droit::contexte::LuDeLaCompagnie) -> R<()> {
        let mut lignes = BTreeMap::new();
        crate::paies::compter_les_lignes(&lu.racine, &mut lignes)?;
        for i in crate::importe::tous(lu)? {
            for l in i.paies().values().flat_map(|p| &p.lignes) {
                if let Some(code) = &l.rubrique {
                    *lignes.entry(code.clone()).or_insert(0) += 1;
                }
            }
        }
        disque::ecriture::ecrire_json(&RUBRIQUES_EMPLOYEES.dans(&lu.racine), &RubriquesDesPaies { quoi: QUOI_EMPLOYEES.into(), lignes }, 1)
    }
}

/// `config/rubriques-sous-la-barre.json` : LES RUBRIQUES QUE LA COMPAGNIE PASSE SOUS LA BARRE (Configuration › Rubriques,
/// « Proposées en tête de liste » ; Leandre, 02/12/2026 : faire passer une rubrique « du dessus de la barre au-dessous
/// (et seulement dans ce sens) ») : `tous`, pour tous les salaries (elle ne remonte alors pour aucun metier) ;
/// `metiers`, pour un metier. Rien ne monte au-dessus par elle : au-dessus, il n'y a que ce qui est cite pour le salarie
/// (`proposees`). Une rubrique sous la barre reste dans la liste, dans l'ordre de ce qui est dessous.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RubriquesSousLaBarre {
    quoi: String,
    tous: Vec<CodeDeRubrique>,
    #[serde(deserialize_with = "socle::forme::en_ordre", serialize_with = "socle::ecriture::en_ordre")]
    metiers: Vec<(droit::emplois::CodeEmploi, Vec<CodeDeRubrique>)>,
}

const QUOI_SOUS_LA_BARRE: &str = concat!("Les rubriques que cette compagnie a décochées dans ", droit::page!(Rubriques), ", « Proposées en tête de liste » : `tous`, pour tous les salariés ; `metiers`, pour un métier. Elles passent sous la barre de la liste d'une ligne de paie, et y restent ; aucun calcul ne change.");

/// Les rubriques que la compagnie passe sous la barre, sous sa racine.
pub const RUBRIQUES_SOUS_LA_BARRE: socle::fichiers::CheminRelatif = socle::fichiers::CheminRelatif::du_moteur("config/rubriques-sous-la-barre.json");

impl RubriquesSousLaBarre {
    /// Aucune : celles que la convention cite restent au-dessus.
    pub fn aucune() -> RubriquesSousLaBarre {
        RubriquesSousLaBarre { quoi: QUOI_SOUS_LA_BARRE.into(), tous: Vec::new(), metiers: Vec::new() }
    }

    /// LA SEULE LECTURE de `config/rubriques-sous-la-barre.json`, stricte (`Classe::Illisible`) ; absent, aucune ; une
    /// panne du disque remonte.
    pub fn lire(racine: &std::path::Path) -> R<RubriquesSousLaBarre> {
        let p = RUBRIQUES_SOUS_LA_BARRE.dans(racine);
        if !disque::fichiers::existe_lu(&p)? {
            return Ok(RubriquesSousLaBarre::aucune());
        }
        disque::forme::lire_fichier(&p, concat!("Les rubriques décochées par la compagnie ne se lisent pas : effacez leur fichier, puis décochez-les de nouveau dans ", droit::page!(Rubriques), "."))
            .map_err(|m| m.reclasser(socle::echec::Classe::Illisible))
    }

    /// La rubrique `code` est-elle sous la barre pour le metier `metier` (`None` : pour tous les salaries) ? Decochee
    /// pour tous, elle l'est pour chaque metier.
    pub fn sous_la_barre(&self, metier: Option<&droit::emplois::CodeEmploi>, code: &CodeDeRubrique) -> bool {
        self.tous.contains(code) || metier.is_some_and(|m| self.metiers.iter().any(|(x, l)| x == m && l.contains(code)))
    }

    /// Est-elle decochee pour tous les salaries ?
    pub fn pour_tous(&self, code: &CodeDeRubrique) -> bool {
        self.tous.contains(code)
    }

    /// La liste de `pour` (`None` : tous les salaries), qu'on change.
    fn liste(&mut self, pour: Option<&droit::emplois::CodeEmploi>) -> &mut Vec<CodeDeRubrique> {
        let Some(m) = pour else { return &mut self.tous };
        let i = match self.metiers.iter().position(|(x, _)| x == m) {
            Some(i) => i,
            None => {
                self.metiers.push((m.clone(), Vec::new()));
                self.metiers.len() - 1
            }
        };
        &mut self.metiers[i].1
    }

    /// La rubrique `code` au-dessus de la barre pour `pour` (`proposee`), ou dessous.
    pub fn poser(&mut self, pour: Option<&droit::emplois::CodeEmploi>, code: &CodeDeRubrique, proposee: bool) {
        let l = self.liste(pour);
        l.retain(|c| c != code);
        if !proposee {
            l.push(code.clone());
        }
        self.metiers.retain(|(_, l)| !l.is_empty());
    }

    /// Celles que la convention cite pour `pour`, toutes remises au-dessus.
    pub fn remettre(&mut self, pour: Option<&droit::emplois::CodeEmploi>) {
        self.liste(pour).clear();
        self.metiers.retain(|(_, l)| !l.is_empty());
    }

    /// Ce que `pour` a sous la barre (`None` : tous les salaries).
    pub fn de(&self, pour: Option<&droit::emplois::CodeEmploi>) -> &[CodeDeRubrique] {
        match pour {
            None => &self.tous,
            // Un metier sans liste n'a rien sous la barre.
            Some(m) => match self.metiers.iter().find(|(x, _)| x == m) {
                Some((_, l)) => l.as_slice(),
                None => &[],
            },
        }
    }
}

/// Les rubriques que ce genre de carte emploie, celles que la convention prevoit pour le metier en tete, etage par
/// etage, puis les autres dans l'ordre du catalogue ; et la rubrique d'une ligne neuve.
struct Employees<'c> {
    employees: Vec<&'c Rubrique>,
    prevues: &'c [RegleDeRubrique],
    par_defaut: Option<&'c Rubrique>,
}

/// CE QUE CE GENRE DE CARTE EMPLOIE (`Employees`), compte une fois par geste (`genre`) : le catalogue de l'epoque, et
/// chaque rubrique par son rang dans ce catalogue.
struct Genre {
    cat: std::sync::Arc<Vec<Rubrique>>,
    employees: Vec<usize>,
    prevues: Vec<RegleDeRubrique>,
    par_defaut: Option<usize>,
}

impl Genre {
    fn employees(&self) -> Employees<'_> {
        let de = |i: &usize| &self.cat[*i];
        Employees {
            employees: self.employees.iter().map(de).collect(),
            prevues: &self.prevues,
            par_defaut: self.par_defaut.as_ref().map(de),
        }
    }
}

/// Les genres de carte qu'un geste a comptes, par leur cle (`genre`).
#[derive(Default)]
struct GenresDuGeste(std::sync::Mutex<std::collections::HashMap<String, std::sync::Arc<Genre>>>);

/// Ce que la nature (`mensuelle` : payee au mois ; `None` : pas encore dite), le statut et le metier de la paie
/// (`droit::emplois::metier_paye` ; `None` : pas encore dits) d'un engagement emploient, au catalogue de la compagnie a
/// `jour`. Une frappe le demande plusieurs fois pour la meme carte (ses rubriques, celle d'une ligne neuve avant et
/// apres elle) : il se compte une fois par geste, sous une cle qui dit tout ce qu'il lit (ces faits, le jour, la
/// convention et l'annexe de la compagnie) ; ce que le geste ecrit dans la configuration le fait recompter
/// (`disque::forme::une_fois_par_geste`).
fn genre(ctx: &Contexte, mensuelle: Option<bool>, statut: Option<droit::fiche::Statut>, metier: Option<&droit::emplois::Metier>, jour: &Jour) -> R<std::sync::Arc<Genre>> {
    let ent = &ctx.entreprise;
    let cle = format!("{:?}|{:?}|{:?}|{:?}|{:?}|{:?}", mensuelle, statut, metier, jour, ent.idcc.dite(), ent.annexe_convention.dite());
    let du_geste = disque::forme::une_fois_par_geste(&ctx.racine.join("config"), || Ok(GenresDuGeste::default()))?;
    if let Some(g) = socle::memoire::tenu(&du_geste.0).get(&cle) {
        return Ok(g.clone());
    }
    let g = std::sync::Arc::new(compter_le_genre(ctx, mensuelle, statut, metier, jour)?);
    socle::memoire::tenu(&du_geste.0).insert(cle, g.clone());
    Ok(g)
}

fn compter_le_genre(ctx: &Contexte, mensuelle: Option<bool>, statut: Option<droit::fiche::Statut>, metier: Option<&droit::emplois::Metier>, jour: &Jour) -> R<Genre> {
    let cat = ctx.lu.catalogues()?.au(jour)?;
    let ent = &ctx.entreprise;
    let prime = clauses::prime_anciennete_possible(ent.idcc.dite(), ent.annexe_convention.dite().copied(), metier, statut)?;
    // Une rubrique de la piece d'un salarie au mois ne se saisit pas : son calcul la compose (`rubrique_a_saisir`).
    // Une rubrique sortie des choix (`Rubrique::hors_des_choix`) ne se propose plus : une ligne qui la porte la garde.
    let emploie = |r: &Rubrique| {
        let forme = mensuelle.is_none_or(|m| if m { crate::se_porte_au_mois(r) } else { r.reservee_a() != Some(droit::natures::Paie::Mensuelle) && r.regle() != crate::ABONNEMENT_TRANSPORT });
        forme && statut.is_none_or(|s| r.reservee_au_statut().is_none_or(|v| v == s)) && (prime || r.regle() != clauses::RUBRIQUE_PRIME_ANCIENNETE)
    };
    let prevues = match metier {
        Some(m) => crate::minima::rubriques_prevues(ctx, &m.code, *jour)?,
        None => Vec::new(),
    };
    let mut employees: Vec<usize> = (0..cat.len()).filter(|i| cat[*i].se_choisit() && emploie(&cat[*i])).collect();
    // Celles que le releve ne prevoit pas (`None`) apres les autres.
    employees.sort_by_cached_key(|i| {
        let rang = prevues.iter().position(|c| *c == cat[*i].regle());
        (rang.is_none(), rang)
    });
    let par_defaut = match mensuelle {
        Some(true) => employees.first().copied(),
        _ => employees.iter().copied().find(|i| cat[*i].nature == droit::catalogue::NatureDeRubrique::Salaire),
    };
    Ok(Genre { cat, employees, prevues, par_defaut })
}

/// Les rubriques citees que la nature (`mensuelle` : payee au mois ; `None` : pas encore dite), le statut et le metier
/// de la paie (`droit::emplois::metier_paye` ; `None` : pas encore dits) d'un engagement prennent, au catalogue de la
/// compagnie a `jour`.
pub fn proposees(ctx: &Contexte, mensuelle: Option<bool>, statut: Option<droit::fiche::Statut>, metier: Option<&droit::emplois::Metier>, jour: &Jour) -> R<Proposees> {
    let g = genre(ctx, mensuelle, statut, metier, jour)?;
    let Employees { employees, prevues, par_defaut } = g.employees();
    let au_mois = mensuelle == Some(true);
    // Ce que la compagnie a decoche passe sous la barre.
    let barre = RubriquesSousLaBarre::lire(&ctx.racine)?;
    let decochee = |r: &Rubrique| barre.sous_la_barre(metier.map(|m| &m.code), &r.code);
    let mut dessus: Vec<&Rubrique> = employees.into_iter().filter(|r| (prevues.contains(&r.regle()) && !decochee(r)) || (au_mois && crate::se_saisit_au_mois(&r.regle()))).collect();
    if let Some(i) = par_defaut.and_then(|d| dessus.iter().position(|r| r.code == d.code)) {
        let d = dessus.remove(i);
        dessus.insert(0, d);
    }
    Ok(Proposees { par_defaut: par_defaut.map(|r| r.code.clone()), citees: dessus.iter().map(|r| r.code.clone()).collect() })
}

/// LES RUBRIQUES SOUS LA BARRE, les memes pour chaque carte : toutes celles qui se choisissent au catalogue de la
/// compagnie a `jour`, d'abord celles que ses paies emploient, de la plus employee a la moins employee
/// (`dans_les_paies`, `RubriquesDesPaies::lire`), puis les autres, chaque groupe par ordre alphabetique de son
/// libelle. Une carte en retire celles qu'elle cite au-dessus (`proposees`).
pub fn sous_la_barre(ctx: &Contexte, jour: &Jour, dans_les_paies: &RubriquesDesPaies) -> R<Vec<CodeDeRubrique>> {
    let cat = ctx.lu.catalogues()?.au(jour)?;
    let alphabetique = ctx.lu.catalogues()?.alphabetique_au(jour)?;
    let mut toutes: Vec<&Rubrique> = cat.iter().filter(|r| r.se_choisit()).collect();
    toutes.sort_by_cached_key(|r| (std::cmp::Reverse(dans_les_paies.lignes(&r.code)), alphabetique.get(&r.code)));
    Ok(toutes.into_iter().map(|r| r.code.clone()).collect())
}

/// LES RUBRIQUES QUE CE GENRE DE CARTE EMPLOIE (`genre`), au metier `metier` et a son statut, quelle que soit sa
/// nature : celles que la convention prevoit pour lui en tete, puis les autres dans l'ordre du catalogue.
pub fn que_ce_genre_de_carte_emploie(ctx: &Contexte, statut: Option<droit::fiche::Statut>, metier: Option<&droit::emplois::Metier>, jour: &Jour) -> R<Vec<CodeDeRubrique>> {
    Ok(genre(ctx, None, statut, metier, jour)?.employees().employees.into_iter().map(|r| r.code.clone()).collect())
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
    let lu = carte.metier_lu(&ctx.lu)?;
    let metier = droit::emplois::metier_paye(lu.as_ref(), fiche.and_then(|f| f.code_emploi_ft.dite()))?;
    let du_metier = lu.as_ref().map(droit::emplois::Metier::statut);
    let de_la_fiche = fiche.and_then(|f| f.statut.dite()).copied();
    let statut = carte.emploi.as_ref().and_then(|e| e.statut).or(du_metier).or(de_la_fiche);
    Ok((mensuelle, statut, metier))
}

/// Les rubriques citees d'une carte qui ne se calcule pas encore, lues sur sa saisie (`lu_sur_la_carte`).
pub fn de_la_carte(ctx: &Contexte, carte: &Carte, jour: &Jour) -> R<Proposees> {
    let (mensuelle, statut, metier) = lu_sur_la_carte(ctx, carte)?;
    proposees(ctx, mensuelle, statut, metier.as_ref(), jour)
}

/// La rubrique d'une ligne neuve d'une carte qui ne se calcule pas encore, lue sur sa saisie (`lu_sur_la_carte`).
pub fn par_defaut_de_la_carte(ctx: &Contexte, carte: &Carte, jour: &Jour) -> R<Option<CodeDeRubrique>> {
    let (mensuelle, statut, metier) = lu_sur_la_carte(ctx, carte)?;
    Ok(genre(ctx, mensuelle, statut, metier.as_ref(), jour)?.employees().par_defaut.map(|r| r.code.clone()))
}

/// LA RUBRIQUE DE LA PREMIERE LIGNE D'UNE CARTE, qui nait quand elle nomme son salarie (Leandre, 04/12/2026 : « pas de
/// ligne avant le salarié », « le dernier métier et rubrique doit aussi vivre avec le salarié ») : celle des lignes de
/// travail (de nature salaire) du dernier contrat du salarie, parmi `du_dernier` (`carte::rubriques_du_contrat`), quand
/// elles n'en portent qu'une et que la carte l'emploie ; sinon celle d'une ligne neuve de la carte
/// (`par_defaut_de_la_carte`) ; `None` : la carte n'en propose aucune, et la ligne ne nait pas. Un dernier contrat qui en
/// porte plusieurs ne dit pas laquelle reprendre : la carte propose alors la sienne.
pub fn de_la_premiere_ligne(ctx: &Contexte, carte: &Carte, jour: &Jour, du_dernier: &[CodeDeRubrique]) -> R<Option<CodeDeRubrique>> {
    let (mensuelle, statut, metier) = lu_sur_la_carte(ctx, carte)?;
    let g = genre(ctx, mensuelle, statut, metier.as_ref(), jour)?;
    let e = g.employees();
    let de_travail: Vec<&Rubrique> = g.cat.iter().filter(|r| du_dernier.contains(&r.code) && r.nature == droit::catalogue::NatureDeRubrique::Salaire).collect();
    if let [une] = de_travail.as_slice() {
        if e.employees.iter().any(|r| r.code == une.code) {
            return Ok(Some(une.code.clone()));
        }
    }
    Ok(e.par_defaut.map(|r| r.code.clone()))
}
