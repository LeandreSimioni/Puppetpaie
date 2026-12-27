//! La contribution supplementaire a l'apprentissage (CSA) : la declaration annuelle que la DSN de mars N+1
//! porte, sur l'etablissement principal, au titre de l'annee N.
//!
//! LES TEXTES (deposes ; les lignes citees sont celles des fichiers) :
//! - C. trav. L. 6242-1 (`atelier/reference/sources/code-du-travail/articles-20261013.md`) : due par les entreprises d'au
//!   moins 250 salaries redevables de la taxe d'apprentissage dont le quotient « de l'effectif annuel salarie » des
//!   alternants (apprentissage, professionnalisation, CDI a leur suite, CIFRE) « par l'effectif total » est inferieur a
//!   5 % (I) ; exoneree si ce quotient atteint 3 % et que cet effectif « a progressé d'au moins 10 % par rapport à
//!   l'année précédente » (II) ; assise sur l'assiette de la taxe d'apprentissage (III) ; taux 0,4 % sous 1 % (0,6 %
//!   « lorsque l'effectif salarié annuel excède deux mille salariés »), 0,2 % de 1 a 2 %, 0,1 % de 2 a 3 %, 0,05 % de 3 a
//!   5 % (IV) ; l'effectif de L. 130-1 CSS, apprecie sur l'annee au titre de laquelle elle est due, la regle de
//!   franchissement de son II comprise (V) ; 52 % de ces taux pour les etablissements d'Alsace-Moselle (VI) ; le montant
//!   et l'assiette arrondis selon L. 133-10 CSS (VII) ; un « versement unique » avec les cotisations de la periode de
//!   mars de l'annee suivante (VIII).
//! - Fiche net-entreprises 2588 et 2963 (`atelier/reference/sources/net-entreprises-base-connaissances/`) : la DSN de mars
//!   N+1, « sur un seul établissement », un bloc S21.G00.82 de code 079 (montant ; 82.003 et 82.004 du 01/01 au 31/12 de
//!   N ; 82.005 le SIRET de l'Urssaf) et le CTP au bloc 23 ; l'exoneration, un bloc 82 de code 080 a 0.00.
//! - Guide Urssaf des contributions de formation et d'apprentissage du 12/03/2026
//!   (`atelier/reference/sources/majoration-caisses-conges/urssaf-guide-contributions-formation-apprentissage-20260312.txt`,
//!   l. 2441-2463) : « Le montant déclaré correspond au montant dû par l'entreprise pour l'ensemble de ses
//!   établissements » ; « Sur le CTP 998, en bloc « Cotisation agrégée - S21.G00.23.004 » » ; « Le CTP 998 a un taux à
//!   100% » (la table des CTP livree le dit aussi : `logiciel/donnees/urssaf-codes-types-personnel.csv`).
//! - Fiche net-entreprises 2624 (`net-entreprises-fiche2624-crm-effectifs-20250429.txt`) : les effectifs que l'Urssaf
//!   calcule et renvoie en compte rendu metier de nature 118 (« Début mars : pour la remontée des effectifs EMA CSA et
//!   CSA CFIP ») : A01 l'effectif moyen annuel standard, A05 celui des contrats favorisant l'insertion professionnelle
//!   (le numerateur), A07 celui « de détermination du taux d'alternants » (le denominateur). Le moteur les ecrit dans
//!   `config/effectifs.json` (`releve_retours::reconstruire_effectifs`) ; ils ne se saisissent pas (regle 1).
//!
//! CE QUI SE LIT, ET D'OU : l'effectif d'assujettissement (250) et celui des 2 000 salaries, A01 avec la regle des cinq
//! ans (`EffectifsParAnnee`), comme le bloc 44 de decembre (`assujettissement::blocs`) ; le quotient, A05 / A07 de l'annee N ; la
//! progression, A05 de N contre A05 de N-1 ; l'assiette, celle de la taxe d'apprentissage que les DSN de N declarent, tiree
//! des paies declarees (`dsn::assiettes_de_l_annee` ; CTP 992, et 993 pour l'Alsace-Moselle), etablissement par
//! etablissement, comme le solde de la taxe d'avril (`dsn::solde_taxe_apprentissage`). Ce qui manque refuse, en disant quoi.
//!
//! INFERENCES : l'assiette des etablissements d'Alsace-Moselle est celle de leur CTP 993 ; la
//! « progression d'au moins 10 % » compare A05 de N a A05 de N-1 (le guide Urssaf, l. 2431-2433, la calcule ainsi :
//! « [(17-15) x 100] / 15 ») ; l'effectif qui « excède deux mille » suit, comme celui des 250, la regle de
//! franchissement de L. 130-1, II (L. 6242-1, V, le dit des deux seuils).

use droit::avis::Avis;
use droit::contexte::{Contexte, FichierEffectifs, TypeDeParametreNeores};
use droit::cotisation_etablissement::CotisationDEtablissement;
use droit::{detail, dit};
use socle::texte::{euros, pourcent, virgule};
use socle::echec::R;
use socle::grandeurs::{Coefficient, Effectif, Montant, Taux};
use socle::mois::Annee;

const MOIS_DE_DECLARATION: u32 = 3;
pub const CODE_CONTRIBUTION: CotisationDEtablissement = CotisationDEtablissement::Csa;
pub const CODE_EXONERATION: CotisationDEtablissement = CotisationDEtablissement::ExonerationCsa;
pub const CTP: droit::organismes::CodeCtp = droit::organismes::CodeCtp::du_moteur("998");
/// « au moins deux cent cinquante salaries » (L. 6242-1, I) : la DSN de mars et le bloc 44 de decembre le lisent ici.
pub const SEUIL: Effectif = Effectif::personnes(250);
const SEUIL_DEUX_MILLE: Effectif = Effectif::personnes(2000);

/// Le quotient tel qu'une phrase le dit : en pourcent, a trois decimales au plus, la moitie au pair (« 2.5 » %).
fn en_pourcent(q: Coefficient) -> Taux {
    q.en_taux().au_pair(3)
}
const CODE_ALTERNANTS: TypeDeParametreNeores = TypeDeParametreNeores::EffectifCsaCfip;
const CODE_DENOMINATEUR: TypeDeParametreNeores = TypeDeParametreNeores::EffectifCsa;

/// Ce que la DSN de mars porte pour un millesime.
#[derive(Clone, Debug)]
pub struct Csa {
    pub millesime: Annee,
    /// « 079 » (la contribution) ou « 080 » (l'exoneration, a 0.00).
    pub code: CotisationDEtablissement,
    /// Le montant, a l'euro (L. 6242-1, VII).
    pub montant: Montant,
    /// Le quotient A05 / A07 : un rapport d'effectifs.
    pub quotient: Coefficient,
    /// Le taux applique, en pourcentage (zero pour l'exoneration).
    pub taux: Taux,
    /// Les assiettes de la taxe d'apprentissage declarees pour N : hors et en Alsace-Moselle.
    pub assiette: Montant,
    pub assiette_alsace_moselle: Montant,
}

impl Csa {
    /// Le bloc S21.G00.82 : (code, montant).
    pub fn bloc_82(&self) -> (CotisationDEtablissement, Montant) {
        (self.code, self.montant)
    }

    /// Ce qu'elle ajoute au bordereau Urssaf : le CTP 998 « en montant » (taux de 100 %), rien pour l'exoneration.
    pub fn bordereau(&self) -> Option<(droit::organismes::CodeCtp, Montant)> {
        (self.code == CODE_CONTRIBUTION && !self.montant.est_nul()).then_some((CTP, self.montant))
    }

    /// La phrase que `produire` dit au mois de mars.
    pub fn avis(&self) -> R<Avis> {
        let (phrase, detail) = if self.code == CODE_EXONERATION {
            (
                dit!("Contribution supplémentaire à l'apprentissage {} : vous en êtes exonéré.", self.millesime),
                detail!("Alternants : {} % de l'effectif. Déclarée en code 080 à 0.00.", virgule(en_pourcent(self.quotient))),
            )
        } else {
            let detail = detail!(
                "Alternants : {} % de l'effectif ; taux {} sur {} d'assiette de la taxe d'apprentissage{}.",
                virgule(en_pourcent(self.quotient)),
                pourcent(self.taux),
                euros(self.assiette + self.assiette_alsace_moselle),
                if self.assiette_alsace_moselle.est_nul() {
                    String::new()
                } else {
                    format!(", dont {} en Alsace-Moselle à 52 % du taux", euros(self.assiette_alsace_moselle))
                }
            );
            (dit!("Contribution supplémentaire à l'apprentissage {} : {}.", self.millesime, euros(self.montant)), detail)
        };
        Ok(Avis::info(phrase, &droit::avis::textes()?.contribution_supplementaire_a_l_apprentissage).en_detail(detail))
    }
}

/// Le taux de L. 6242-1, IV, en pourcentage, pour un quotient sous 5 % ; `None` a 5 % et plus. Le quotient est un
/// rapport d'effectifs (A05 / A07), que le texte compare a des pourcentages ; le taux s'applique a l'assiette.
pub fn taux(quotient: Coefficient, plus_de_deux_mille: bool) -> Option<Taux> {
    let p = |n| Taux::points(n).en_coefficient();
    if quotient < p(1) {
        Some(if plus_de_deux_mille { Taux::centiemes_de_point(60) } else { Taux::centiemes_de_point(40) })
    } else if quotient < p(2) {
        Some(Taux::centiemes_de_point(20))
    } else if quotient < p(3) {
        Some(Taux::centiemes_de_point(10))
    } else if quotient < p(5) {
        Some(Taux::centiemes_de_point(5))
    } else {
        None
    }
}

/// La valeur d'un code du CRM 118 pour une annee (`config/effectifs.json`, `Contexte::effectifs_ecrits` : sans
/// fichier, aucun effectif), ou `None`.
pub(crate) fn effectif_du_118(effectifs: Option<&FichierEffectifs>, annee: Annee, code: TypeDeParametreNeores) -> Option<Effectif> {
    effectifs.and_then(|e| e.du_118(annee, code))
}

/// L'effectif « excède deux mille salariés » pour l'annee N : au-dessus les cinq annees civiles N-4 a N (L. 6242-1, V ;
/// L. 130-1, II, CSS). Une annee a 2 000 ou moins suffit a dire non ; une annee inconnue, sans annee sous le seuil,
/// refuse.
fn excede_deux_mille(ctx: &Contexte, n: Annee) -> R<bool> {
    let e = ctx.effectif()?;
    let mut inconnues = Vec::new();
    for a in n.les_precedentes(socle::date::Duree::annees(4)).into_iter().chain([n]) {
        match e.annee(a) {
            Some(v) if v <= SEUIL_DEUX_MILLE => return Ok(false),
            Some(_au_dela) => {}
            None => inconnues.push(a.to_string()),
        }
    }
    if inconnues.is_empty() {
        return Ok(true);
    }
    Err(socle::refus!(
        "Contribution supplémentaire à l'apprentissage {} : l'effectif dépasse 250 salariés, mais le moteur ne sait pas s'il \
excède 2 000 (le taux passe de 0,4 à 0,6 %) : l'effectif moyen annuel de {} manque. L'Urssaf le renvoie en \
compte rendu métier : relevez les retours. Rien n'est écrit.",
        n,
        inconnues.join(", ")
    ).selon(&droit::avis::textes()?.contribution_supplementaire_a_l_apprentissage))
}

/// Ce que la DSN de mars de l'annee N+1 porte au titre de N, ou `None` (un autre mois ; une fiche qui ne dit pas cinquante salaries ;
/// une compagnie qui ne doit pas la taxe d'apprentissage pour N, ou qui n'atteint pas 250 salaries). Le moteur la porte sur l'etablissement principal.
pub fn declaration(ctx: &Contexte, compagnie: &engagement::variables::VariablesDeLaCompagnie, mois: socle::mois::Mois, departs: &engagement::departs::Departs) -> R<Option<Csa>> {
    if mois.numero() != MOIS_DE_DECLARATION {
        return Ok(None);
    }
    let declaree = mois.annee();
    let n = declaree.precedente()?;
    // Redevable de la taxe d'apprentissage (L. 6242-1, I) : le motif de non-assujettissement de la fiche.
    if droit::apprentissage::taxe_apprentissage_non_due(&ctx.entreprise, n)? {
        return Ok(None);
    }
    // Au moins 250 salaries : l'effectif de l'annee N, la regle des cinq ans (L. 6242-1, V), comme au bloc 44 de decembre ;
    // un grand seuil, que seule une fiche de cinquante salaries et plus atteint (`EffectifsParAnnee::atteint`).
    let assujettie = ctx
        .effectif()?
        .atteint(SEUIL, declaree);
    if !assujettie {
        return Ok(None);
    }
    let effectifs = ctx.effectifs_ecrits()?;
    let (alternants, denominateur) = (effectif_du_118(effectifs, n, CODE_ALTERNANTS), effectif_du_118(effectifs, n, CODE_DENOMINATEUR));
    let (Some(alternants), Some(denominateur)) = (alternants, denominateur) else {
        return Err(socle::refus!(
            "DSN de mars {} : la compagnie compte au moins 250 salariés et doit la taxe d'apprentissage ; la contribution \
supplémentaire à l'apprentissage {} se calcule sur la part de ses alternants, que l'Urssaf \
calcule et renvoie début mars en compte rendu métier : l'effectif moyen annuel \
des contrats favorisant l'insertion professionnelle (code {}) et celui de détermination du taux d'alternants (code {}). \
Le logiciel ne les a pas pour {} : relevez les retours, il les garde. Ils ne se \
saisissent pas. Rien n'est écrit.",
            declaree,
            n,
            CODE_ALTERNANTS,
            CODE_DENOMINATEUR,
            n
        ).selon(&droit::avis::textes()?.contribution_supplementaire_a_l_apprentissage));
    };
    let Some(quotient) = alternants.rapport(denominateur).filter(|_| denominateur > Effectif::ZERO) else {
        return Err(socle::refus!(
            "DSN de mars {} : le compte rendu métier 118 donne un effectif de détermination du taux d'alternants ({}) nul \
pour {} : le quotient de la contribution supplémentaire à l'apprentissage ne se calcule pas. Rien n'est écrit.",
            declaree,
            CODE_DENOMINATEUR,
            n
        ));
    };
    let exoneree = Csa {
        millesime: n,
        code: CODE_EXONERATION,
        montant: Montant::ZERO,
        quotient,
        taux: Taux::ZERO,
        assiette: Montant::ZERO,
        assiette_alsace_moselle: Montant::ZERO,
    };
    let plus_de_deux_mille = quotient < Taux::points(1).en_coefficient() && excede_deux_mille(ctx, n)?;
    let Some(t) = taux(quotient, plus_de_deux_mille) else {
        return Ok(Some(exoneree));
    };
    if quotient >= Taux::points(3).en_coefficient() {
        // L. 6242-1, II, dernier alinea : 3 % et une progression d'au moins 10 % sur l'annee precedente.
        let n_moins_un = n.precedente()?;
        let Some(avant) = effectif_du_118(effectifs, n_moins_un, CODE_ALTERNANTS) else {
            return Err(socle::refus!(
                "DSN de mars {} : les alternants font {} % de l'effectif en {}, entre 3 et 5 % : la contribution \
supplémentaire à l'apprentissage n'est pas due si leur effectif a progressé d'au moins 10 % sur {}. \
Le logiciel n'a pas l'effectif des alternants de {} (code {} du compte rendu métier) : relevez les retours \
de {}. Rien n'est écrit.",
                declaree,
                socle::texte::virgule(en_pourcent(quotient)),
                n,
                n_moins_un,
                n_moins_un,
                CODE_ALTERNANTS,
                n
            ).selon(&droit::avis::textes()?.alternants_en_progression));
        };
        if alternants.fois(10) >= avant.fois(11) {
            return Ok(Some(exoneree));
        }
    }
    // L'assiette : celle de la taxe d'apprentissage que les DSN de N declarent, etablissement par etablissement (le
    // montant « pour l'ensemble de ses établissements »).
    let (mut assiette, mut alsace) = (Montant::ZERO, Montant::ZERO);
    for nic in ctx.entreprise.nics()? {
        let a = crate::dsn::assiettes_de_l_annee(ctx, compagnie, n, &nic, &crate::assujettissement::CTP_TAXE_APPRENTISSAGE, departs)?;
        assiette += a[0];
        alsace += a[1];
    }
    if (assiette + alsace).est_nul() {
        return Err(socle::refus!(
            "DSN de mars {} : la contribution supplémentaire à l'apprentissage {} est due (alternants {} % de l'effectif), \
et aucune paie de {} (validée ici ou reprise d'une DSN) ne porte d'assiette de la taxe d'apprentissage (CTP 992 ou 993) : elle se calcule sur cette \
assiette. Rien n'est écrit.",
            declaree,
            n,
            socle::texte::virgule(en_pourcent(quotient)),
            n
        ).selon(&droit::avis::textes()?.assiette_de_la_contribution_supplementaire));
    }
    // VI : 52 % des taux en Alsace-Moselle ; VII : le montant a l'euro (L. 133-10 CSS).
    let montant = (assiette.fois_taux(t) + alsace.fois_taux(t * Taux::points(52).en_coefficient())).a_l_euro().au_centime();
    Ok(Some(Csa {
        millesime: n,
        code: CODE_CONTRIBUTION,
        montant,
        quotient,
        taux: t,
        assiette,
        assiette_alsace_moselle: alsace,
    }))
}

#[cfg(test)]
mod tests {
    use super::taux;
    use socle::grandeurs::{Coefficient, Taux};

    /// Un quotient, que le texte dit en pourcentage.
    fn d(s: &str) -> Coefficient {
        socle::grandeurs::lu::norme::<Taux>(s).unwrap().en_coefficient()
    }

    #[test]
    fn les_taux_suivent_les_tranches_du_quotient() {
        // L. 6242-1, IV (`atelier/reference/sources/code-du-travail/xml/L6242-1.xml`) ; fiches net-entreprises 2588 et 2963.
        let c = Taux::centiemes_de_point;
        assert_eq!(taux(d("0.5"), false), Some(c(40)));
        assert_eq!(taux(d("0.5"), true), Some(c(60)));
        assert_eq!(taux(d("1"), true), Some(c(20)), "le 0,6 % ne vaut que sous 1 %");
        assert_eq!(taux(d("2.99"), false), Some(c(10)));
        assert_eq!(taux(d("3"), false), Some(c(5)));
        assert_eq!(taux(d("4.999"), false), Some(c(5)));
        assert_eq!(taux(d("5"), false), None, "a 5 % : exoneree");
    }
}
