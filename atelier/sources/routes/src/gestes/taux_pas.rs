//! L'ECRITURE DES TAUX DE PAS RECUS (`droit::pas::TauxRecu`, chacun avec la cle de la fiche de son salarie) : chacun
//! s'ecrit dans la fiche de son salarie (`routes::fiches::poser_taux_recu`). `droit::pas` les lit ; les chapitres
//! ecrits de son salarie se rouvrent (`engagement::etats::rouvrir`), dans la meme marche : le taux qui vaut est celui
//! du jour du paiement, et la paie d'un mois peut se payer le mois suivant, donc la reouverture part du mois d'avant
//! celui ou il vaut. Un taux deja recu rouvre aussi : si la reouverture a echoue la fois d'avant, le meme taux renvoye la
//! refait.

use droit::contexte::{Contexte, IdSalarie};
use droit::pas::TauxRecu;
use socle::echec::Echec;

/// Ecrit des taux recus ; rend les changements lisibles (`CLE : ...`). Chacun s'ecrit a sa date d'effet
/// (`droit::pas::date_d_effet`). Un taux deja recu (meme identifiant, meme taux, meme instant) ne s'ecrit pas deux fois.
/// Les chapitres ecrits du salarie d'un taux ecrit se rouvrent ensuite, une fois, du mois d'avant celui de la plus tot
/// de ses dates d'effet (`engagement::etats::rouvrir`), dans un brouillon : un echec n'ecrit aucun chapitre, et le taux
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
    let mut a_rouvrir: std::collections::BTreeMap<&IdSalarie, socle::mois::Mois> = std::collections::BTreeMap::new();
    for (cle, r) in releves {
        let mad = r.mise_a_disposition();
        let depuis = droit::pas::date_d_effet(mad, r.en_retour_de);
        let m = socle::mois::Mois::du_jour(&depuis).precedent();
        a_rouvrir.entry(cle).and_modify(|d| *d = (*d).min(m)).or_insert(m);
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
        for (cle, depuis) in a_rouvrir {
            engagement::etats::rouvrir(&relu, &compagnie, cle, depuis, &departs)?;
        }
    }
    Ok(())
}
