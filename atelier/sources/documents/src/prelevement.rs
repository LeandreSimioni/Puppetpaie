//! Le prelevement a la source des paies d'un mois : celui de la paie declaree, sinon celui que l'engagement a ecrit
//! dans la paie (`engagement::etats`). Rien ne s'y calcule.

use engagement::calcul::Paie;
use engagement::variables::VariablesDeLaCompagnie;
use droit::contexte::Contexte;
use droit::pas::Versement;
use socle::echec::R;

/// Le prelevement de la paie que la DSN du mois elle-meme a declaree (`engagement::etats::paie_de_sa_dsn`), ou `None` :
/// aucune DSN de ce mois ne l'a declaree (une paie ajoutee apres le depot, que la correction d'un mois suivant
/// declarera), ou la paie n'a pas de numero de contrat.
///
/// LE PAS D'UN MOIS DECLARE SE LIT, IL NE SE RECALCULE PAS (regles 1 et 4). CGI art. 1671, 1 et 2
/// (`atelier/reference/sources/code-general-des-impots/articles-20261013.md`, l. 99 et 102) : la retenue « est effectuée
/// par le débiteur lors du paiement », au taux que l'administration a transmis et que l'employeur applique « au plus
/// tard le deuxième mois suivant sa transmission ». Ce qui a ete retenu l'a ete au paiement, au taux de ce jour-la : le
/// prelevement de la paie que la DSN du mois a declaree, pas celui d'un recalcul au taux du jour, ni celui d'une
/// correction qu'une DSN suivante a portee (elle preleve sur l'ecart, dans son mois). Le mois declare est celui de la fin
/// de la periode de la paie, comme le declare `dsn::bloc_versement` (50.001).
fn deja_declare(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, pa: &Paie, departs: &engagement::departs::Departs) -> R<Option<Versement>> {
    let e = &pa.engagement;
    let Some(numero) = e.numero.as_ref() else { return Ok(None) };
    let fin = e.periode_payee()?.fin();
    let mois = fin.mois_civil();
    // L'engagement du contrat, par son numero (`engagement::stock::Stock::du_contrat`).
    let Some(o) = engagement::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.du_contrat(&pa.salarie.id, numero)? else { return Ok(None) };
    Ok(engagement::etats::paie_de_sa_dsn(ctx, compagnie, &o, departs, mois)?.and_then(|p| p.pas.clone()))
}

/// Le prelevement de chaque paie, par POSITION dans `paies` (`None` : un mois sans paie, sans bulletin). Une paie deja
/// declaree garde le prelevement de la paie declaree (`deja_declare`) ; une autre, celui que l'engagement a ecrit ou
/// calcule pour elle (`Paie::pas`). Aucun ne se calcule ici : une paie qui n'en porte pas se refuse.
pub fn des_paies(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, paies: &[Paie], departs: &engagement::departs::Departs) -> R<Vec<Option<Versement>>> {
    paies.iter().map(|pa| de_la_paie(ctx, compagnie, pa, departs)).collect()
}

fn de_la_paie(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, pa: &Paie, departs: &engagement::departs::Departs) -> R<Option<Versement>> {
    if pa.sans_paie() {
        return Ok(None);
    }
    if let Some(v) = deja_declare(ctx, compagnie, pa, departs)? {
        return Ok(Some(v));
    }
    porte(pa)
}

/// Le prelevement que la paie porte (`Paie::pas`) : celui que l'engagement a ecrit, ou que la version declaree a ecrit.
fn porte(pa: &Paie) -> R<Option<Versement>> {
    if pa.sans_paie() {
        return Ok(None);
    }
    let v = pa.pas.clone().ok_or_else(|| {
        socle::echec::cle(
            socle::mots!("{} : la paie de {} ne porte pas de prélèvement à la source. Revalider l'engagement.", pa.salarie.id.to_string(), pa.engagement.mois),
            "pas",
        )
    })?;
    Ok(Some(v))
}

/// LE PRELEVEMENT D'UNE PAIE DU MOIS : celui d'une paie validee (`des_paies`), ou celui que les pieces d'une paie
/// importee disent (`engagement::importe::PasImporte`), qui ne disent ni l'abattement ni le montant soumis.
#[derive(Debug, Clone)]
pub enum Prelevement {
    Calcule(Versement),
    Importe(engagement::importe::PasImporte),
}

impl Prelevement {
    pub fn prelevement(&self) -> socle::grandeurs::ImpotPreleve {
        match self {
            Prelevement::Calcule(v) => v.prelevement,
            Prelevement::Importe(p) => p.prelevement,
        }
    }

    /// L'impot que la paie retient : le prelevement, ou la retenue d'un salarie domicilie hors de France
    /// (`droit::pas::Versement::impot_retenu`) ; d'une paie importee, le prelevement que ses pieces disent.
    pub fn impot_retenu(&self) -> socle::grandeurs::ImpotPreleve {
        match self {
            Prelevement::Calcule(v) => v.impot_retenu(),
            Prelevement::Importe(p) => p.prelevement,
        }
    }

    pub fn abattement(&self) -> Option<socle::grandeurs::Montant> {
        match self {
            Prelevement::Calcule(v) => Some(v.abattement),
            Prelevement::Importe(_) => None,
        }
    }

    pub fn montant_soumis(&self) -> Option<socle::grandeurs::Montant> {
        match self {
            Prelevement::Calcule(v) => Some(v.montant_soumis),
            Prelevement::Importe(_) => None,
        }
    }

    pub fn type_taux(&self) -> Option<droit::type_taux_pas::TypeDeTauxPas> {
        match self {
            Prelevement::Calcule(v) => v.type_taux,
            Prelevement::Importe(p) => p.type_taux,
        }
    }

    /// Le taux ; `None` : les pieces d'une paie importee ne le disent pas.
    pub fn taux(&self) -> Option<droit::pas::TauxDePas> {
        match self {
            Prelevement::Calcule(v) => Some(v.taux),
            Prelevement::Importe(p) => p.taux,
        }
    }
}

/// Le prelevement de chaque paie du mois, par POSITION dans `paies` (`None` : un mois sans paie, ou une paie importee
/// dont les pieces ne disent pas de prelevement) : celui que porte chaque paie que le mois verse
/// (`engagement::etats::verses_du_mois` : la paie que la DSN du mois a declaree porte le prelevement qu'elle a declare,
/// une autre celui que l'engagement a ecrit ; rien ne se relit), celui que les pieces d'une paie importee disent, et
/// celui que la DSN qui porte un ecart declare pour lui.
pub fn du_mois(paies: &[engagement::etats::PaieDuMois]) -> R<Vec<Option<Prelevement>>> {
    paies.iter().map(de_la_paie_du_mois).collect()
}

/// Le prelevement d'une paie du mois (`du_mois`) : le journal comptable le lit paie par paie, et laisse dehors celle qui
/// n'en porte pas.
pub fn de_la_paie_du_mois(pa: &engagement::etats::PaieDuMois) -> R<Option<Prelevement>> {
    match pa {
        engagement::etats::PaieDuMois::Validee(p) => Ok(porte(p)?.map(Prelevement::Calcule)),
        engagement::etats::PaieDuMois::Importee(p) => Ok(p.pas.clone().map(Prelevement::Importe)),
        // Un ecart : le prelevement que la DSN qui le porte declare pour lui (`engagement::etats::EcartDeclare::pas`).
        engagement::etats::PaieDuMois::Ecart(e) => Ok(Some(Prelevement::Calcule(e.pas().clone()))),
    }
}
