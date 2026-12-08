//! L'ECRITURE DES TAUX DE PAS RECUS (`droit::pas::TauxRecu`, chacun avec la cle de la fiche de son salarie) : chacun
//! s'ecrit dans la fiche de son salarie (`routes::fiches::poser_taux_recu`). `droit::pas` les lit ; les chapitres
//! ecrits de son salarie se rouvrent, du mois ou il vaut (`engagement::etats::rouvrir`), dans le geste qui l'ecrit :
//! une paie payee avant ce jour garde son prelevement, puisque le taux qui vaut est celui du jour de son paiement.

use droit::contexte::{Contexte, IdSalarie};
use droit::pas::TauxRecu;
use socle::echec::Echec;

/// Ecrit des taux recus ; rend les changements lisibles (`CLE : ...`). Chacun s'ecrit a sa date d'effet
/// (`droit::pas::date_d_effet`). Un taux deja recu (meme identifiant, meme taux, meme instant) ne s'ecrit pas deux fois.
/// Les chapitres ecrits du salarie d'un taux ecrit se rouvrent ensuite, une fois, du mois de la plus tot de ses dates
/// d'effet (`engagement::etats::rouvrir`).
pub fn enregistrer(ctx: &Contexte, releves: &[(IdSalarie, TauxRecu)], source: &str) -> Result<Vec<String>, Echec> {
    let mut changements = Vec::new();
    let mut ecrits: Vec<(&IdSalarie, &TauxRecu)> = Vec::new();
    let mut a_rouvrir: std::collections::BTreeMap<&IdSalarie, socle::mois::Mois> = std::collections::BTreeMap::new();
    for (cle, r) in releves {
        let mad = r.mise_a_disposition();
        let depuis = droit::pas::date_d_effet(mad, r.en_retour_de);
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
        let m = socle::mois::Mois::du_jour(&depuis);
        a_rouvrir.entry(cle).and_modify(|d| *d = (*d).min(m)).or_insert(m);
    }
    if !a_rouvrir.is_empty() {
        let relu = mur::relu(ctx)?;
        let compagnie = engagement::variables::variables_de_la_compagnie(&relu.lu);
        let departs = envois::journal::lu(&relu.racine)?.departs;
        for (cle, depuis) in a_rouvrir {
            engagement::etats::rouvrir(&relu, &compagnie, cle, depuis, &departs)?;
        }
    }
    Ok(changements)
}
