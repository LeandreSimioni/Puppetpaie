//! LA PRIME D'ANCIENNETE D'UN TECHNICIEN EN CONTRAT D'USAGE (3090, annexe I, art. 3.11 : « Après 3 ans de présence, il est
//! attribué à chaque technicien une prime d'ancienneté de 1 % du salaire conventionnel, versée mensuellement »). L'art. 3.1 de
//! l'annexe connait le CDI et le CDD, et « chaque technicien » n'en ecarte aucun.
//!
//! LA PRESENCE EST LE TEMPS SOUS CONTRAT, ses contrats ajoutes les uns aux autres (Leandre, 28/12/2026) : l'art. 3.11 ne la veut
//! pas « ininterrompue », quand l'art. 3.12, a cote, le dit de l'indemnite de licenciement ; et les conventions voisines l'ecrivent :
//! 2121, art. 3.2.2, la meme prime, « employé d'une façon continue ou discontinue » (KALIARTI000049869787) ; 3252, art. 2.2,
//! « années de présence cumulées » (KALIARTI000055045283). Les jours entre deux contrats n'effacent rien et ne comptent pas.
//!
//! La ligne se met d'elle-meme ; la carte l'enleve (`Carte::prime_anciennete`), pour ce contrat seul. Une compagnie qui l'a saisie
//! elle-meme garde la sienne. Ce qui manque pour la calculer se dit, et la paie se fait sans elle.

use std::collections::BTreeSet;

use droit::avis::Avis;
use droit::catalogue::{NatureDeRubrique, Rubrique};
use droit::clauses::{self, Prime, RUBRIQUE_PRIME_ANCIENNETE};
use droit::contexte::Contexte;
use droit::fiche::Lue;
use droit::{detail, dit};
use socle::date::{Duree, EnJours, Jour, Periode};
use socle::echec::R;
use socle::grandeurs::ecrit::texte;
use socle::grandeurs::{Heures, NonNul};
use socle::mois::Mois;
use socle::texte::{euros, virgule};

use crate::ligne::{LignePaie, PaiementDeLigne};
use crate::saisie::Carte;
use crate::variables::VariablesDeLaCompagnie;

/// LES JOURS DE PRESENCE DU SALARIE DE LA CARTE `e` AVANT ELLE : ceux que couvre au moins un de ses autres contrats commences avant
/// (`solde::autres_contrats`, repris d'un ancien logiciel compris), chacun compte une fois. Un stage n'est pas un contrat de travail ; un contrat repris dont
/// la nature reste a dire en est un : les bulletins qui l'attestent sont ceux d'un salarie.
pub(crate) fn jours_avant(objets: &[crate::stock::Objet], e: &Carte) -> R<Duree<EnJours>> {
    let mut jours: BTreeSet<Jour> = BTreeSet::new();
    let Some(debut) = e.debut_lu() else { return Ok(Duree::NULLE) };
    let veille = debut.veille()?;
    for c in crate::solde::autres_contrats(objets, e)? {
        let Some(d) = c.carte.debut_lu().filter(|d| *d < debut) else { continue };
        if c.nature()?.is_some_and(|n| n.stage()) {
            continue;
        }
        let fin = match c.fin() {
            Some(f) => f.min(veille),
            None => veille,
        };
        if d <= fin {
            jours.extend(Periode::du_au(d, fin)?.jours());
        }
    }
    Ok(Duree::des_jours(jours))
}

/// LA PRIME DE LA CARTE `e` de `mois`, un contrat d'usage, et les heures d'un mois a temps plein de sa grille ; `None` : elle ne la
/// concerne pas, ou pas encore. Sa presence part du debut du contrat, recule de ce que les precedents ont dure (`jours_avant`), et se
/// compte au dernier jour du contrat dans le mois.
fn prime(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, e: &Carte, mois: Mois) -> R<Option<(Prime, Option<Heures>)>> {
    let ent = &ctx.entreprise;
    let (idcc, annexe) = (ent.idcc.dite(), ent.annexe_convention.dite().copied());
    let (_, statut, metier) = crate::proposees::lu_sur_la_carte(ctx, e)?;
    if !clauses::prime_anciennete_possible(idcc, annexe, metier.as_ref(), statut)? {
        return Ok(None);
    }
    let (Some(debut), Some(salarie)) = (e.debut_lu(), e.salarie.as_ref()) else { return Ok(None) };
    let mut fiche = crate::fiche_du_salarie(ctx, salarie)?.champs;
    fiche.date_anciennete = Some(debut.avant(compagnie.jours_de_presence_avant(e)?)?);
    let jour = match e.fin_lue() {
        Some(f) => f.min(mois.dernier_jour()),
        None => mois.dernier_jour(),
    };
    let emploi = crate::emploi_de_la_carte(ctx, e, &crate::salarie_nomme(ctx, Some(salarie)))?;
    let minima = droit::minima::table()?;
    let grille = match idcc {
        Some(i) => crate::minima::grille_du_mois(ctx, &minima, i, ent.organisation_patronale.dite(), mois)?.map(|(grille, _, _, _)| grille),
        None => None,
    };
    let jauge = |cle: &droit::minima::ParLaGrille| ent.metier.ouvrir(cle).jauge_annexe_1.dite().copied();
    let due = clauses::prime_anciennete(idcc, annexe, &fiche, &crate::solde::dit_par(&ctx.lu, e, &emploi)?, &jour, jauge, || Ok(grille))?;
    Ok(match due {
        Some(p) => Some((p, grille.map(|g| g.heures_d_un_temps_plein().map(|h| h * socle::grandeurs::NombreDeMois::UN)).transpose()?)),
        None => None,
    })
}

/// Les rubriques des lignes `lignes` d'une carte de `mois`, dans leur ordre.
fn rubriques_des_lignes(ctx: &Contexte, lignes: &[LignePaie], mois: Mois) -> R<Vec<Rubrique>> {
    let catalogues = ctx.lu.catalogues()?;
    lignes.iter().map(|l| catalogues.rubrique(l.rubrique(), &l.jour_de_sa_rubrique(mois))).collect()
}

/// LA COMPAGNIE A-T-ELLE SAISI LA PRIME ELLE-MEME, par la rubrique du logiciel ou une copie (`Rubrique::regle`).
fn saisie_par_la_compagnie(rubriques: &[Rubrique]) -> bool {
    rubriques.iter().any(|r| r.regle() == RUBRIQUE_PRIME_ANCIENNETE)
}

/// LA PRIME EST-ELLE DUE A LA CARTE `e` de `mois`, qu'elle l'ait enlevee ou non : la case qui l'enleve ne s'ouvre qu'alors
/// (`carte::FaitQuiOuvre::PrimeDAnciennete`). Une prime que la compagnie a saisie s'enleve avec sa ligne.
pub fn prime_due(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, e: &Carte, mois: Mois) -> R<bool> {
    Ok(!saisie_par_la_compagnie(&rubriques_des_lignes(ctx, e.lignes(), mois)?) && prime(ctx, compagnie, e, mois)?.is_some())
}

/// LES HEURES DE TRAVAIL DES LIGNES `lignes`, de rubriques `rubriques`, comme la declaration les compte
/// (`LignePaie::heures_comptees`) : a l'heure, a la journee, a la semaine ou au service.
fn heures_de_travail(lignes: &[LignePaie], rubriques: &[Rubrique]) -> R<Heures> {
    let mut heures = Heures::ZERO;
    for (l, r) in lignes.iter().zip(rubriques).filter(|(_, r)| r.nature == NatureDeRubrique::Salaire && !r.retabli) {
        heures += r.sens.de(l.heures_comptees(r.unite, r.heures_par_unite(l.heures()))?);
    }
    Ok(heures)
}

/// LA LIGNE DE LA PRIME DE LA CARTE `e`, un contrat d'usage dont `lignes` sont les lignes de `mois`, et ce que la paie en dit : le
/// pourcentage du salaire conventionnel, a proportion de ses heures de travail du mois sur celles d'un temps plein (un temps partiel
/// est paye a proportion, C. trav. L3123-5) ; le mois qui depasse un temps plein doit le pourcentage entier, et lui seul. Ni l'un ni l'autre : elle n'est pas due, la carte l'enleve, ou la compagnie l'a saisie.
pub(crate) fn ligne_de_la_prime(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, e: &Carte, lignes: &[LignePaie], mois: Mois) -> R<(Option<LignePaie>, Option<Avis>)> {
    if e.prime_anciennete == Some(false) {
        return Ok((None, None));
    }
    let rubriques = rubriques_des_lignes(ctx, lignes, mois)?;
    if saisie_par_la_compagnie(&rubriques) {
        return Ok((None, None));
    }
    let non_comptee = |pourquoi: String| -> R<(Option<LignePaie>, Option<Avis>)> {
        Ok((None, Some(Avis::avertir(dit!("Prime d'ancienneté non comptée : une information manque."), &clauses::texte_de_la_prime()?).en_detail(detail!("{}", pourquoi)))))
    };
    let (p, temps_plein) = match socle::echec::ou_son_refus(prime(ctx, compagnie, e, mois))? {
        Ok(Some(due)) => due,
        Ok(None) => return Ok((None, None)),
        Err(refus) => return non_comptee(refus.phrase),
    };
    let (Some(base), Some(temps_plein), Some(entier)) = (p.base, temps_plein, temps_plein.and_then(NonNul::de)) else {
        return non_comptee(p.pourquoi.iter().map(ToString::to_string).collect());
    };
    let heures = match socle::echec::ou_son_refus(heures_de_travail(lignes, &rubriques))? {
        Ok(h) => h.min(temps_plein),
        Err(refus) => return non_comptee(refus.phrase),
    };
    let montant = droit::regles::regles()?.salaire_d_un_temps_partiel.compte.de(base.fois_taux(p.pourcentage), heures, entier).au_centime();
    if montant.est_nul() {
        return Ok((None, None));
    }
    let code = RUBRIQUE_PRIME_ANCIENNETE.code().clone();
    let unite = ctx.lu.catalogues()?.rubrique(&code, &mois.dernier_jour())?.unite;
    let avis = Avis::info(dit!("Prime d'ancienneté : {}, {} % de son salaire conventionnel.", euros(montant), virgule(p.pourcentage)), &p.selon).en_detail(detail!(
        "{} de présence, ses contrats ajoutés. {} % de {} par mois, pour {} h sur {} : {}. Pour ne pas la payer sur ce contrat, décochez « Prime d'ancienneté » sur sa carte.",
        p.annees.ans_revolus_dits(),
        virgule(p.pourcentage),
        euros(base),
        texte::dit(heures),
        texte::dit(temps_plein),
        euros(montant)
    ));
    Ok((Some(LignePaie::composee(code, PaiementDeLigne::une_fois(unite, socle::grandeurs::courte(montant)))), Some(avis)))
}
