//! LE SALAIRE BRUT D'UNE PAIE REPRISE QUE SES PIECES TAISENT. Une paie reprise d'un ancien logiciel (une DSN deposee,
//! un bulletin) dit d'ordinaire son brut ; quand ses pieces le taisent, les montants de l'annee qui le lisent (la taxe
//! sur les salaires et la PEEC de la DSN de decembre, la taxe d'apprentissage du solde d'avril et de la contribution
//! supplementaire de mars) ne se comptent pas sans lui, et le refusent en nommant ce geste
//! (`engagement::importe::OU_DONNER_LE_BRUT`). Une seule case, « Salaire brut » : ce qui est ecrit sur les papiers de la
//! compagnie. Ce que ces montants lisent d'autre (l'assiette de la CSG, la base 03, l'assiette de la taxe
//! d'apprentissage) ne se demande pas : quand les pieces le taisent, le moteur le tire du brut par le texte
//! (`documents::taxe_sur_les_salaires::assiette_d_une_reprise`, `engagement::etats::ChiffresDUneReprise::assiette_peec`,
//! `declarations::dsn::assiettes_de_l_annee`).
//!
//! - `a_dire` : une ligne par paie reprise dont ni les pieces ni la compagnie ne disent le brut, avec son geste ;
//!   `importation-etat` les rend dans le bloc des natures a dire (Configuration, « Reprendre l'historique ») ;
//! - la route `importation-brut` `{"salarie", "mois", "paie", "brut"}` : le brut s'ecrit a cote de ce que les pieces
//!   disent, jamais dedans (`engagement::importe::dire_le_brut`).

use droit::contexte::{Contexte, IdSalarie};
use engagement::importe::{CleDePaieVersee, SortDuBrut};
use socle::echec::R;
use socle::mois::{Graphie, Mois};

use crate::catalogue::Forme;
use crate::declaration::{charge, dit, legendes, ParSaForme, ValeurDeLaCharge};

/// Dans une charge, ce qui reconnait une paie reprise se dit de l'objet qu'elle ecrit (`{"dsn": "<numero>"}`,
/// `{"bulletin": "<numero imprime>"}`, `{"copie": {"fichier", "page"}}`), tel que le geste de sa ligne le porte.
impl ValeurDeLaCharge<ParSaForme> for CleDePaieVersee {
    const FORME: Forme = Forme::Objet;
}

charge! {
    /// La charge d'`importation-brut` : la paie reprise (son salarie, son mois, ce qui la reconnait) et son brut.
    #[derive(Debug)]
    pub(crate) struct ChargeBrut {
        pub(crate) salarie: IdSalarie = legendes::SALARIE,
        pub(crate) mois: Mois = legendes::MOIS,
        pub(crate) paie: CleDePaieVersee = dit("Paie reprise", "ce qui la reconnaît, tel que le geste de sa ligne le porte"),
        /// Le brut, un nombre, ou tel que la personne l'a tape (« 1 850,00 »), converti a la porte (`Charge::lire`).
        pub(crate) brut: socle::grandeurs::Montant = dit("Salaire brut", "le salaire brut écrit sur les papiers de la compagnie"),
    }
}

/// Ce qui designe la paie dont la ligne demande le brut, a la charge du geste qui l'enregistre.
#[derive(Debug, Clone, serde::Serialize)]
pub(crate) struct PaieDesignee {
    salarie: IdSalarie,
    mois: Mois,
    paie: CleDePaieVersee,
}

/// LE GESTE QUI DONNE LE BRUT D'UNE PAIE REPRISE (`importation-brut`) : sa charge designe la paie ; sa boite, la case du
/// brut.
pub(crate) type GesteDuBrut = crate::imprevus::GesteDeRoute<PaieDesignee>;

/// Une paie reprise dont ni les pieces ni la compagnie ne disent le brut, et ce que la page en dit.
#[derive(Debug, serde::Serialize)]
pub(crate) struct BrutADire {
    pub(crate) salarie: IdSalarie,
    pub(crate) nom: String,
    pub(crate) mois: Mois,
    /// « La paie de mars 2025, lue sur son bulletin, ne dit pas son salaire brut. »
    pub(crate) dit: String,
    pub(crate) enregistrer: GesteDuBrut,
}

/// Les pieces qu'une paie reprise a lues, telles qu'une phrase les nomme : sa DSN deposee (ce qui la reconnait en est
/// une), son bulletin, ou les deux.
fn lue_sur(p: &engagement::importe::PaieVersee) -> &'static str {
    match (p.contrat.numero_declare().is_some(), p.bulletin.is_some()) {
        (true, true) => "lue sur sa DSN et son bulletin",
        (true, false) => "lue sur sa DSN",
        (false, _) => "lue sur son bulletin",
    }
}

/// LES PAIES REPRISES DONT NI LES PIECES NI LA COMPAGNIE NE DISENT LE BRUT (`PaieVersee::brut_lu`), une ligne chacune,
/// dans l'ordre des engagements importes puis des mois, avec le geste qui le donne.
pub(crate) fn a_dire(ctx: &Contexte) -> R<Vec<BrutADire>> {
    let mut out = Vec::new();
    for i in engagement::importe::tous(&ctx.racine)? {
        // Un engagement importe porte toujours son salarie.
        let Some(salarie) = i.objet().carte().salarie.clone() else { continue };
        for (mois, p) in i.paies().iter().filter(|(_, p)| p.brut_lu().is_none()) {
            let geste = GesteDuBrut::avec_cases(
                crate::catalogue::Route::ImportationBrut,
                PaieDesignee { salarie: salarie.clone(), mois: *mois, paie: p.contrat.clone() },
                crate::catalogue::Affiche::new(engagement::importe::DONNER_LE_BRUT),
                vec![crate::declaration::cle!(ChargeBrut, brut)],
                crate::imprevus::ValeursDeDepart::default(),
                crate::imprevus::ChoixDesCases::default(),
            )
            .disant(vec![crate::ouverture::aide("import_brut")?.to_string()]);
            out.push(BrutADire {
                nom: super::nature::nom_du_salarie(&ctx.racine, &salarie)?,
                salarie: salarie.clone(),
                mois: *mois,
                dit: format!("La paie de {}, {}, ne dit pas son salaire brut.", mois.libelle(Graphie::Accentuee), lue_sur(p)),
                enregistrer: geste,
            });
        }
    }
    Ok(out)
}

/// Ce qu'`importation-brut` rend : ce que l'ecran en dit, et les paies dont le brut reste a dire.
#[derive(Debug, serde::Serialize)]
pub(crate) struct BrutDonne {
    pub(crate) phrase: socle::texte::Phrase,
    pub(crate) a_dire: Vec<BrutADire>,
    pub(crate) couleur: &'static str,
}

impl crate::enveloppe::Dite for BrutDonne {
    fn phrase(&self) -> &socle::texte::Phrase {
        &self.phrase
    }
}

/// `importation-brut` : le brut que la compagnie dit de la paie reprise que la charge designe
/// (`engagement::importe::dire_le_brut`).
pub(crate) fn dire(ctx: &Contexte, charge: &ChargeBrut) -> R<BrutDonne> {
    let sort = engagement::importe::dire_le_brut(&ctx.racine, &charge.salarie, charge.mois, &charge.paie, charge.brut)?;
    let nom = super::nature::nom_du_salarie(&ctx.racine, &charge.salarie)?;
    let mois = charge.mois.libelle(Graphie::Accentuee);
    let phrase = match sort {
        SortDuBrut::Ecrit => socle::phrase!("Salaire brut de la paie de {} de {} enregistré : {} €.", mois, nom, socle::grandeurs::ecrit::sans_zero::dit(charge.brut)),
        SortDuBrut::DejaDit => socle::phrase!("Rien ne change : la paie de {} de {} dit déjà ce salaire brut.", mois, nom),
    };
    Ok(BrutDonne { phrase, a_dire: a_dire(ctx)?, couleur: socle::ecran::couleur_de_l_etat(socle::ecran::EtatDEcran::Fait) })
}
