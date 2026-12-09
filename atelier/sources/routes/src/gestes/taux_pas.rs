//! L'ECRITURE DES TAUX DE PAS RECUS (`droit::pas::TauxRecu`, chacun avec la cle de la fiche de son salarie) : chacun
//! s'ecrit dans la fiche de son salarie (`routes::fiches::poser_taux_recu`). `droit::pas` les lit ; les chapitres
//! ecrits de son salarie dont la paie peut le prendre se rouvrent (`engagement::etats::rouvrir`), dans la meme marche, et
//! eux seuls : ceux des mois ou il vaut (`fenetre`). Un taux deja recu rouvre aussi : si la reouverture a echoue la fois
//! d'avant, le meme taux renvoye la refait.

use droit::contexte::{Contexte, IdSalarie};
use droit::pas::TauxRecu;
use socle::echec::Echec;
use socle::mois::Mois;

/// Ecrit des taux recus ; rend les changements lisibles (`CLE : ...`). Chacun s'ecrit a sa date d'effet
/// (`droit::pas::date_d_effet`). Un taux deja recu (meme identifiant, meme taux, meme instant) ne s'ecrit pas deux fois.
/// Les chapitres ecrits du salarie d'un taux recu se rouvrent ensuite, une fois, sur la fenetre de ses taux (`fenetre`)
/// (`engagement::etats::rouvrir`), dans un brouillon : un echec n'ecrit aucun chapitre, et le taux
/// renvoye les rouvre.
pub fn enregistrer(ctx: &Contexte, releves: &[(IdSalarie, TauxRecu)], source: &str) -> Result<Vec<String>, Echec> {
    let brouillon = engagement::stock::Brouillon::au_besoin(&ctx.racine);
    let mut changements = Vec::new();
    poser_et_rouvrir(ctx, releves, source, &mut changements)?;
    if let Some(b) = brouillon {
        b.ecrire()?;
    }
    Ok(changements)
}

fn poser_et_rouvrir(ctx: &Contexte, releves: &[(IdSalarie, TauxRecu)], source: &str, changements: &mut Vec<String>) -> Result<(), Echec> {
    let mut ecrits: Vec<(&IdSalarie, &TauxRecu)> = Vec::new();
    let mut a_rouvrir: std::collections::BTreeMap<&IdSalarie, (Mois, Option<Mois>)> = std::collections::BTreeMap::new();
    for (cle, r) in releves {
        let mad = r.mise_a_disposition();
        let depuis = droit::pas::date_d_effet(mad, r.en_retour_de);
        let (debut, fin) = fenetre(r, depuis);
        a_rouvrir.entry(cle).and_modify(|(d, f)| { *d = (*d).min(debut); *f = f.zip(fin).map(|(a, b)| a.max(b)); }).or_insert((debut, fin));
        let deja = droit::pas::recus(ctx, cle)?.iter().chain(ecrits.iter().filter(|(c, _)| *c == cle).map(|(_, v)| *v)).any(|v| v == r);
        if deja {
            continue;
        }
        crate::fiches::poser_taux_recu(ctx, cle, r.clone(), depuis, source)?;
        fn dit<T: std::fmt::Display>(o: &Option<T>) -> String {
            match o {
                Some(t) => t.to_string(),
                None => "non dit".to_string(),
            }
        }
        changements.push(format!("{} : taux {}, type {}, identifiant {}, mis a disposition le {}", cle, r.taux, dit(&r.r#type), r.identifiant, mad.jj_mm_aaaa()));
        ecrits.push((cle, r));
    }
    if !a_rouvrir.is_empty() {
        let relu = mur::relu(ctx)?;
        let compagnie = engagement::variables::variables_de_la_compagnie(&relu.lu);
        let departs = envois::journal::lu(&relu.racine)?.departs;
        for (cle, (depuis, jusqu_a)) in a_rouvrir {
            engagement::etats::rouvrir(&relu, &compagnie, cle, depuis, jusqu_a, &departs)?;
        }
    }
    Ok(())
}

/// LES MOIS DONT LA PAIE PEUT PRENDRE LE TAUX `r`, qui vaut des `depuis` (`droit::pas::date_d_effet`) : il ne vaut pour
/// aucun versement d'avant, la retenue etant « effectuée par le débiteur lors du paiement » (CGI, art. 1671, 1,
/// `atelier/reference/sources/code-general-des-impots/articles-20261021.md`) ; la paie d'un mois peut se verser le mois
/// suivant, donc la fenetre part du mois d'avant, mais jamais d'un mois que la DSN a laquelle il repond declare, ni d'un
/// mois d'avant (`droit::pas`, `en_retour_d_un_mois_qui_n_est_pas_avant`). Un taux transmis vaut « jusqu'à la fin du
/// deuxième mois qui suit sa mise à disposition » (BOI-IR-PAS-30-10-20, § 70, `droit::pas::fin_de_validite`) : la
/// fenetre s'arrete au mois ou il se perime ; un taux d'un autre type ne se perime pas (`None` : sans fin).
fn fenetre(r: &TauxRecu, depuis: socle::date::Jour) -> (Mois, Option<Mois>) {
    let avant = Mois::du_jour(&depuis).precedent();
    let debut = match r.en_retour_de {
        Some(retour) => avant.max(retour.suivant()),
        None => avant,
    };
    let fin = if r.r#type.is_some_and(droit::type_taux_pas::TypeDeTauxPas::transmis) { droit::pas::fin_de_validite(r).map(|j| j.mois_civil()) } else { None };
    (debut, fin)
}
