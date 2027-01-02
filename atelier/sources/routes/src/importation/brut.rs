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
    #[derive(Debug)]
    pub(crate) struct ChargeBrut {
        pub(crate) salarie: IdSalarie = legendes::SALARIE,
        pub(crate) mois: Mois = legendes::MOIS,
        pub(crate) paie: CleDePaieVersee = dit("Paie reprise", "ce qui la reconnaît, tel que le geste de sa ligne le porte"),
        /// Le brut, un nombre, ou tel que la personne l'a tape (« 1 850,00 »), converti a la porte (`Charge::lire`).
        pub(crate) brut: Option<socle::grandeurs::Montant> = dit("Salaire brut", "le salaire brut écrit sur les papiers de la compagnie"),
        #[serde(default, deserialize_with = "crate::declaration::ou_videe")]
        pub(crate) base_csg: Option<Option<socle::grandeurs::Montant>> = dit("Base de la CSG", "la base de la CSG écrite sur les papiers de la compagnie ; vide : la taxe sur les salaires compte le brut"),
        #[serde(default, deserialize_with = "crate::declaration::ou_videe")]
        pub(crate) base_cotisations: Option<Option<socle::grandeurs::Montant>> = dit("Base des cotisations", "la base des cotisations après la déduction pour frais, écrite sur les papiers de la compagnie ; vide : elle se calcule"),
    }
}

/// Ce qui designe la paie dont la ligne demande le brut, a la charge du geste qui l'enregistre.
#[derive(Debug, Clone, serde::Serialize)]
pub(crate) struct PaieDesignee {
    pub(crate) salarie: IdSalarie,
    pub(crate) mois: Mois,
    pub(crate) paie: CleDePaieVersee,
}

/// LE GESTE QUI DONNE OU CHANGE LE BRUT D'UNE PAIE REPRISE (`importation-brut`) : sa charge designe la paie ; sa boite,
/// la case du brut, avec celui que la compagnie a deja donne.
pub(crate) type GesteDuBrut = crate::imprevus::GesteDeRoute<PaieDesignee>;

/// Le bouton d'une paie reprise dont la compagnie a deja donne le brut.
const CHANGER_LE_BRUT: crate::catalogue::Affiche = crate::catalogue::Affiche::new("Changer le salaire brut");
const DIRE_SES_BASES: crate::catalogue::Affiche = crate::catalogue::Affiche::new("Taper ses bases");

#[derive(Debug, serde::Serialize)]
pub(crate) struct BrutADire {
    pub(crate) salarie: IdSalarie,
    pub(crate) nom: String,
    pub(crate) mois: Mois,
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

pub(crate) fn a_dire(ctx: &Contexte) -> R<Vec<BrutADire>> {
    let mut out = Vec::new();
    let a_declarer = ctx.aujourdhui.mois_civil().precedent();
    let annee_ouverte = a_declarer.annee();
    // Les DSN du debut de l'annee lisent encore les paies de l'annee d'avant (`declarations::dsn::assiettes_de_l_annee`).
    let relue = a_declarer <= annee_ouverte.mois(droit::grammaire::calculs()?.mesures.declarations_de_l_annee.solde_de_la_taxe_d_apprentissage.mois);
    let annee_relue = if relue { annee_ouverte.precedente()? } else { annee_ouverte };
    let taxe_due = matches!(documents::taxe_sur_les_salaires::taxe_sur_les_salaires_de_la_fiche(&ctx.entreprise), Ok(Some(_)));
    for i in engagement::importe::tous(&ctx.lu)? {
        // Un engagement importe porte toujours son salarie.
        let Some(salarie) = i.objet().carte().salarie.clone() else { continue };
        for (mois, p) in i.paies() {
            let (mut cases, mut dits) = (Vec::new(), Vec::new());
            let mut bouton = DIRE_SES_BASES;
            if p.brut.is_none() {
                bouton = if p.brut_dit.is_some() { CHANGER_LE_BRUT } else { crate::catalogue::Affiche::new(engagement::importe::DONNER_LE_BRUT) };
                dits.push(match p.brut_dit {
                    None => "elle ne dit pas son salaire brut".to_string(),
                    Some(b) => format!("salaire brut donné, {}", socle::texte::euros(b)),
                });
                cases.push(crate::declaration::case!(ChargeBrut, brut).chiffree(p.brut_dit));
            }
            let ouverte = mois.annee() >= annee_ouverte;
            if ouverte && taxe_due && (p.base_csg_dite.is_some() || p.base_csg_lue()?.is_none()) {
                dits.push(match p.base_csg_dite {
                    None => "elle ne dit pas la base de la CSG, et la taxe sur les salaires compte son brut".to_string(),
                    Some(b) => format!("base de la CSG donnée, {}", socle::texte::euros(b)),
                });
                cases.push(crate::declaration::case!(ChargeBrut, base_csg).chiffree(p.base_csg_dite).qui_se_vide());
            }
            if mois.annee() >= annee_relue && p.abattement.is_some() && (p.base_cotisations_dite.is_some() || p.base_cotisations_lue().is_none()) {
                dits.push(match (p.base_cotisations_dite, socle::echec::de_cote(i.brut_abattu(ctx, *mois, p))?.flatten()) {
                    (Some(b), _) => format!("base des cotisations donnée, {}", socle::texte::euros(b)),
                    (None, Some(b)) => format!("base des cotisations calculée, {} ; s'il manque des paies de l'année, tapez celle de son bulletin", socle::texte::euros(b)),
                    (None, None) => "elle ne dit pas la base de ses cotisations".to_string(),
                });
                cases.push(crate::declaration::case!(ChargeBrut, base_cotisations).chiffree(p.base_cotisations_dite).qui_se_vide());
            }
            if cases.is_empty() {
                continue;
            }
            let dit = format!("La paie {}, {} : {}.", socle::texte::de(&mois.libelle(Graphie::Accentuee)), lue_sur(p), dits.join(" ; "));
            let geste = GesteDuBrut::de(crate::catalogue::Route::ImportationBrut, PaieDesignee { salarie: salarie.clone(), mois: *mois, paie: p.contrat.clone() }, bouton).saisissant(cases);
            out.push(BrutADire { nom: super::nature::nom_du_salarie(&ctx.racine, &salarie)?, salarie: salarie.clone(), mois: *mois, dit, enregistrer: geste });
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
    fn phrase(&self) -> Option<&socle::texte::Phrase> {
        Some(&self.phrase)
    }
}

/// `importation-brut` : le brut que la compagnie dit de la paie reprise que la charge designe
/// (`engagement::importe::dire_le_brut`).
pub(crate) fn dire(ctx: &Contexte, charge: &ChargeBrut) -> R<BrutDonne> {
    let dits = engagement::importe::ChiffresDits { brut: charge.brut.map(socle::grandeurs::Brut::dit), base_csg: charge.base_csg.map(|b| b.map(socle::grandeurs::AssietteDeLaCsg::dit)), base_cotisations: charge.base_cotisations };
    let sort = engagement::importe::dire_le_brut(&ctx.lu, &charge.salarie, charge.mois, &charge.paie, dits)?;
    let nom = super::nature::nom_du_salarie(&ctx.racine, &charge.salarie)?;
    let mois = charge.mois.libelle(Graphie::Accentuee);
    let phrase = match sort {
        SortDuBrut::Ecrit => socle::phrase!("Paie {} de {} : c'est enregistré.", socle::texte::de(&mois), nom),
        SortDuBrut::DejaDit => socle::phrase!("Rien ne change : la paie {} de {} le dit déjà ainsi.", socle::texte::de(&mois), nom),
    };
    Ok(BrutDonne { phrase, a_dire: a_dire(ctx)?, couleur: socle::ecran::couleur_de_l_etat(socle::ecran::EtatDEcran::Fait) })
}
