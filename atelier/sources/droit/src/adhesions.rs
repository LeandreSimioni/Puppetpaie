//! Les contrats d'organismes (les adhesions de prevoyance et de sante, bloc S21.G00.15 de la DSN) sont dates : un
//! contrat porte `depuis` (le premier jour ou il vaut) et, s'il y a lieu, `jusqu_a` (le dernier). Le contrat de
//! Thalie Sante des intermittents, par exemple, n'existe qu'a partir du 01/01/2026 : la fiche de parametrage Audiens
//! version 139 le dit (`ParametresContrats DateDebutValidite="01012026"`, contrat `TSINTERMITTENTS` ;
//! `atelier/reference/fiches-parametrage/audiens-2025-12-13-fiche139-expurgee.xml`, l. 305-307), et
//! `logiciel/donnees/organismes-base.json` le porte (`depuis`).
//!
//! UN SEUL CRITERE, partout : un contrat vaut pour une periode qu'il couvre, au moins un jour. Le calcul et la DSN
//! d'un mois ne lisent que ceux-la, une affiliation (bloc S21.G00.70) ne rattache qu'a eux, et la Configuration ne
//! propose un contrat que pour la periode qu'il couvre. Un contrat qui commence dans la periode la couvre : son
//! affiliation se date de son premier jour (S21.G00.70.014, `dsn::rattachements`).

use std::sync::{Arc, OnceLock};

use crate::fiche::Lue;
use socle::date::{Jour, Periode};
use socle::echec::R;
use socle::grandeurs::{Montant, Taux};

use crate::organismes::Adhesion;
use crate::source::{regle, regles};
use socle::valeur_de_texte::MotsDuTexte;

/// Le contrat qui court de `depuis` a `jusqu_a` (l'un ou l'autre absent : sans borne) couvre-t-il au moins un jour de
/// la periode `p` ?
pub fn en_vigueur(depuis: Option<Jour>, jusqu_a: Option<Jour>, p: &Periode) -> bool {
    depuis.is_none_or(|d| d <= p.fin()) && jusqu_a.is_none_or(|j| j >= p.debut())
}

regles! {
    /// `casc-svp-base.json`, entier : la CASC-SVP de la 3090, ce que la DSN en declare et sa regularisation hors DSN.
    pub struct CascSvp {
        /// Le taux de la cotisation, du plus ancien au plus recent.
        pub taux: Vec<TauxCasc>,
        pub dsn: CascDsn,
        pub regularisation: RegularisationCasc,
    }
    designe {
        pub idcc: crate::fiche::Idcc,
    }
}

regle! {
    /// Le taux des salaires de l'annee `depuis` et des suivantes, jusqu'au taux qui le remplace.
    pub struct TauxCasc {
        pub depuis: socle::mois::Annee,
        pub taux: Taux,
    }
}

impl TauxCasc {
    /// Celui des salaires de l'annee `an`, parmi `taux` ; aucun avant le premier.
    pub fn de(taux: &[TauxCasc], an: socle::mois::Annee) -> Option<Taux> {
        taux.iter().filter(|t| t.depuis <= an).max_by_key(|t| t.depuis).map(|t| t.taux)
    }

    /// LA COTISATION D'UN MOIS sur sa masse `masse`, au taux `taux` de son annee (`de`) : au centime
    /// (`Montant::au_centime`). La seule : la regularisation et l'alerte apres l'import la prennent ici.
    pub fn cotisation(taux: Taux, masse: Montant) -> Montant {
        masse.fois_taux(taux).au_centime()
    }
}

regle! {
    /// LA REGULARISATION HORS DSN de la cotisation qu'une DSN n'a pas portee : a qui se fait le virement et son libelle, les
    /// deux adresses a qui l'ecrire.
    pub struct RegularisationCasc {
        pub beneficiaire: MotsDuTexte,
        pub libelle: MotsDuTexte,
        pub courriel_audiens: MotsDuTexte,
        pub courriel_casc: MotsDuTexte,
    }
}

impl RegularisationCasc {
    /// Le libelle du virement de la compagnie `siret`, pour la masse de l'annee `an` : « CASC SVP SIRET AAAA ».
    pub fn libelle_du_virement(&self, siret: &str, an: socle::mois::Annee) -> String {
        self.libelle.as_str().replace("SIRET", siret).replace("AAAA", &an.to_string())
    }
}

regle! {
    /// L'adhesion CASCSVP de la DSN : la reference du contrat (15.001), l'organisme (15.002), l'identifiant de
    /// l'adhesion (15.005), et les lignes du bulletin qui font sa cotisation.
    pub struct CascDsn {
        pub contrat: crate::organismes::ReferenceDeContrat,
        pub organisme: crate::organismes::IdentifiantDOrganisme,
        /// Le premier jour dont la DSN declare les salaires.
        pub depuis: Jour,
    }
    designe {
        pub identifiant: crate::organismes::ReferenceDAdhesion,
        pub lignes_bulletin: Vec<crate::forme_bareme::IdDeCotisation>,
    }
}

/// LA LECTURE DE `casc-svp-base.json`, rangé dans le programme, la seule, une fois par processus.
pub fn casc_svp_base() -> R<Arc<CascSvp>> {
    static CACHE: OnceLock<Arc<CascSvp>> = OnceLock::new();
    socle::forme::livree(&CACHE, include_str!("../../../../logiciel/donnees/casc-svp-base.json"), socle::du_logiciel!("La table livrée de la CASC-SVP ne se lit pas."), Ok)
}

/// L'ADHESION CASC-SVP d'une compagnie de la 3090 qui n'en est pas exemptee (`bareme::casc_exemptee`), ou `None`.
/// Elle est entiere dans `casc-svp-base.json` (`dsn` : `contrat`, `organisme`, `identifiant`) : la fiche de
/// codification la donne a l'identique a toute compagnie (S21.G00.15.001 CASCSVP, S21.G00.15.002 P0983 ;
/// `atelier/reference/sources/casc-svp-fiche-codification-dsn-202606.txt`), et l'identifiant technique (15.005) est
/// interne au message DSN (`atelier/reference/norme-dsn/texte/bloc-S21.G00.15.txt`, l. 112-117). La compagnie n'en
/// saisit donc rien : `mur::organismes` la porte meme quand `config/organismes.json` ne la nomme pas.
/// L'exemption se lit avec les cles de l'effectif `eff` de l'annee `an` (`contexte::EffectifsParAnnee::cinquante`, `cse`).
pub fn casc_svp(ent: &crate::fiche::ChampsEntreprise, eff: &crate::contexte::EffectifsParAnnee, an: socle::mois::Annee) -> R<Option<Adhesion>> {
    let base = casc_svp_base()?;
    if ent.idcc.dite() != Some(&base.idcc) || crate::bareme::casc_exemptee(ent, eff.cinquante(an)?.as_ref(), eff.cse(an)?.as_ref()) {
        return Ok(None);
    }
    let d = &base.dsn;
    Ok(Some(Adhesion {
        cle: crate::organismes::CASC,
        libelle: d.contrat.clone(),
        delegataire: d.organisme.clone(),
        r#type: Default::default(),
        reference: d.identifiant.clone(),
        contribution: None,
        depuis: None,
        jusqu_a: None,
    }))
}
