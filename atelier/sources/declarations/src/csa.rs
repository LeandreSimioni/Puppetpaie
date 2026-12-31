use droit::avis::Avis;
use droit::contexte::{Contexte, FichierEffectifs, TypeDeParametreNeores};
use droit::cotisation_etablissement::CotisationDEtablissement;
use droit::grammaire::mesures::ContributionSupplementaire;
use droit::{detail, dit};
use socle::texte::{euros, par_milliers, pourcent, virgule};
use socle::echec::R;
use socle::grandeurs::{Coefficient, Effectif, Montant, Taux};
use socle::mois::Annee;

pub const CODE_CONTRIBUTION: CotisationDEtablissement = CotisationDEtablissement::Csa;
pub const CODE_EXONERATION: CotisationDEtablissement = CotisationDEtablissement::ExonerationCsa;

/// Le quotient tel qu'une phrase le dit : en pourcent, a trois decimales au plus, la moitie au pair (« 2.5 » %).
fn en_pourcent(q: Coefficient) -> Taux {
    q.en_taux().a_decimales(3)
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

    pub fn bordereau(&self) -> R<Option<(droit::organismes::CodeCtp, Montant)>> {
        let code = &droit::grammaire::calculs()?.mesures.codes_du_bordereau.contribution_supplementaire_a_l_apprentissage.code;
        Ok((self.code == CODE_CONTRIBUTION && !self.montant.est_nul()).then(|| (code.clone(), self.montant)))
    }

    /// La phrase que `produire` dit au mois de mars.
    pub fn avis(&self) -> R<Avis> {
        let regle = &droit::grammaire::calculs()?.mesures.contribution_supplementaire_a_l_apprentissage;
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
                    format!(", dont {} en Alsace-Moselle à {} % du taux", euros(self.assiette_alsace_moselle), virgule(regle.alsace_moselle.part))
                }
            );
            (dit!("Contribution supplémentaire à l'apprentissage {} : {}.", self.millesime, euros(self.montant)), detail)
        };
        Ok(Avis::info(phrase, &regle.redevables.source).en_detail(detail))
    }
}

/// La valeur d'un code du CRM 118 pour une annee (`config/effectifs.json`, `Contexte::effectifs_ecrits` : sans
/// fichier, aucun effectif), ou `None`.
pub(crate) fn effectif_du_118(effectifs: Option<&FichierEffectifs>, annee: Annee, code: TypeDeParametreNeores) -> Option<Effectif> {
    effectifs.and_then(|e| e.du_118(annee, code))
}

fn grand_effectif(ctx: &Contexte, regle: &ContributionSupplementaire, n: Annee) -> R<bool> {
    let seuil = regle.taux.grand_effectif;
    let e = ctx.effectif()?;
    let mut inconnues = Vec::new();
    for a in n.suivante()?.les_precedentes(droit::grammaire::calculs()?.effectifs.franchissement.annees) {
        match e.annee(a) {
            Some(v) if !seuil.retient(v) => return Ok(false),
            Some(_au_dela) => {}
            None => inconnues.push(a.to_string()),
        }
    }
    if inconnues.is_empty() {
        return Ok(true);
    }
    Err(socle::refus!(
        "Contribution supplémentaire à l'apprentissage {} : l'effectif dépasse {} salariés, mais le moteur ne sait pas s'il \
excède {} (le taux passe à {} %) : l'effectif moyen annuel de {} manque. L'Urssaf le renvoie en \
compte rendu métier : relevez les retours. Rien n'est écrit.",
        n,
        virgule(regle.redevables.effectif.nombre()),
        par_milliers(seuil.nombre()),
        virgule(regle.taux.taux_du_grand_effectif),
        inconnues.join(", ")
    ).selon(&regle.taux.source))
}

pub fn declaration(ctx: &Contexte, compagnie: &engagement::variables::VariablesDeLaCompagnie, mois: socle::mois::Mois, departs: &engagement::departs::Departs) -> R<Option<Csa>> {
    let regle = &droit::grammaire::calculs()?.mesures.contribution_supplementaire_a_l_apprentissage;
    if mois.de_l_annee() != regle.declaration {
        return Ok(None);
    }
    let declaree = mois.annee();
    let n = declaree.precedente()?;
    // Redevable de la taxe d'apprentissage (L. 6242-1, I) : le motif de non-assujettissement de la fiche.
    if droit::apprentissage::activite_cessee_en(&ctx.entreprise, n) || droit::apprentissage::taxe_apprentissage_non_due(&ctx.entreprise, n)? {
        return Ok(None);
    }
    let assujettie = ctx
        .effectif()?
        .atteint(regle.redevables.effectif, declaree)?;
    if !assujettie {
        return Ok(None);
    }
    let effectifs = ctx.effectifs_ecrits()?;
    let (alternants, denominateur) = (effectif_du_118(effectifs, n, CODE_ALTERNANTS), effectif_du_118(effectifs, n, CODE_DENOMINATEUR));
    let (Some(alternants), Some(denominateur)) = (alternants, denominateur) else {
        return Err(socle::refus!(
            "DSN de mars {} : la compagnie compte au moins {} salariés et doit la taxe d'apprentissage ; la contribution \
supplémentaire à l'apprentissage {} se calcule sur la part de ses alternants, que l'Urssaf \
calcule et renvoie début mars en compte rendu métier : l'effectif moyen annuel \
des contrats favorisant l'insertion professionnelle (code {}) et celui de détermination du taux d'alternants (code {}). \
Le logiciel ne les a pas pour {} : relevez les retours, il les garde. Ils ne se \
saisissent pas. Rien n'est écrit.",
            declaree,
            virgule(regle.redevables.effectif.nombre()),
            n,
            CODE_ALTERNANTS,
            CODE_DENOMINATEUR,
            n
        ).selon(&regle.redevables.source));
    };
    let Some(quotient) = alternants.rapportee_a(denominateur).filter(|_| denominateur > Effectif::ZERO).map(socle::grandeurs::Par::en_coefficient) else {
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
    let grand = regle.premiere_tranche(quotient.en_taux()) && grand_effectif(ctx, regle, n)?;
    let Some(t) = regle.taux(quotient.en_taux(), grand) else {
        return Ok(Some(exoneree));
    };
    if regle.progression.part.retient(quotient.en_taux()) {
        let n_moins_un = n.precedente()?;
        let Some(avant) = effectif_du_118(effectifs, n_moins_un, CODE_ALTERNANTS) else {
            return Err(socle::refus!(
                "DSN de mars {} : les alternants font {} % de l'effectif en {}, au moins {} % : la contribution \
supplémentaire à l'apprentissage n'est pas due si leur effectif a progressé d'au moins {} % sur {}. \
Le logiciel n'a pas l'effectif des alternants de {} (code {} du compte rendu métier) : relevez les retours \
de {}. Rien n'est écrit.",
                declaree,
                socle::texte::virgule(en_pourcent(quotient)),
                n,
                virgule(regle.progression.part.nombre()),
                virgule(regle.progression.hausse.nombre()),
                n_moins_un,
                n_moins_un,
                CODE_ALTERNANTS,
                n
            ).selon(&regle.progression.source));
        };
        if regle.en_progression(avant, alternants) {
            return Ok(Some(exoneree));
        }
    }
    // L'assiette : celle de la taxe d'apprentissage que les DSN de N declarent, etablissement par etablissement (le
    // montant « pour l'ensemble de ses établissements »).
    let (mut assiette, mut alsace) = (Montant::ZERO, Montant::ZERO);
    let codes = droit::grammaire::calculs()?.mesures.codes_du_bordereau.de_la_taxe_d_apprentissage();
    for nic in ctx.entreprise.nics()? {
        let a = crate::dsn::assiettes_de_l_annee(ctx, compagnie, n, &nic, &codes, departs)?;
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
        ).selon(&regle.assiette));
    }
    let montant = droit::regles::declare(assiette.fois_taux(t) + alsace.fois_taux(t * regle.alsace_moselle.part.en_coefficient()))?.au_centime();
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
