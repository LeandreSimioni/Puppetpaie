//! CE QU'UNE COTISATION ECRIT : sa base, sa ligne, et les allegements que le calcul compose hors du bareme.

use alloc::format;
use alloc::string::String;
use droit::assiette::Assiette;
use droit::forme_bareme::IdDeCotisation;
use socle::echec::{refus, R};
use socle::grandeurs::{Heures, Montant, Taux};

/// LES LIGNES DE COTISATION DONT LA BASE COMPTE DES HEURES : celles que le calcul compose hors du bareme sur des heures,
/// la deduction patronale des heures supplementaires (`heures_en_plus::DEDUCTION`, D241-24 : par heure).
const BASES_EN_HEURES: [IdDeCotisation; 1] = [crate::heures_en_plus::DEDUCTION];

/// LES ALLEGEMENTS QUE LE CALCUL COMPOSE HORS DU BAREME : la reduction generale (`ligne_de_reduction`), ceux des heures en
/// plus (`heures_en_plus`) et celui de l'apprenti (`apprentissage`). Aucune rubrique de la pile ne les porte.
pub const ALLEGEMENTS: [IdDeCotisation; 4] = [droit::forme_bareme::REDUCTION_GENERALE, crate::heures_en_plus::REDUCTION, crate::heures_en_plus::DEDUCTION, crate::apprenti::EXONERATION];

/// LA BASE D'UNE LIGNE DE COTISATION, et la valeur d'une assiette d'une paie (`Contenu::bases`) : des euros, ou des
/// heures, celles des heures en plus (`Assiette::HeuresEnPlusHeures`) et la base de la deduction patronale des heures
/// supplementaires (`heures_en_plus::DEDUCTION`), son nombre d'heures, masquee au bulletin. Elle s'ecrit par sa forme,
/// sa grandeur puis son nombre en texte (`{"montant": "1512.40"}`, `{"heures": "3"}`).
///
/// Base d'une ligne de cotisation, valeur d'une assiette d'une paie : calculée, ou que les pièces d'une paie importée
/// disent ; des euros, ou des heures : la déduction des heures supplémentaires, l'assiette des heures en plus,
/// `Assiette::en_heures` ; une paie écrite l'écrit sans son unité, `en_nombre`, et la relit dans la grandeur que sa
/// cotisation ou son assiette compte, `relue`, `de_l_assiette` ; un état l'écrit par `Ligne::base`.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum BaseDeCotisation {
    Montant(
        #[serde(serialize_with = "socle::grandeurs::ecrit::texte::serialize", deserialize_with = "socle::grandeurs::lu::nombre_ou_texte::deserialize")] Montant,
    ),
    Heures(
        #[serde(serialize_with = "socle::grandeurs::ecrit::texte::serialize", deserialize_with = "socle::grandeurs::lu::nombre_ou_texte::deserialize")] Heures,
    ),
}

impl BaseDeCotisation {
    /// LA BASE `n` QU'UN BULLETIN IMPORTE IMPRIME (un nombre lu, `import::bulletin_lu`) sur la ligne que l'import qualifie
    /// de la cotisation `id`, dans la grandeur que cette cotisation compte : la porte de sa lecture. Une cotisation se
    /// relit comme une paie validee la relit (`relue` : des heures pour la deduction des heures supplementaires, que le
    /// calcul compose hors du bareme, des euros pour toute autre, le calcul refusant une cotisation du bareme dont
    /// l'assiette compte des heures) ; une ligne sans cotisation (un regroupement, une ligne que l'import ne qualifie
    /// pas) somme des cotisations du bareme : des euros.
    pub fn imprimee(id: Option<&IdDeCotisation>, n: socle::forme::Nombre) -> BaseDeCotisation {
        match id {
            Some(id) => BaseDeCotisation::relue(id, n),
            None => BaseDeCotisation::Montant(n.grandeur()),
        }
    }

    /// La valeur `n` qu'une paie ecrite donne a l'assiette `a`, lue dans la grandeur que l'assiette compte : des heures
    /// quand elle en compte (`Assiette::en_heures`), des euros sinon. La porte de sa lecture.
    pub fn de_l_assiette(a: Assiette, n: socle::forme::Nombre) -> BaseDeCotisation {
        if a.en_heures() {
            BaseDeCotisation::Heures(n.grandeur())
        } else {
            BaseDeCotisation::Montant(n.grandeur())
        }
    }

    /// La base nulle de l'assiette `a`, dans la grandeur qu'elle compte (`de_l_assiette`), ses deux decimales ecrites :
    /// celle d'une paie annulee (`Paie::annulee`).
    pub fn nulle(a: Assiette) -> BaseDeCotisation {
        if a.en_heures() {
            BaseDeCotisation::Heures(Heures::ZERO.au_centieme())
        } else {
            BaseDeCotisation::Montant(Montant::ZERO)
        }
    }

    /// LA BASE `v` QUE LE CALCUL DONNE A L'ASSIETTE `a`, dans la grandeur que l'assiette compte : la regle de
    /// `de_l_assiette` (`Assiette::en_heures`) ; une base d'une autre grandeur se refuse.
    pub fn calculee(a: Assiette, v: BaseDeCotisation) -> R<BaseDeCotisation> {
        match (a.en_heures(), v) {
            (true, BaseDeCotisation::Heures(_)) | (false, BaseDeCotisation::Montant(_)) => Ok(v),
            (true, BaseDeCotisation::Montant(_)) | (false, BaseDeCotisation::Heures(_)) => {
                Err(refus(format!(socle::du_logiciel!("L'assiette « {} » ne compte pas la grandeur que le calcul lui donne."), a.nom())))
            }
        }
    }

    /// LA BASE `n` ECRITE DE LA LIGNE DE LA COTISATION `id`, relue sans bareme (une paie validee se relit telle qu'elle
    /// est partie) : des heures pour les lignes que le calcul compose hors du bareme sur des heures
    /// (`BASES_EN_HEURES`), des euros pour toute autre : le calcul refuse une cotisation du bareme dont l'assiette compte
    /// des heures (la boucle des cotisations de `calculer`). La porte de sa lecture.
    pub fn relue(id: &IdDeCotisation, n: socle::forme::Nombre) -> BaseDeCotisation {
        if BASES_EN_HEURES.contains(id) {
            BaseDeCotisation::Heures(n.grandeur())
        } else {
            BaseDeCotisation::Montant(n.grandeur())
        }
    }

    /// Ecrite dans une paie ecrite, sans son unite (sa ligne ou son assiette la dit a la relecture, `relue`,
    /// `de_l_assiette`) : son nombre dans sa forme la plus courte (`socle::grandeurs::ecrit::nombre`).
    pub fn en_nombre(self) -> String {
        match self {
            BaseDeCotisation::Montant(m) => socle::grandeurs::ecrit::nombre::texte(m),
            BaseDeCotisation::Heures(h) => socle::grandeurs::ecrit::nombre::texte(h),
        }
    }

    /// Deux bases de meme grandeur ajoutees (deux periodes d'un mois decoupe) ; des euros et des heures ne s'ajoutent pas.
    pub fn plus(self, o: BaseDeCotisation) -> R<BaseDeCotisation> {
        match (self, o) {
            (BaseDeCotisation::Montant(a), BaseDeCotisation::Montant(b)) => Ok(BaseDeCotisation::Montant(a + b)),
            (BaseDeCotisation::Heures(a), BaseDeCotisation::Heures(b)) => Ok(BaseDeCotisation::Heures(a + b)),
            _ => Err(refus(socle::du_logiciel!("Une base en euros et une base en heures ne s'ajoutent pas."))),
        }
    }

    /// La base `o` otee de celle-ci, de meme grandeur (les cotisations d'un rappel de salaire, `rappel::RappelCotise`).
    pub fn moins(self, o: BaseDeCotisation) -> R<BaseDeCotisation> {
        match (self, o) {
            (BaseDeCotisation::Montant(a), BaseDeCotisation::Montant(b)) => Ok(BaseDeCotisation::Montant(a - b)),
            (BaseDeCotisation::Heures(a), BaseDeCotisation::Heures(b)) => Ok(BaseDeCotisation::Heures(a - b)),
            _ => Err(refus(socle::du_logiciel!("Une base en euros et une base en heures ne se retranchent pas."))),
        }
    }

    /// Au centime, ou au centieme d'heure : deux decimales, la moitie vers le haut (`Montant::au_centime`,
    /// `Heures::au_centieme`).
    pub fn au_centime(self) -> BaseDeCotisation {
        match self {
            BaseDeCotisation::Montant(m) => BaseDeCotisation::Montant(m.au_centime()),
            BaseDeCotisation::Heures(h) => BaseDeCotisation::Heures(h.au_centieme()),
        }
    }

    /// Ses euros, quand elle en compte ; `None` pour des heures, qui ne sont pas un montant.
    pub fn montant(self) -> Option<Montant> {
        match self {
            BaseDeCotisation::Montant(m) => Some(m),
            BaseDeCotisation::Heures(_) => None,
        }
    }

    /// LA VALEUR DE L'ASSIETTE `assiette`, qui compte des heures (`Assiette::en_heures`) : refus si elle dit des euros.
    pub fn en_heures(self, assiette: Assiette) -> R<Heures> {
        match self {
            BaseDeCotisation::Heures(h) => Ok(h),
            BaseDeCotisation::Montant(m) => Err(refus(format!(
                socle::du_logiciel!("L'assiette « {} » compte des heures, et la paie en dit des euros ({}) : elle ne se lit pas."),
                assiette.nom(),
                socle::texte::euros(m)
            ))),
        }
    }

    /// LA VALEUR DE L'ASSIETTE `assiette`, qui compte des euros : refus si elle dit des heures (une base qui n'est pas
    /// dans la grandeur que son assiette attend ne se lit pas).
    pub fn en_euros(self, assiette: Assiette) -> R<Montant> {
        match self {
            BaseDeCotisation::Montant(m) => Ok(m),
            BaseDeCotisation::Heures(h) => Err(refus(format!(
                socle::du_logiciel!("L'assiette « {} » compte des euros, et la paie en dit des heures ({}) : elle ne se lit pas."),
                assiette.nom(),
                socle::grandeurs::ecrit::texte::dit(h)
            ))),
        }
    }

    /// Est-elle nulle ?
    pub fn est_nulle(self) -> bool {
        match self {
            BaseDeCotisation::Montant(m) => m.est_nul(),
            BaseDeCotisation::Heures(h) => h.est_nul(),
        }
    }
}

/// UNE LIGNE DE COTISATION. Elle s'ecrit dans la paie ecrite (`paie_ecrite::FormeDePaie::lignes`), ses nombres en texte
/// dans leur forme la plus courte ; sa base `B` s'ecrit en nombre, des euros ou des heures, sans son unite
/// (`BaseDeCotisation::en_nombre`) : elle se lit sa base en nombre (`LigneCotisation<socle::forme::Nombre>`, la seule
/// qui se lit), que `relue` lit aussitot dans la grandeur que sa cotisation compte (`BaseDeCotisation::relue`) ; elle ne
/// circule que sa base typee.
///
/// Ligne de cotisation : celle que le calcul rend ; la forme de la zone `importe`, la ligne qu'un bulletin importé
/// imprime, `importe::CotisationImprimee`, ce qu'il ne dit pas vide ; la forme écrite, la ligne du calcul elle-même,
/// lue sa base en nombre puis relue (`LigneCotisation::relue`). Un état la lit d'une paie du mois sans recopie,
/// `etats::CotisationDuMois` : la ligne calculée, ou celle du bulletin importé.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields, bound(serialize = "B: Copy + Into<BaseDeCotisation>", deserialize = "B: serde::Deserialize<'de> + Into<socle::forme::Nombre>"))]
pub struct LigneCotisation<B = BaseDeCotisation> {
    /// La cotisation de la ligne.
    pub id: droit::forme_bareme::IdDeCotisation,
    /// Sa famille.
    pub famille: droit::forme_bareme::FamilleDeCotisation,
    pub libelle: String,
    #[serde(serialize_with = "crate::cotisation::base_en_nombre")]
    pub base: B,
    #[serde(with = "socle::grandeurs::ecrit::nombre::option")]
    pub taux_pat: Option<Taux>,
    #[serde(with = "socle::grandeurs::ecrit::nombre")]
    pub montant_pat: Montant,
    #[serde(with = "socle::grandeurs::ecrit::nombre::option")]
    pub taux_sal: Option<Taux>,
    #[serde(with = "socle::grandeurs::ecrit::nombre")]
    pub montant_sal: Montant,
    pub masquer_base_et_taux: bool,
}

impl LigneCotisation {
    /// Est-elle la ligne de la cotisation `id` ?
    pub fn est(&self, id: &droit::forme_bareme::IdDeCotisation) -> bool {
        self.id == *id
    }
}

impl LigneCotisation<socle::forme::Nombre> {
    /// La ligne lue, sa base dans la grandeur que sa cotisation compte (`BaseDeCotisation::relue`) : la porte de sa
    /// lecture.
    pub fn relue(self) -> LigneCotisation {
        LigneCotisation {
            base: BaseDeCotisation::relue(&self.id, self.base),
            id: self.id,
            famille: self.famille,
            libelle: self.libelle,
            taux_pat: self.taux_pat.map(socle::grandeurs::courte),
            montant_pat: self.montant_pat,
            taux_sal: self.taux_sal.map(socle::grandeurs::courte),
            montant_sal: self.montant_sal,
            masquer_base_et_taux: self.masquer_base_et_taux,
        }
    }
}

/// La base d'une ligne de cotisation, ecrite sans son unite (`BaseDeCotisation::en_nombre`).
pub fn base_en_nombre<B: Copy + Into<BaseDeCotisation>, S: serde::Serializer>(b: &B, s: S) -> Result<S::Ok, S::Error> {
    s.serialize_str(&(*b).into().en_nombre())
}

/// LA CSG DITE DEDUCTIBLE D'UNE SOMME NON IMPOSABLE `somme` (une indemnite de licenciement au-dela du du), que le net
/// imposable reintegre : la contribution est « admise en déduction du montant brut des sommes payées […] au titre desquels la
/// contribution a été acquittée » (CGI, art. 154 quinquies, I,
/// `atelier/reference/sources/code-general-des-impots/xml/154_quinquies.xml`), et celles-la ne s'imposent pas.
/// Au taux de la ligne de la CSG deductible ; un salarie qui ne la paie pas n'a rien a reintegrer.
pub fn csg_non_admise_en_deduction(lignes: &[LigneCotisation], somme: Montant) -> R<Montant> {
    match lignes.iter().find(|l| l.est(&droit::forme_bareme::CSG_DED)) {
        Some(l) if !somme.est_nul() => Ok(somme.fois_taux(l.taux_sal.ok_or_else(|| socle::echec::refus("la ligne de CSG déductible n'a pas de taux salarial"))?).au_centime()),
        Some(_) | None => Ok(Montant::ZERO),
    }
}

/// Ce que la remuneration nette fiscale reintegre au net des cotisations : la CSG et la CRDS non deductibles (part
/// salariale de `csg_crds_nd`, et celle de l'activite partielle) et la part patronale des garanties frais de sante (`mutuelle`) ; norme DSN 2026.1,
/// p. 60-61 (« AJOUTER ») et p. 244 (50.004). Un seul endroit : `calculer` en tire 50.002, `Paie::net_verse` 50.004.
pub fn reintegrations(lignes: &[LigneCotisation]) -> Montant {
    let csg_nd = lignes.iter().filter(|l| l.est(&droit::forme_bareme::CSG_CRDS_ND)).take(1).fold(Montant::ZERO, |a, l| a + l.montant_sal);
    let du_remplacement: Montant = lignes.iter().filter(|l| l.est(&droit::forme_bareme::CSG_CRDS_ND_REMPLACEMENT)).map(|l| l.montant_sal).sum();
    csg_nd + du_remplacement + lignes.iter().filter(|l| l.est(&droit::forme_bareme::MUTUELLE)).fold(Montant::ZERO, |a, l| a + l.montant_pat)
}
