//! VISER UN MONTANT : le taux qu'il faudrait pour qu'un engagement de la saisie coute, verse ou paie brut un montant
//! donne, ou pour qu'une de ses lignes y ajoute ce montant. La recherche refait le calcul de la saisie pour l'ecran
//! (`paies_de_la_saisie`) a chaque essai, les salaires de l'engagement (ou le seul taux de la ligne visee) multiplies par un
//! meme facteur ; rien ne s'ecrit.
//!
//! CE QU'UNE LIGNE AJOUTE A LA CARTE : la carte entiere moins la carte dont cette ligne a un taux nul, l'une et l'autre
//! calculees par le moteur ; rien ne se repartit a la main. La ligne garde ses jours et sa quantite : seul son taux change,
//! comme dans la visee.

use crate::LignePaie;

use crate::calcul::Paie;
use crate::ligne::{QuantiteDeLigne, RangDeLigne};
use crate::saisie::{Carte, RangDansLeMois, VueDuMois};
use crate::variables::VariablesDeLaCompagnie;
use droit::catalogue::Catalogues;
use droit::contexte::Contexte;
use socle::echec::Echec;
use socle::grandeurs::{NombreDeMois, Par, Brut, Coefficient, Montant, MontantUnitaire, ParUnite};
use socle::mois::Mois;

/// CE QUI SE VISE : les trois montants de la carte, le brut, le net a payer (`Paie::net_a_payer`, indemnites de frais
/// comprises) et le cout employeur (`Paie::cout_employeur`, celui du bulletin : le brut et les cotisations patronales,
/// sans les frais). Le net a payer ne compte pas les avantages en nature (R. 3243-1, 9°, la somme versee avant impot) :
/// viser un net, c'est viser l'argent verse. L'acompte, une avance et non une indemnite, reste ce qu'il est : retire du
/// net, hors du cout. Le net d'une ligne de salaire est ce net sans ses frais. La charge le dit `brut`, `net`, `cout`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Cible {
    Brut,
    Cout,
    Net,
}

/// CE QUI SE VISE EST UNE LISTE QU'UNE CHARGE LIT. Ses libelles sont ceux des montants de la carte (« Net », « Brut »,
/// « Coût employeur ») : la boite qui vise les choisit apres « de » (« Viser 428,94 € de coût employeur »).
impl socle::liste::ListeFermee for Cible {
    const TOUTES: &'static [Cible] = &[Cible::Cout, Cible::Net, Cible::Brut];

    fn code(&self) -> socle::echec::R<String> {
        socle::liste::code_ecrit(self)
    }

    fn libelle(&self) -> socle::echec::R<&'static str> {
        Ok(match self {
            Cible::Cout => "coût employeur",
            Cible::Net => "net",
            Cible::Brut => "brut",
        })
    }
}

/// CE QUE LA CARTE OFFRE DE VISER, dans l'ordre ou il s'offre (le premier est choisi d'avance) : les montants qu'elle
/// montre et que la compagnie fixe, son cout employeur, son net et son brut. Le net paye n'en est pas : il depend du taux
/// de prelevement a la source du salarie, que la compagnie ne choisit pas.
pub const DE_LA_CARTE: [Cible; 3] = [Cible::Cout, Cible::Net, Cible::Brut];

/// CE QU'UNE LIGNE OFFRE DE VISER : ce qu'elle ajoute au cout employeur et au net de la carte. Le brut d'une ligne est son
/// montant : le viser reviendrait a taper son taux.
pub const D_UNE_LIGNE: [Cible; 2] = [Cible::Cout, Cible::Net];

/// Ce qu'offre de viser la carte (`None`) ou une de ses lignes.
pub fn offertes(ligne: Option<RangDeLigne>) -> &'static [Cible] {
    match ligne {
        None => &DE_LA_CARTE,
        Some(_) => &D_UNE_LIGNE,
    }
}

/// CE QUE LA VISEE ADMET : ce que la carte, ou la ligne, offre (`offertes`).
fn admise(ligne: Option<RangDeLigne>, cible: Cible) -> bool {
    offertes(ligne).contains(&cible)
}

/// Pourquoi la recherche n'aboutit pas : un refus de la recherche elle-meme, ou le calcul de la saisie qui refuse.
#[derive(Debug, Clone)]
pub enum RefusVisee {
    Refus(Echec),
    Calcul(Echec),
}

/// Le meilleur essai : la saisie aux taux trouves, la paie de l'engagement, le montant atteint, le facteur applique aux salaires et le
/// nombre d'essais.
pub struct Visee {
    /// La saisie d'ou part la recherche, ses lignes au tarif de la convention : ce que `saisie` y change est ce que la visee
    /// fait varier. Une case vide au tarif, que la visee ne touche pas, reste vide.
    pub depart: VueDuMois,
    pub saisie: VueDuMois,
    pub paie: Paie,
    pub atteint: Montant,
    pub facteur: Coefficient,
    pub tours: usize,
}

type R<T> = Result<T, RefusVisee>;

#[track_caller]
fn refus(m: impl Into<String>) -> RefusVisee {
    RefusVisee::Refus(socle::echec::refus(m))
}

/// La finesse du facteur : bien en dessous de ce qui change un taux d'un dix-millieme d'euro.
const DECIMALES_DU_FACTEUR: u32 = 14;

/// La rubrique de la ligne, lue au jour ou la carte du mois `mois` la lit (`LignePaie::jour_de_sa_rubrique`) ; une
/// rubrique que le catalogue ne connait pas se refuse.
fn rubrique_de(catalogues: &Catalogues, ligne: &LignePaie, mois: Mois) -> socle::echec::R<droit::catalogue::Rubrique> {
    catalogues.rubrique(ligne.rubrique(), &ligne.jour_de_sa_rubrique(mois))
}

/// UNE LIGNE DE SALAIRE : son taux est une case (une ligne en unites, `LignePaie::taux_saisi`), et sa rubrique est un
/// salaire, soumis a cotisations. Un defraiement, une prime, un acompte n'en sont pas : c'est un montant, pas un taux.
fn de_salaire(ligne: &LignePaie, r: &droit::catalogue::Rubrique) -> bool {
    ligne.taux_saisi().is_some() && r.nature == droit::catalogue::NatureDeRubrique::Salaire
}

/// Un SALAIRE qui a un taux se hausse ; un defraiement, une prime, un acompte, non.
fn ligne_ajustable(catalogues: &Catalogues, ligne: &LignePaie, mois: Mois) -> socle::echec::R<bool> {
    Ok(de_salaire(ligne, &rubrique_de(catalogues, ligne, mois)?) && !sans_prix(ligne))
}

/// LES LIGNES QUI SE VISENT SEULES, de la carte `e` du mois `mois` : ses lignes de salaire qui ont une quantite et un
/// taux, celui que la carte dit ou le tarif de la convention (`carte_au_tarif`, comme la visee
/// le pose). L'apercu le dit de chaque ligne (`se_vise`), la visee d'une ligne refuse les autres : une seule regle.
pub fn lignes_qui_se_visent(ctx: &Contexte, e: &Carte, mois: Mois) -> socle::echec::R<Vec<RangDeLigne>> {
    let lignes = match crate::carte_au_tarif(ctx, e, mois)? {
        Some(neuves) => neuves,
        None => e.lignes().to_vec(),
    };
    let mut out = Vec::new();
    for (k, l) in RangDeLigne::de_chacun(&lignes) {
        let r = rubrique_de(ctx.lu.catalogues()?, l, mois)?;
        if ligne_ajustable(ctx.lu.catalogues()?, l, mois)? && !l.quantite(r.unite).is_none_or(QuantiteDeLigne::est_nul) {
            out.push(k);
        }
    }
    Ok(out)
}

/// UNE CARTE SE VISE quand la visee a de quoi faire varier : son salaire du mois, ou une ligne de salaire qui a une
/// quantite (son taux peut etre vide : il en recoit un provisoire, `provisoires`). `mois` : celui de la carte.
pub fn la_carte_se_vise(catalogues: &Catalogues, e: &Carte, mois: Mois) -> socle::echec::R<bool> {
    if e.salaire_mensuel.is_some() {
        return Ok(true);
    }
    for l in e.lignes() {
        let r = rubrique_de(catalogues, l, mois)?;
        if de_salaire(l, &r) && !l.quantite(r.unite).is_none_or(QuantiteDeLigne::est_nul) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// LE NOM D'UNE LIGNE DANS UNE PHRASE : le libelle de sa rubrique (« la ligne Cachet »), lu au jour de la carte du mois
/// `mois`. Le rang de la charge (0 pour la premiere) ne se dit jamais.
pub fn nom_de_la_ligne(catalogues: &Catalogues, e: &Carte, k: RangDeLigne, mois: Mois) -> socle::echec::R<String> {
    let l = k.dans(e.lignes()).ok_or_else(|| sans_cette_ligne(mois))?;
    Ok(rubrique_de(catalogues, l, mois)?.libelle)
}

/// Le refus d'une ligne que la carte de l'ecran de `mois` n'a plus : le mois a relire.
#[track_caller]
fn sans_cette_ligne(mois: Mois) -> socle::echec::Echec {
    crate::stock::a_relire(mois, "Cet engagement n'a pas cette ligne")
}

/// Une ligne dont le taux est une case vide.
fn taux_vide(l: &LignePaie) -> bool {
    matches!(l.taux_saisi(), Some(None))
}

fn sans_prix(l: &LignePaie) -> bool {
    l.taux_saisi().flatten().is_none_or(socle::grandeurs::MontantUnitaire::est_nul)
}

/// L'engagement de rang `i` de la saisie.
fn engagement_de(data: &mut VueDuMois, i: RangDansLeMois) -> R<&mut Carte> {
    i.dans_mut(&mut data.engagements).ok_or_else(|| refus(socle::mots!("La saisie n'a pas d'engagement de rang {}.", i)))
}

/// La ligne de rang `k` de l'engagement `e` de l'ecran de `mois`.
fn ligne_de(e: &mut Carte, k: RangDeLigne, mois: Mois) -> R<&mut LignePaie> {
    e.lignes.as_mut().and_then(|ls| k.dans_mut(ls)).ok_or_else(|| RefusVisee::Refus(sans_cette_ligne(mois)))
}

/// Une ligne de salaire SANS TAUX de l'engagement `i` recoit un taux provisoire de 1 EUR, quand rien d'autre n'y varie.
fn provisoires(catalogues: &Catalogues, data: &mut VueDuMois, i: RangDansLeMois) -> R<()> {
    let mois = data.mois;
    let e = engagement_de(data, i)?;
    let lignes = e.lignes().to_vec();
    let mut ajustable = false;
    for l in &lignes {
        ajustable |= ligne_ajustable(catalogues, l, mois).map_err(RefusVisee::Refus)?;
    }
    if e.salaire_mensuel.is_some() || ajustable {
        return Ok(());
    }
    let mut sans_taux: Vec<(usize, String, MontantUnitaire)> = Vec::new();
    for (k, ligne) in lignes.iter().enumerate() {
        let r = rubrique_de(catalogues, ligne, mois).map_err(RefusVisee::Refus)?;
        if let Some(un_euro) = ligne.quantite(r.unite).filter(|q| de_salaire(ligne, &r) && sans_prix(ligne) && !q.est_nul()).and_then(|_| r.unite.prix_d_une(Montant::UN_EURO)) {
            sans_taux.push((k, r.libelle, un_euro.dans_sa_case()));
        }
    }
    if sans_taux.len() > 1 {
        let qui = match &e.salarie {
            Some(s) => s.to_string(),
            None => "cet engagement".to_string(),
        };
        let noms: Vec<&str> = sans_taux.iter().map(|(_, l, _)| l.as_str()).collect();
        return Err(refus(socle::mots!(
            "{} : {} lignes de salaire sans taux ({}). Le montant visé ne dit pas comment le partager entre elles : saisir un taux \
             sur chacune, même approximatif, et l'ajustement gardera leurs proportions.",
            qui,
            sans_taux.len(),
            noms.join(", ")
        )));
    }
    // Une ligne sans taux a sa case du taux (`taux_saisi`).
    if let Some((k, _, un_euro)) = sans_taux.first() {
        if let Some(case) = e.lignes.as_mut().and_then(|ls| ls.get_mut(*k)).and_then(LignePaie::taux_saisi_mut) {
            *case = Some(*un_euro);
        }
    }
    Ok(())
}

/// Les cases de taux vides de l'engagement `i` se calculent a zero ; les AUTRES blocs du mois repartent comme la page
/// les enverrait d'ordinaire : sans leurs lignes incompletes.
fn sans_lignes_incompletes(data: &mut VueDuMois, i: RangDansLeMois) {
    for (j, e) in RangDansLeMois::de_chacun(data.engagements.iter_mut()) {
        let Some(ls) = e.lignes.as_mut() else { continue };
        if j == i {
            for case in ls.iter_mut().filter_map(LignePaie::taux_saisi_mut).filter(|c| c.is_none()) {
                *case = Some(MontantUnitaire::ZERO);
            }
        } else {
            ls.retain(|l| !taux_vide(l));
        }
    }
}

/// La saisie telle que la visee la calcule : ses lignes au tarif de la convention (une ligne au tarif a son taux : elle
/// n'est pas une ligne sans taux), et les lignes incompletes mises a part (`sans_lignes_incompletes`) ; `provisoires` :
/// une ligne de salaire sans taux de la carte en recoit un (`provisoires`).
fn preparee(ctx: &Contexte, data: &VueDuMois, i: RangDansLeMois, avec_provisoires: bool) -> R<VueDuMois> {
    let mut data = data.clone();
    crate::saisie_au_tarif(ctx, &mut data).map_err(RefusVisee::Calcul)?;
    if avec_provisoires {
        provisoires(ctx.lu.catalogues().map_err(RefusVisee::Refus)?, &mut data, i)?;
    }
    sans_lignes_incompletes(&mut data, i);
    Ok(data)
}

/// La paie de l'engagement `i` de la saisie `d`, calculee sur les cartes qu'elle lit (`affiches::seule`), chaque carte
/// validee avec sa paie ecrite, comme l'ecran (`etats::avec_les_paies_ecrites`).
fn paie_de(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, d: &VueDuMois, i: RangDansLeMois) -> R<Paie> {
    let (siennes, place) = crate::affiches::seule(d, i.place());
    let d = crate::etats::avec_les_paies_ecrites(&ctx.lu, &siennes).map_err(RefusVisee::Calcul)?;
    let paies = crate::charger_donnees(ctx, compagnie, &d, crate::LectureDesCartes::Saisie, &[]).map_err(RefusVisee::Calcul)?.paies;
    paies.into_iter().nth(place).ok_or_else(|| refus(socle::mots!("le calcul du mois n'a pas cette paie")))
}

/// La ligne `k` de l'engagement `i` de la saisie `data` (telle que la carte l'ecrit) se vise (`lignes_qui_se_visent`) ;
/// une autre se refuse, nommee.
fn la_ligne_se_vise(ctx: &Contexte, data: &VueDuMois, i: RangDansLeMois, k: RangDeLigne) -> R<()> {
    let e = i.dans(&data.engagements).ok_or_else(|| refus(socle::mots!("La saisie n'a pas d'engagement de rang {}.", i)))?;
    if lignes_qui_se_visent(ctx, e, data.mois).map_err(RefusVisee::Refus)?.contains(&k) {
        return Ok(());
    }
    Err(refus(socle::mots!(
        "La ligne {} ne se vise pas : seule une ligne de salaire qui a une quantité et un taux se vise. Un défraiement, une prime ou un acompte est un montant, pas un taux.",
        nom_de_la_ligne(ctx.lu.catalogues().map_err(RefusVisee::Refus)?, e, k, data.mois).map_err(RefusVisee::Refus)?
    )))
}

/// La paie de l'engagement `i` de la saisie `data` ou la ligne `k` a un taux nul : la carte sans cette ligne.
fn sans_la_ligne(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, data: &VueDuMois, i: RangDansLeMois, k: RangDeLigne) -> R<Paie> {
    let mut d = data.clone();
    let mois = d.mois;
    if let Some(case) = ligne_de(engagement_de(&mut d, i)?, k, mois)?.taux_saisi_mut() {
        *case = Some(MontantUnitaire::ZERO);
    }
    paie_de(ctx, compagnie, &d, i)
}

/// La `cible` de la paie `p`.
fn montant_de(p: &Paie, cible: Cible) -> Montant {
    match cible {
        Cible::Net => p.net_a_payer.montant(),
        Cible::Brut => p.brut.montant(),
        Cible::Cout => p.cout_employeur.montant(),
    }
}

/// La `cible` de ce qui se vise : celle de la carte, ou, quand `sans` porte la paie de la carte sans la ligne visee, ce
/// que la ligne y ajoute.
fn part(paie: &Paie, sans: Option<&Paie>, cible: Cible) -> Montant {
    let toute = montant_de(paie, cible);
    match sans {
        Some(s) => toute - montant_de(s, cible),
        None => toute,
    }
}

/// D'OU L'ON PART : chacune des `cibles` de l'engagement `i` (`ligne` : `None`, la carte ; sinon ce que cette ligne y
/// ajoute), telle que la saisie `data` la calcule aujourd'hui. Rien ne s'ecrit, aucun taux provisoire ne se pose.
pub fn depart(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, data: &VueDuMois, i: RangDansLeMois, ligne: Option<RangDeLigne>, cibles: &[Cible]) -> R<Vec<Montant>> {
    if let Some(k) = ligne {
        la_ligne_se_vise(ctx, data, i, k)?;
    }
    let data = preparee(ctx, data, i, false)?;
    let paie = paie_de(ctx, compagnie, &data, i)?;
    let sans = match ligne {
        Some(k) => Some(sans_la_ligne(ctx, compagnie, &data, i, k)?),
        None => None,
    };
    Ok(cibles.iter().map(|&c| part(&paie, sans.as_ref(), c)).collect())
}

/// CE QUE LA FACTURE CHANGE A LA CARTE, pour la ligne de frais `k` de l'engagement `i` (BOSS, frais professionnels,
/// § 120 et § 270) : la carte calculee sans facture sur aucun jour de la ligne, moins la carte qui en garde une a son
/// taux sur chacun (tout ce que la ligne paie, justifie) ; le reste de la saisie tel qu'il est.
#[derive(Debug, Clone, Copy)]
pub struct CeQueChangeLaFacture {
    /// Ce qui entre dans le brut sans la facture.
    pub brut: Montant,
    /// Ce que le salarie touche de moins en net.
    pub net: Montant,
    /// Les cotisations de la compagnie en plus (son cout employeur, brut ote).
    pub cotisations: Montant,
}

pub fn la_facture(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, data: &VueDuMois, i: RangDansLeMois, k: RangDeLigne) -> R<CeQueChangeLaFacture> {
    let data = preparee(ctx, data, i, false)?;
    let facture = |f: Option<MontantUnitaire>| -> R<Paie> {
        let mut d = data.clone();
        let mois = d.mois;
        let frais = ligne_de(engagement_de(&mut d, i)?, k, mois)?.frais_mut().ok_or_else(|| refus(socle::mots!("Seule une ligne de frais garde une facture.")))?;
        frais.facture_partout(f);
        paie_de(ctx, compagnie, &d, i)
    };
    let sans = facture(None)?;
    // Sans taux, la ligne ne paie rien, et la facture ne change rien.
    let calculee = sans.engagement.lignes.iter().filter(|x| x.marques().is_some_and(|m| m.rang == Some(k))).find_map(|x| x.frais()).ok_or_else(|| refus(socle::du_logiciel!("Le calcul du mois n'a pas cette ligne de frais.")))?;
    let taux = calculee.taux_pris();
    let avec = match taux {
        Some(t) => facture(Some(t))?,
        None => sans.clone(),
    };
    let ecart = |c: Cible| montant_de(&sans, c) - montant_de(&avec, c);
    let brut = ecart(Cible::Brut);
    Ok(CeQueChangeLaFacture { brut, net: -ecart(Cible::Net), cotisations: ecart(Cible::Cout) - brut })
}

/// Un taux de la carte (le salaire mensuel, le taux d'une ligne) multiplie par `facteur`, a la finesse `fin`, dans sa forme la plus courte : un taux se paie tel qu'il est saisi et s'imprime
/// entier (`socle::texte::euros_du_taux`), et le brut ne se regle au centime que si le taux se cherche plus fin que lui
/// (30 h et 6 h majorees de 25 %, soit 31,5 h au taux : 13,79 € donne 434,39 €, 13,7903 € donne 434,40 €).
fn mis_a_l_echelle(x: ParUnite, facteur: Coefficient, fin: Finesse) -> ParUnite {
    let hausse = x.tant_de_fois(facteur);
    match fin {
        Finesse::AuCentime => hausse.au_centime(),
        Finesse::AuDixMillieme => hausse.a_quatre_decimales(),
    }
    .courte()
}

/// A QUELLE FINESSE LA VISEE ECRIT SES TAUX : au centime, comme on les dit et comme le contrat les ecrit (« 4 cachets à
/// 170,00 € »), chaque fois que cela atteint le montant aussi bien ; au dix-millieme (`MontantUnitaire::a_quatre_decimales`)
/// sinon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Finesse {
    AuCentime,
    AuDixMillieme,
}

/// Le taux de la ligne `l` multiplie par `facteur`, si elle se hausse (`ligne_ajustable`). Rend si elle a change.
fn ligne_a_l_echelle(catalogues: &Catalogues, l: &mut LignePaie, mois: Mois, facteur: Coefficient, fin: Finesse) -> R<bool> {
    if !ligne_ajustable(catalogues, l, mois).map_err(RefusVisee::Refus)? {
        return Ok(false);
    }
    // Une ligne ajustable dit son taux dans sa case (`taux_saisi`).
    let unite = rubrique_de(catalogues, l, mois).map_err(RefusVisee::Refus)?.unite;
    let Some(Some(t)) = l.taux_saisi_mut() else { return Ok(false) };
    let Some(prix) = unite.prix(*t) else { return Ok(false) };
    *t = mis_a_l_echelle(prix, facteur, fin).dans_sa_case();
    Ok(true)
}

/// L'engagement recopie, ses salaires multiplies -- et rien d'autre ; `ligne` : celle-la seule. Rend aussi s'il y avait
/// quelque chose a multiplier.
fn a_l_echelle(catalogues: &Catalogues, e: &mut Carte, mois: Mois, ligne: Option<RangDeLigne>, facteur: Coefficient, fin: Finesse) -> R<bool> {
    if let Some(k) = ligne {
        return ligne_a_l_echelle(catalogues, ligne_de(e, k, mois)?, mois, facteur, fin);
    }
    let mut touche = false;
    if let Some(s) = e.salaire_mensuel {
        e.salaire_mensuel = mis_a_l_echelle(ParUnite::Mois(s.montant()), facteur, fin).par_mois().map(Par::<Brut, NombreDeMois>::dit);
        touche = true;
    }
    for l in e.lignes.iter_mut().flatten() {
        touche |= ligne_a_l_echelle(catalogues, l, mois, facteur, fin)?;
    }
    Ok(touche)
}

/// Les salaires de l'engagement de rang `i` de la saisie `data` (ou le seul taux de sa ligne `ligne`) qui font atteindre
/// `vise` a sa `cible` (a ce que la ligne y ajoute). Une ligne de salaire sans taux de la carte en recoit un provisoire.
/// LA RECHERCHE : un salaire trop bas, un salaire trop haut, et l'on essaie le milieu, jusqu'a ce qu'aucun taux ne tienne
/// plus entre les deux. Le meilleur essai gagne : a egale distance, celui qui ne depasse pas, puis celui dont les taux se
/// disent au centime (`Finesse`).
pub fn viser(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, data: &VueDuMois, i: RangDansLeMois, ligne: Option<RangDeLigne>, cible: Cible, vise: Montant) -> R<Visee> {
    if !admise(ligne, cible) {
        let mut offertes = Vec::new();
        for c in self::offertes(ligne) {
            offertes.push(format!("{} ({})", socle::liste::ListeFermee::libelle(c).map_err(RefusVisee::Refus)?, socle::liste::ListeFermee::code(c).map_err(RefusVisee::Refus)?));
        }
        return Err(refus(socle::mots!("Une ligne se vise par ce qu'elle ajoute à la carte : choisir {}.", offertes.join(" ou "))));
    }
    // Le nom de la ligne visee, pour les phrases ; une ligne qui ne se vise pas se refuse.
    let nom = match ligne {
        Some(k) => {
            la_ligne_se_vise(ctx, data, i, k)?;
            let e = i.dans(&data.engagements).ok_or_else(|| refus(socle::mots!("La saisie n'a pas d'engagement de rang {}.", i)))?;
            Some(nom_de_la_ligne(ctx.lu.catalogues().map_err(RefusVisee::Refus)?, e, k, data.mois).map_err(RefusVisee::Refus)?)
        }
        None => None,
    };
    let mois = data.mois;
    let mut data = preparee(ctx, data, i, ligne.is_none())?;
    engagement_de(&mut data, i)?.cout_vise = None;
    let sans = match ligne {
        Some(k) => Some(sans_la_ligne(ctx, compagnie, &data, i, k)?),
        None => None,
    };
    // La saisie aux salaires multiplies, puis ce qu'elle paie.
    let saisie_a = |facteur: Coefficient, fin: Finesse| -> R<VueDuMois> {
        let mut d = data.clone();
        if !a_l_echelle(ctx.lu.catalogues().map_err(RefusVisee::Refus)?, engagement_de(&mut d, i)?, mois, ligne, facteur, fin)? {
            return Err(refus(
                socle::mots!("Rien à ajuster : cet engagement ne porte aucune ligne de salaire avec une quantité. Un défraiement, une prime ou un \
                 acompte ne se recalcule pas depuis une enveloppe -- c'est un montant, pas un taux. Poser d'abord une ligne de paie \
                 (cachet, service, heure, journée...) avec sa quantité ; le taux, lui, peut rester vide."),
            ));
        }
        Ok(d)
    };
    let atteint_par = |d: &VueDuMois| -> R<(Paie, Montant)> {
        let paie = paie_de(ctx, compagnie, d, i)?;
        let atteint = part(&paie, sans.as_ref(), cible);
        Ok((paie, atteint))
    };
    let quoi = match (&nom, cible) {
        (Some(n), _) => format!("La ligne {} ajoute", n),
        (None, Cible::Cout) => "Cet engagement coûte".to_string(),
        (None, Cible::Net | Cible::Brut) => "Cet engagement paie".to_string(),
    };
    let rang_essai = |atteint: Montant| ((atteint - vise).abs(), atteint > vise);
    let mut meilleur: Option<Visee> = None;
    let mut tours = 0;
    let mut essai = |facteur: Coefficient, d: &VueDuMois| -> R<Montant> {
        let (paie, atteint) = atteint_par(d)?;
        tours += 1;
        if meilleur.as_ref().is_none_or(|m| rang_essai(atteint) < rang_essai(m.atteint)) {
            meilleur = Some(Visee { depart: data.clone(), saisie: d.clone(), paie, atteint, facteur, tours });
        }
        Ok(atteint)
    };

    // Trop bas : sans salaire. Trop haut : le salaire de la carte, double tant qu'il ne suffit pas.
    let (mut bas, mut saisie_basse) = (Coefficient::ZERO, saisie_a(Coefficient::ZERO, Finesse::AuDixMillieme)?);
    let sans_salaire = essai(bas, &saisie_basse)?;
    if sans_salaire >= vise {
        return Err(refus(socle::mots!(
            "{} déjà {} sans aucun salaire, par ses autres lignes : viser davantage, ou baisser ces lignes.",
            quoi,
            socle::texte::euros(sans_salaire)
        )));
    }
    let (mut haut, mut saisie_haute) = (Coefficient::UN, saisie_a(Coefficient::UN, Finesse::AuDixMillieme)?);
    let mut atteint = essai(haut, &saisie_haute)?;
    while atteint < vise {
        (bas, saisie_basse) = (haut, saisie_haute);
        haut += bas;
        saisie_haute = saisie_a(haut, Finesse::AuDixMillieme)?;
        let double = essai(haut, &saisie_haute)?;
        if double <= atteint {
            return Err(refus(socle::mots!(
                "{} {}, et un salaire plus haut n'y change rien : il n'y a pas de taux à faire varier. Poser d'abord une quantité et un taux, puis viser le total.",
                quoi,
                socle::texte::euros(double)
            )));
        }
        atteint = double;
    }
    // Le milieu remplace le cote ou il tombe.
    while atteint != vise {
        let milieu = bas.milieu(haut).a_decimales(DECIMALES_DU_FACTEUR);
        if milieu == bas || milieu == haut {
            break;
        }
        let d = saisie_a(milieu, Finesse::AuDixMillieme)?;
        // Les memes taux que l'un des deux cotes : il est deja calcule.
        if d == saisie_basse {
            bas = milieu;
            continue;
        }
        if d == saisie_haute {
            haut = milieu;
            continue;
        }
        atteint = essai(milieu, &d)?;
        if atteint < vise {
            (bas, saisie_basse) = (milieu, d);
        } else {
            (haut, saisie_haute) = (milieu, d);
        }
    }
    let fin = meilleur.ok_or_else(|| refus(socle::mots!("aucun essai")))?;
    // Les memes taux au centime, s'ils atteignent le montant aussi bien : 170 € plutot que 169,9992 €.
    let saisie = saisie_a(fin.facteur, Finesse::AuCentime)?;
    let (paie, atteint) = atteint_par(&saisie)?;
    let fin = match rang_essai(atteint) <= rang_essai(fin.atteint) {
        true => Visee { saisie, paie, atteint, ..fin },
        false => fin,
    };
    if cible != Cible::Cout {
        return Ok(fin);
    }
    let de_la_carte = vise + sans.as_ref().map(|p| p.cout_employeur.montant()).into_iter().sum::<Montant>();
    let mut saisie = fin.saisie.clone();
    engagement_de(&mut saisie, i)?.cout_vise = Some(de_la_carte);
    let (paie, atteint) = atteint_par(&saisie)?;
    // Un cout qu'aucun salaire ne donne ne se garde pas sur la carte : le plus proche reste, et l'ecart se dit.
    Ok(match atteint == vise {
        true => Visee { saisie, paie, atteint, ..fin },
        false => fin,
    })
}
