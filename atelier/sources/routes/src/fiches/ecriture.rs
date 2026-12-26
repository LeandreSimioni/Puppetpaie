//! UNE FICHE SE SAISIT, SE VERIFIE ET S'ECRIT PAR UN SEUL CHEMIN. La fiche est sa forme a un jour (`droit::fiche` :
//! `ChampsEntreprise`, `ChampsSalarie`, `ChampsSpecta`) ; ce que l'ecran change, ce sont des cases
//! (`ChangementEntreprise`…), posees sur la fiche telle qu'il l'a montree. Chaque case tapee s'est typee a la porte
//! (`droit::fiche::FicheSaisie::lire_cases`, `Changements::lire`), ses fautes a cote ; la fiche typee se derive (la forme
//! declaree se fabrique de la forme lisible : `SorteDeFiche::deriver`), se verifie (`champs::verifier_fiche`) et se
//! compare case par case (ce qui change, ce qui se date : la valeur ecrite de chaque case, `ValeurDeCase`). Puis chaque
//! case qui change s'ecrit datee dans la fiche telle qu'ecrite (`ecrire_datee` choisit ce qui se date ;
//! `droit::fiche::dater`, par `FicheDatee::changer`, est le seul qui ecrit une valeur datee).

use droit::cases_des_fiches;
use serde::{Deserialize, Serialize};

use declarations::champs::{self, Anomalie, Gravite};
use droit::cases_des_fiches::FicheAJuger;
use import::proposee::FicheProposee;
use droit::contexte::{Contexte, IdSalarie, IdSpectacle};
use droit::fiche::{
    CaseDeFiche, CaseEntreprise, ChampsEntreprise, ChampsSalarie, ChampsSpectacle, FauteDeCase, FicheDatee, FicheEntrepriseDatee, FicheNommee, FicheSaisie, FicheSalarieDatee,
    FicheSpectacleDatee, Lue as _, MotEcrit, NomDeFiche, ValeurDeCase,
};
use socle::date::Jour;
use socle::echec::{erreur, Classe, Echec, R};

use super::{date_proposee, ecrire, plain, refus};
use import::proposee::A_COMPLETER;
use compagnie::avant::sauver_avant;

// ------------------------------------------------------------------ les trois fiches

/// UNE SORTE DE FICHE : sa forme datee, son nom (celui de `champs-base.json`), son fichier, et ce qui lui est propre.
pub(crate) trait SorteDeFiche: FicheDatee<Plate: FicheSaisie> {
    const NOM: NomDeFiche;
    /// La fiche, a juger par la table (`champs::verifier_fiche`).
    fn a_juger(p: &Self::Plate) -> FicheAJuger<'_>;
    /// La fiche que l'import propose, de cette sorte.
    fn proposee(p: Self::Plate) -> FicheProposee;
    /// La fiche de cette sorte qu'est la fiche proposee `f` ; d'une autre sorte, aucune.
    fn de_la_proposee(f: &mut FicheProposee) -> Option<&mut Self::Plate>;
    /// Aucune case n'y est ecrite (ses notes ne comptent pas).
    fn est_vide(p: &Self::Plate) -> bool;
    /// FABRIQUE LES FORMES DECLAREES DEPUIS LES FORMES LISIBLES (`deriver_par_la_table`, et ce qui est propre a la
    /// fiche), de ce que les cases `source` disent (a l'ecriture : celles que l'ecran change ; a la verification :
    /// toutes). Rend ce que le type d'une forme declaree refuse, sur la forme lisible dont elle se deduit.
    fn deriver(p: &mut Self::Plate, forcer: bool, source: &dyn Fn(CaseDeFiche) -> bool) -> R<Vec<FauteDeCase>> {
        deriver_par_la_table::<Self>(p, forcer, source)
    }
    /// La forme lisible `texte` de la case `cle` du bloc `bloc` (une personne de l'entreprise), comblee (`comblee`).
    fn combler_dans_un_bloc(_p: &mut Self::Plate, _bloc: droit::fiche::NomDeCase, _cle: CaseDeFiche, _texte: String) {}
    /// Les noms d'ou se fait la cle d'une fiche neuve, du plus court au plus long (`cle_neuve`).
    fn candidats_de_cle(_p: &Self::Plate) -> Vec<String> {
        Vec::new()
    }
    const FICHIER: socle::fichiers::CheminRelatif;
    /// Les cases qui s'ecrivent a part (`ecrire_a_part`).
    fn a_part() -> Vec<CaseDeFiche> {
        Vec::new()
    }
    /// Le fichier qui la porte.
    type Fichier: Default + PartialEq + Serialize + droit::fiche::FichePosee;
    /// La cle d'une fiche dans son fichier : `IdSalarie`, `IdSpectacle` ; l'entreprise, le fichier entier, n'en a pas
    /// (`()`).
    type Cle: Clone + PartialEq + std::fmt::Debug + Serialize + serde::de::DeserializeOwned;
    /// Ce que le moteur garde d'une fiche neuve pour lui seul, hors de ses cases (`completer_neuve`, `memoriser`) : le
    /// matricule donne d'office d'un salarie ; rien pour les autres (`()`).
    type Memoire: Default;

    /// La cle telle qu'une phrase la dit.
    fn cle_dite(cle: &Self::Cle) -> String;
    /// La fiche que la cle nomme.
    fn nommee(cle: Self::Cle) -> FicheNommee;
    /// Le salarie que la cle nomme, pour une fiche de salarie.
    fn salarie(_cle: &Self::Cle) -> Option<&IdSalarie> {
        None
    }
    /// La cle d'une fiche neuve (`cle_neuve`) ; l'entreprise n'en a pas.
    fn nommer_neuve(d: &Self::Plate, existants: &Self::Fichier) -> R<Option<Self::Cle>>;
    /// La fiche `cle` du fichier, si elle existe.
    fn existante<'a>(f: &'a mut Self::Fichier, cle: Option<&Self::Cle>) -> Option<&'a mut Self>;
    /// La fiche `cle`, neuve si le fichier ne la porte pas encore.
    fn ou_neuve<'a>(f: &'a mut Self::Fichier, cle: Option<&Self::Cle>) -> R<&'a mut Self>;
    /// Le fichier porte-t-il la fiche `cle` ?
    fn contient(f: &Self::Fichier, cle: &Self::Cle) -> bool;
    /// La fiche telle que l'ecran l'a montree (`ctx.lue_au`), si elle existe.
    fn montree(ctx: &Contexte, cle: Option<&Self::Cle>) -> Option<Self::Plate>;
    /// La fiche telle qu'ecrite, datee (ses temps : `ouverture::temps_de`), si elle existe.
    fn brute<'a>(ctx: &'a Contexte, cle: Option<&Self::Cle>) -> Option<&'a Self>;
    /// Ce que l'en-tete de la fiche rendue `p`, telle qu'elle est enregistree, dit d'elle (`fiches::rendue`) ; rien, pour
    /// une fiche qui n'en dit rien.
    fn entete(_ctx: &Contexte, _cle: Option<&Self::Cle>, _p: &Self::Plate) -> R<super::rendue::EnteteDeLaFiche> {
        Ok(super::rendue::EnteteDeLaFiche::aucun())
    }
    /// CE QUE LA ROUTE `fiche` RECRIT DE LA SAISIE, posee sur la fiche `plate` (celle qu'on saisit), a chaque
    /// relecture, d'apres les cases qui viennent de changer (`changees`, de la plus ancienne a la plus recente) ; rend
    /// les cases recrites, que la page montre telles que la route les rend, et retire de `fautes` celles qu'elle a
    /// levees. Rien pour une fiche qui n'en recrit rien.
    fn reprendre_la_saisie(_ctx: &Contexte, _changees: &[CaseDeFiche], _plate: &mut Self::Plate, _fautes: &mut Vec<FauteDeCase>) -> R<Vec<CaseDeFiche>> {
        Ok(Vec::new())
    }
    /// CE QUE LA ROUTE `fiche` PROPOSE DANS LES CASES VIDES de la fiche `plate` qu'elle rend, a l'ouverture (`changees`
    /// absent) ou a une relecture (les cases qui viennent de changer) : une valeur que la page montre dans la case, que la personne peut changer, et qui ne s'ecrit
    /// qu'avec « Enregistrer » (aucune ecriture ne la pose d'elle-meme) ; rend les cases ou elle l'a posee. Rien pour une
    /// fiche qui ne propose rien.
    fn proposer(_plate: &mut Self::Plate, _changees: Option<&[CaseDeFiche]>) -> R<Vec<CaseDeFiche>> {
        Ok(Vec::new())
    }
    /// Les cases qui different d'une fiche a l'autre.
    fn differentes(a: &Self::Plate, b: &Self::Plate) -> Vec<CaseDeFiche>;
    /// La fiche telle que le moteur la retient, pour ce qu'il lit d'une case qu'elle ne dit pas : « actif » d'un salarie
    /// ou d'un spectacle (`archivee`). L'ecran la montre ainsi, et l'ecriture part de ce qu'il a montre.
    fn retenue(p: Self::Plate) -> Self::Plate {
        p
    }

    /// Ce que le moteur pose dans la fiche changee `apres`, d'apres celle que l'ecran a montree (`avant`), avant tout
    /// controle (la forme d'un code risque, la notification d'un taux AT/MP que la saisie change).
    fn ajuster(_avant: &Self::Plate, _apres: &mut Self::Plate) {}
    /// Ce que le bareme reconnait d'une case saisie, ecrit par sa cle (l'organisation patronale) ; ce qu'il ne reconnait
    /// pas est la faute de sa case.
    fn reconnaitre(_ctx: &Contexte, _avant: &Self::Plate, _apres: &mut Self::Plate) -> R<Vec<FauteDeCase>> {
        Ok(Vec::new())
    }
    /// Ce qu'une ecriture refuse, `forcer` ou non (un NIR, un matricule, un numero d'objet deja pris).
    fn refuser(_ctx: &Contexte, _cle: Option<&Self::Cle>, _avant: &Self::Plate, _apres: &Self::Plate) -> R<()> {
        Ok(())
    }
    /// Ce qu'une fiche neuve recoit du moteur (le matricule suivant), et ce que la fiche datee en garde pour le moteur
    /// seul (ses memoires, `memoriser`).
    fn completer_neuve(_ctx: &Contexte, _plate: &mut Self::Plate) -> R<Self::Memoire> {
        Ok(Self::Memoire::default())
    }
    /// Ce que `completer_neuve` a donne, garde dans la fiche datee neuve `brute` hors de ses cases.
    fn memoriser(_brute: &mut Self, _memoire: Self::Memoire) {}
    /// La phrase a confirmer avant d'ecrire, sans date (le jour fixe du versement des intermittents).
    fn usage(_ctx: &Contexte, _avant: &Self::Plate, _apres: &Self::Plate) -> R<Option<String>> {
        Ok(None)
    }
    /// LE PREMIER JOUR OU LA FICHE CHANGEE `apres` PEUT VALOIR, d'apres le texte qui le dit, et la phrase qui le dit :
    /// la date proposee (`date_proposee`) n'est jamais avant lui. Aucun pour une fiche dont rien ne vaut plus tard.
    fn au_plus_tot(_avant: &Self::Plate, _apres: &Self::Plate) -> R<Option<(Jour, String)>> {
        Ok(None)
    }
    /// Ce qui se date a part (`a_part`), pour la boite « Ce qui change ».
    fn a_dater_a_part(_avant: &Self::Plate, _apres: &Self::Plate) -> Vec<ChangementDit> {
        Vec::new()
    }
    /// Les cases `a_part`, ecrites dans `brute` ; rend vrai si elles ont change.
    fn ecrire_a_part(_ctx: &Contexte, _brute: &mut Self, _apres: &Self::Plate, _depuis: Option<Jour>, _note: Option<&str>) -> R<bool> {
        Ok(false)
    }
    /// Ce que le moteur inscrit apres l'ecriture des cases `ecrites`, par la regle qui l'inscrit aussi ailleurs ; en
    /// phrases, que la reponse dit.
    fn apres_ecriture(_ctx: &Contexte, _cle: Option<&Self::Cle>, _ecrites: &[CaseDeFiche]) -> R<Vec<String>> {
        Ok(Vec::new())
    }
}

impl SorteDeFiche for FicheEntrepriseDatee {
    const NOM: NomDeFiche = NomDeFiche::Entreprise;
    const FICHIER: socle::fichiers::CheminRelatif = droit::contexte::ENTREPRISE;
    type Fichier = FicheEntrepriseDatee;
    type Cle = ();
    type Memoire = ();

    fn a_part() -> Vec<CaseDeFiche> {
        vec![CaseEntreprise::Etablissements.into(), CaseEntreprise::TauxAtmp.into()]
    }

    fn cle_dite(_cle: &()) -> String {
        String::new()
    }
    fn nommee(_cle: ()) -> FicheNommee {
        FicheNommee::Entreprise
    }
    fn a_juger(p: &ChampsEntreprise) -> FicheAJuger<'_> {
        FicheAJuger::Entreprise(p)
    }
    fn proposee(p: ChampsEntreprise) -> FicheProposee {
        FicheProposee::Entreprise(p)
    }
    fn de_la_proposee(f: &mut FicheProposee) -> Option<&mut ChampsEntreprise> {
        match f {
            FicheProposee::Entreprise(p) => Some(p),
            FicheProposee::Salarie(_) | FicheProposee::Spectacle(_) => None,
        }
    }
    fn est_vide(p: &ChampsEntreprise) -> bool {
        p.est_vide()
    }
    fn combler_dans_un_bloc(p: &mut ChampsEntreprise, bloc: droit::fiche::NomDeCase, cle: CaseDeFiche, texte: String) {
        use droit::fiche::{CaseContactSanteTravail as C, CaseDeclarantDsn as D, CaseSignataire as S};
        if bloc == CaseEntreprise::Signataire.into() {
            if let Some(s) = p.signataire.as_mut() {
                if cle == S::NomAffichage.into() {
                    s.nom_affichage = Some(texte);
                } else if cle == S::PrenomAffichage.into() {
                    s.prenom_affichage = Some(texte);
                }
            }
        } else if bloc == CaseEntreprise::DeclarantDsn.into() {
            if let Some(d) = p.declarant_dsn.as_mut().filter(|_| cle == D::NomPrenomAffichage.into()) {
                d.nom_prenom_affichage = Some(texte);
            }
        } else if bloc == CaseEntreprise::ContactSanteTravail.into() {
            if let Some(c) = p.contact_sante_travail.as_mut().filter(|_| cle == C::NomPrenomAffichage.into()) {
                c.nom_prenom_affichage = Some(texte);
            }
        }
    }
    /// La table, puis le numero d'adherent Conges Spectacles, les personnes, le SIREN et le NIC, les autres
    /// etablissements.
    fn deriver(p: &mut ChampsEntreprise, forcer: bool, source: &dyn Fn(CaseDeFiche) -> bool) -> R<Vec<FauteDeCase>> {
        let mut fautes = deriver_par_la_table::<Self>(p, forcer, source)?;
        // Le numero d'adherent Conges Spectacles s'ecrit dans sa forme (`conges_spectacles::forme_adherent`) : « 0123
        // 450001-f » est la meme valeur que « 0123450001F ».
        if source(documents::conges_spectacles::CLE_ADHERENT.into()) {
            if let Some(brut) = p.congesspectacles_adherent.as_mut() {
                let forme = documents::conges_spectacles::forme_adherent(brut);
                if forme != *brut {
                    *brut = forme;
                }
            }
        }
        deriver_personnes(p, forcer, source);
        deriver_siren_nic(p, source);
        if source(CaseEntreprise::Etablissements.into()) {
            fautes.extend(deriver_etablissements(p)?);
        }
        Ok(fautes)
    }
    fn nommer_neuve(_d: &ChampsEntreprise, _existants: &Self) -> R<Option<()>> {
        Ok(None)
    }
    fn existante<'a>(f: &'a mut Self, _cle: Option<&()>) -> Option<&'a mut Self> {
        Some(f)
    }
    fn ou_neuve<'a>(f: &'a mut Self, _cle: Option<&()>) -> R<&'a mut Self> {
        Ok(f)
    }
    fn contient(_f: &Self, _cle: &()) -> bool {
        false
    }
    fn montree(ctx: &Contexte, _cle: Option<&()>) -> Option<ChampsEntreprise> {
        Some(crate::etablissements::entreprise_montree(ctx))
    }
    fn brute<'a>(ctx: &'a Contexte, _cle: Option<&()>) -> Option<&'a FicheEntrepriseDatee> {
        Some(ctx.entreprise_brute())
    }
    /// L'entreprise n'a pas de liste ou revenir : pas d'« Annuler » ; ses gestes de la compagnie, sous « Avancé ».
    fn entete(ctx: &Contexte, _cle: Option<&()>, _p: &ChampsEntreprise) -> R<super::rendue::EnteteDeLaFiche> {
        super::rendue::entete_de_l_employeur(ctx)
    }
    fn proposer(plate: &mut ChampsEntreprise, changees: Option<&[CaseDeFiche]>) -> R<Vec<CaseDeFiche>> {
        let cp = plate.code_postal.clone();
        Ok(match super::rendue::proposer_la_commune(cp.as_ref().map(|c| c.as_ref()), &mut plate.commune_affichage, changees, CaseEntreprise::CodePostal.into())? {
            true => vec![CaseEntreprise::CommuneAffichage.into()],
            false => Vec::new(),
        })
    }
    fn differentes(a: &ChampsEntreprise, b: &ChampsEntreprise) -> Vec<CaseDeFiche> {
        a.cases_differentes(b)
    }
    /// LE TAUX AT/MP SAISI (`taux_atmp`, une ligne : `routes::atmp`) : le code risque s'ecrit sans point ni blanc
    /// (S21.G00.40.040, « 923AD » : sa saisie se range a sa lecture, `CodeRisqueAt::rangee`) ; la ligne est celle de la
    /// personne (`provenance`), sans notification. LA SIGNATURE DES COURRIELS COLLEE s'ecrit nettoyee de ce qui n'a rien a
    /// faire dans une signature (scripts, cadres, formulaires, gestionnaires d'evenements, liens `javascript:` :
    /// `envois::signature_courriel::nettoyer`, le meme menage qu'a l'envoi).
    fn ajuster(avant: &ChampsEntreprise, apres: &mut ChampsEntreprise) {
        if apres.courriel_signature != avant.courriel_signature {
            if let Some(s) = apres.courriel_signature.as_mut() {
                *s = envois::signature_courriel::nettoyer(s);
            }
        }
        if apres.taux_atmp == avant.taux_atmp {
            return;
        }
        let Some(t) = apres.taux_atmp.as_mut() else { return };
        t.provenance = Some(droit::fiche::ProvenanceAtmp::Saisie);
        t.notification = None;
    }
    /// L'ORGANISATION PATRONALE SAISIE se reconnait dans le bareme en vigueur au jour que l'ecran montre (`ctx.lue_au`,
    /// `Contexte::socle_au`), par son sigle ou un alias de sa couche (`Pile::organisation`, la seule porte), et s'ecrit
    /// par sa cle ; une organisation que ce bareme ne couvre pas est la faute de sa case. Une case qui ne change pas ne se
    /// relit pas ici (`avant` : la fiche que l'ecran a montree ; a la verification, vide : toute case se relit). Un bareme
    /// livre sans valeur ce jour-la (`droit::contexte::SansValeur`, que `socle_au` rend a part) : la faute de la case,
    /// avec les autres ; tout le reste remonte entier.
    ///
    /// L'ANNEXE DE LA CONVENTION SAISIE est une de celles de la convention de la structure (`Table::annexes_de`, les
    /// choix que la fiche offre) : une autre est la faute de sa case. Comme l'organisation, elle ne se relit que si elle
    /// ou la convention change : une annexe deja ecrite reste telle qu'elle est.
    fn reconnaitre(ctx: &Contexte, avant: &ChampsEntreprise, apres: &mut ChampsEntreprise) -> R<Vec<FauteDeCase>> {
        let mut fautes = Vec::new();
        if let Some(phrase) = annexe_hors_de_la_convention(avant, apres)? {
            fautes.push(FauteDeCase { case: CaseEntreprise::AnnexeConvention.into(), chemin: None, phrase });
        }
        let Some(nom) = apres.organisation_patronale.clone() else { return Ok(fautes) };
        if apres.organisation_patronale == avant.organisation_patronale {
            return Ok(fautes);
        }
        let an = ctx.lue_au.annee();
        let faute = |phrase: String| FauteDeCase { case: CaseEntreprise::OrganisationPatronale.into(), chemin: None, phrase };
        let pile = match ctx.socle_au(&ctx.lue_au)? {
            Ok(p) => p,
            Err(sans_valeur) => {
                fautes.push(faute(socle::echec::Echec::from(sans_valeur).phrase));
                return Ok(fautes);
            }
        };
        if let Some((cle, _)) = pile.organisation(&nom) {
            apres.organisation_patronale = Some(cle.clone());
            return Ok(fautes);
        }
        let connues: Vec<&str> = pile.par_organisation_patronale.keys().map(|k| k.as_str()).collect();
        let phrase = format!(
            "« {} » n'est pas une organisation que le barème {} couvre. Couvertes : {}.",
            nom,
            an,
            if connues.is_empty() { "aucune".to_string() } else { connues.join(", ") }
        );
        fautes.push(faute(phrase));
        Ok(fautes)
    }
    /// La ligne du taux AT/MP qui ne se lit pas comme la DSN le declare (`droit::bareme::taux_atmp_refuse`) ; une ligne
    /// ne se retire pas (une autre la remplace, a sa date).
    fn refuser(_ctx: &Contexte, _cle: Option<&()>, avant: &ChampsEntreprise, apres: &ChampsEntreprise) -> R<()> {
        if apres.taux_atmp == avant.taux_atmp {
            return Ok(());
        }
        let Some(t) = apres.taux_atmp.as_ref() else {
            return Err(socle::refus!("Accidents du travail (AT/MP) : une ligne ne se retire pas ; inscrivez celle qui la remplace, avec sa date. Rien n'a été enregistré."));
        };
        match droit::bareme::taux_atmp_refuse(t).map_err(|e| e.reclasser(Classe::Refuse))? {
            Some(m) => Err(socle::refus!("Accidents du travail (AT/MP) : {} Rien n'a été enregistré.", m)),
            None => Ok(()),
        }
    }
    /// Le jour fixe du versement des intermittents ; le taux AT/MP recu par la DSN que la saisie change, a la date de la
    /// saisie (`droit::bareme::taux_atmp_a_confirmer`).
    /// Un code APE de la NAF 2025 ne vaut qu'a partir de son entree en vigueur (`declarations::naf::vaut_a_partir_du`).
    fn au_plus_tot(avant: &ChampsEntreprise, apres: &ChampsEntreprise) -> R<Option<(Jour, String)>> {
        let Some(code) = apres.naf.as_ref().filter(|_| apres.naf != avant.naf) else { return Ok(None) };
        Ok(declarations::naf::vaut_a_partir_du(code)?.map(|j| {
            (j, format!("Proposé : le {}, quand la nomenclature NAF 2025 entre en vigueur ; avant, le code APE reste celui de l'ancienne nomenclature.", j.jj_mm_aaaa()))
        }))
    }

    fn usage(ctx: &Contexte, avant: &ChampsEntreprise, apres: &ChampsEntreprise) -> R<Option<String>> {
        let versement = apres
            .date_de_versement_intermittents
            .as_ref()
            .filter(|neuf| Some(*neuf) != avant.date_de_versement_intermittents.as_ref())
            .and_then(|neuf| neuf.a_confirmer_pour_les_intermittents());
        let atmp = match apres.taux_atmp.as_ref().filter(|_| apres.taux_atmp != avant.taux_atmp) {
            Some(t) => {
                let recue = t.depuis.and_then(|d| ctx.entreprise_au(&d).taux_atmp);
                droit::bareme::taux_atmp_a_confirmer(recue.as_ref(), t).map_err(|e| e.reclasser(Classe::Refuse))?
            }
            None => None,
        };
        let phrases: Vec<String> = versement.into_iter().chain(atmp).chain(urssaf_a_confirmer(avant, apres)?).collect();
        Ok((!phrases.is_empty()).then(|| phrases.join(" ")))
    }
    fn a_dater_a_part(avant: &ChampsEntreprise, apres: &ChampsEntreprise) -> Vec<ChangementDit> {
        let liste = |e: &ChampsEntreprise| e.etablissements.iter().flatten().cloned().collect::<Vec<_>>();
        crate::etablissements::a_dater(&liste(avant), &liste(apres)).iter().map(crate::etablissements::Changement::dit).collect()
    }
    /// Les autres etablissements (`routes::etablissements`), et la ligne du taux AT/MP, a sa propre date
    /// (`ecrire_ligne_atmp`).
    fn ecrire_a_part(ctx: &Contexte, brute: &mut Self, apres: &ChampsEntreprise, depuis: Option<Jour>, note: Option<&str>) -> R<bool> {
        let montree = brute.au(&ctx.lue_au);
        let mut ecrit = false;
        if montree.etablissements != apres.etablissements {
            let avant = brute.etablissements.clone();
            let liste: Vec<droit::fiche::Etablissement> = apres.etablissements.iter().flatten().cloned().collect();
            crate::etablissements::ecrire(ctx, brute, apres, &liste, depuis, note)?;
            ecrit |= brute.etablissements != avant;
        }
        if montree.taux_atmp != apres.taux_atmp {
            if let Some(t) = apres.taux_atmp.clone() {
                ecrit |= ecrire_ligne_atmp(brute, t, note)?;
            }
        }
        Ok(ecrit)
    }
    /// UN CODE RISQUE « TC » INSCRIT SANS TAUX (siege ou autre etablissement) prend aussitot le taux collectif de
    /// l'arrete de l'annee, comme a l'ouverture (`routes::atmp::inscrire_l_arrete`, la meme regle et la meme ecriture) :
    /// la paie n'attend pas la prochaine ouverture.
    fn apres_ecriture(ctx: &Contexte, _cle: Option<&()>, ecrites: &[CaseDeFiche]) -> R<Vec<String>> {
        if !ecrites.iter().any(|c| Self::a_part().contains(c)) {
            return Ok(Vec::new());
        }
        let mut dit = Vec::new();
        let an = ctx.aujourdhui.annee();
        for an in an.jusqu_a(an.suivante()?) {
            let (inscrit, a_l_ancien) = crate::atmp::inscrire_l_arrete(ctx, an)?;
            dit.extend(inscrit.into_iter().chain(a_l_ancien));
        }
        dit.extend(crate::atmp::mois_declares_a_l_ancien_taux(ctx)?);
        Ok(dit)
    }
}

/// UNE AUTRE URSSAF QUE CELLE DU CODE POSTAL se confirme avant d'ecrire : celle du territoire recoit normalement DPAE et
/// DSN (`declarations::urssaf::BaseUrssaf::du_code_postal`), et une Urssaf qui ne gere pas la compagnie peut faire rejeter
/// ses declarations. La phrase dit les deux ; aucune quand le code ne change pas, est vide ou est celui du code postal.
fn urssaf_a_confirmer(avant: &ChampsEntreprise, apres: &ChampsEntreprise) -> R<Option<String>> {
    let Some(choisi) = apres.code_urssaf.as_deref().filter(|c| !c.trim().is_empty() && apres.code_urssaf != avant.code_urssaf) else { return Ok(None) };
    let urssaf = declarations::urssaf::base()?;
    let Some(deduit) = apres.code_postal.portee().and_then(|cp| urssaf.du_code_postal(cp)) else { return Ok(None) };
    if deduit.to_string() == choisi.trim() {
        return Ok(None);
    }
    let nom = |code: &str| match urssaf.organismes.iter().find(|o| o.code.to_string() == code) {
        Some(o) => format!("{} — {}", code, o.nom),
        None => code.to_string(),
    };
    Ok(Some(format!(
        "Selon l'adresse, vos déclarations vont à l'Urssaf {} ; vous choisissez {}. Une Urssaf qui ne vous gère pas peut faire rejeter vos déclarations.",
        nom(&deduit.to_string()),
        nom(choisi.trim())
    )))
}

/// UNE LIGNE DU TAUX AT/MP DU SIEGE S'ECRIT A SA DATE (`depuis`, celle de la notification), dans la case datee
/// (`droit::fiche::dater`) : avant elle, la case garde ce qu'elle disait (vide, si elle ne disait rien) ; une ligne au
/// meme jour est remplacee (`FicheDatee::changer`, `premiere_datee`). La meme ligne n'ecrit rien. Le seul endroit qui
/// ecrit la case, quelle que soit la source
/// (`routes::atmp`). Rend vrai si elle a change.
pub(crate) fn ecrire_ligne_atmp(brute: &mut FicheEntrepriseDatee, t: droit::fiche::TauxAtmp, note: Option<&str>) -> R<bool> {
    let depuis = t.depuis.ok_or_else(|| socle::refus!("Accidents du travail (AT/MP) : la ligne dit à partir de quand elle vaut. Rien n'a été enregistré."))?;
    // La meme ligne ; ou une saisie qui redit la ligne que la notification ou l'arrete a ecrite : celle-ci garde sa
    // provenance.
    let deja = brute.taux_atmp.as_deref().and_then(|l| droit::fiche::valeur_au(l, &depuis));
    if deja.as_ref() == Some(&t) || (t.provenance == Some(droit::fiche::ProvenanceAtmp::Saisie) && deja.as_ref().is_some_and(|d| droit::bareme::meme_taux_atmp(d, &t))) {
        return Ok(false);
    }
    droit::fiche::FicheDatee::changer(brute, droit::fiche::ChangementEntreprise::TauxAtmp(Some(t)), Some(&depuis), true, note, None);
    Ok(true)
}

/// UNE LIGNE DU TAUX AT/MP QU'UNE SOURCE DONNE (l'import, la notification recue, l'arrete : `routes::atmp`), ecrite
/// dans la fiche Employeur (`ecrire_ligne_atmp`), l'ancien fichier sauvegarde. `None` : elle n'a pas change ; sinon ce que
/// `suivre_le_taux_atmp` rend.
pub(crate) fn inscrire_taux_atmp(ctx: &Contexte, t: droit::fiche::TauxAtmp, note: &str) -> R<Option<Vec<String>>> {
    let mut contenu = lire_fichier::<FicheEntrepriseDatee>(ctx)?;
    let avant = lire_fichier::<FicheEntrepriseDatee>(ctx)?;
    if !ecrire_ligne_atmp(&mut contenu, t, Some(note))? {
        return Ok(None);
    }
    ecrire_fichier::<FicheEntrepriseDatee>(ctx, &contenu)?;
    suivre_le_taux_atmp(ctx, &avant).map(Some)
}

/// Apres une ligne AT/MP ecrite dans la fiche Employeur, qui etait `avant` : les chapitres que son absence refusait se
/// reessaient, et les paies prennent le taux (`routes::atmp::recalculer_au_nouveau_taux`, qui dit celles qui ne l'ont pas
/// pris), dans un brouillon ; une panne remet la fiche comme avant.
fn suivre_le_taux_atmp(ctx: &Contexte, avant: &FicheEntrepriseDatee) -> R<Vec<String>> {
    let brouillon = engagement::stock::Brouillon::au_besoin(&ctx.racine);
    let restent = ou_comme_avant::<FicheEntrepriseDatee, _>(ctx, avant, || {
        reessayer_les_refus(ctx, None)?;
        crate::atmp::recalculer_au_nouveau_taux(ctx)
    })?;
    if let Some(b) = brouillon {
        b.ecrire()?;
    }
    Ok(restent)
}

/// LES LIGNES DES AUTRES ETABLISSEMENTS QUE LE MOTEUR CHANGE (le taux collectif de l'arrete, `routes::atmp`), ecrites
/// comme celles de l'ecran (`routes::etablissements::ecrire`), a partir de `depuis`, l'ancien fichier sauvegarde. Rend ce que
/// `suivre_le_taux_atmp` rend.
pub(crate) fn inscrire_etablissements(ctx: &Contexte, liste: &[droit::fiche::Etablissement], depuis: Jour, note: &str) -> R<Vec<String>> {
    let mut contenu = lire_fichier::<FicheEntrepriseDatee>(ctx)?;
    let avant = lire_fichier::<FicheEntrepriseDatee>(ctx)?;
    let siege = contenu.au(&depuis);
    crate::etablissements::ecrire(ctx, &mut contenu, &siege, liste, Some(depuis), Some(note))?;
    ecrire_fichier::<FicheEntrepriseDatee>(ctx, &contenu)?;
    suivre_le_taux_atmp(ctx, &avant)
}

impl SorteDeFiche for FicheSalarieDatee {
    const NOM: NomDeFiche = NomDeFiche::Salarie;
    const FICHIER: socle::fichiers::CheminRelatif = droit::contexte::SALARIES;
    type Fichier = droit::fiche::Salaries;
    type Cle = IdSalarie;
    /// Le matricule que `completer_neuve` donne d'office (`matricule_d_office`) ; aucun quand il est dit.
    type Memoire = Option<droit::fiche::Matricule>;

    fn cle_dite(cle: &IdSalarie) -> String {
        cle.to_string()
    }
    fn nommee(cle: IdSalarie) -> FicheNommee {
        FicheNommee::Salarie(cle)
    }
    fn salarie(cle: &IdSalarie) -> Option<&IdSalarie> {
        Some(cle)
    }
    /// L'IDENTITE CHANGEE d'un salarie dont un contrat court ou vient : ce qui en est parti porte l'ancienne. La DPAE la
    /// declare (code du travail, R. 1221-1, 2° : `atelier/reference/sources/code-du-travail/xml/R1221-1.xml`).
    fn apres_ecriture(ctx: &Contexte, cle: Option<&IdSalarie>, ecrites: &[CaseDeFiche]) -> R<Vec<String>> {
        use droit::fiche::CaseSalarie as S;
        use engagement::departs::Envoi;
        const IDENTITE: [S; 7] = [S::Nir, S::Nom, S::Prenom, S::Sexe, S::DateNaissance, S::LieuNaissance, S::DepartementNaissance];
        if !ecrites.iter().any(|c| IDENTITE.iter().any(|i| CaseDeFiche::from(*i) == *c)) {
            return Ok(Vec::new());
        }
        let departs = envois::journal::lu(&ctx.racine)?.departs;
        let stock = engagement::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?;
        let (mut dpae, mut contrat) = (false, false);
        let courant = ctx.aujourdhui.mois_civil();
        for m in stock.mois_saisis(socle::mois::Mois::du_jour(&ctx.aujourdhui))?.into_iter().filter(|m| *m >= courant) {
            for o in stock.du_mois(m)? {
                let carte = &o.brut.saisie.carte;
                let (Some(sien), Some(numero)) = (&carte.salarie, &carte.numero) else { continue };
                if Some(sien) == cle && o.brut.non_actif.is_none() {
                    dpae |= departs.de(sien, numero).iter().any(|d| d.envoi == Envoi::Dpae);
                    contrat |= !departs.papiers(sien, numero).is_empty();
                }
            }
        }
        let parti = match (dpae, contrat) {
            (false, false) => return Ok(Vec::new()),
            (true, false) => "La DPAE garde",
            (false, true) => "Le contrat garde",
            (true, true) => "DPAE et contrat gardent",
        };
        Ok(vec![format!("{} l'ancienne identité.", parti)])
    }
    fn a_juger(p: &ChampsSalarie) -> FicheAJuger<'_> {
        FicheAJuger::Salarie(p)
    }
    fn proposee(p: ChampsSalarie) -> FicheProposee {
        FicheProposee::Salarie(p)
    }
    fn de_la_proposee(f: &mut FicheProposee) -> Option<&mut ChampsSalarie> {
        match f {
            FicheProposee::Salarie(p) => Some(p),
            FicheProposee::Entreprise(_) | FicheProposee::Spectacle(_) => None,
        }
    }
    fn est_vide(p: &ChampsSalarie) -> bool {
        p.est_vide()
    }
    /// La table, puis le departement de naissance, les initiales du contrat et la nationalite DSN : le departement et les
    /// initiales ne s'ecrivent que dans une case vide, quelles que soient les cases `source`.
    fn deriver(p: &mut ChampsSalarie, forcer: bool, source: &dyn Fn(CaseDeFiche) -> bool) -> R<Vec<FauteDeCase>> {
        use droit::fiche::CaseSalarie as S;
        let mut fautes = deriver_par_la_table::<Self>(p, forcer, source)?;
        // LE DEPARTEMENT DE NAISSANCE SE LIT DANS LE NIR (regle 2 : la page le montre, le moteur l'ecrit) : ses 6e et 7e
        // caracteres sont le departement de naissance, 99 pour une personne nee a l'etranger (S21.G00.30.001 et .014,
        // `atelier/reference/norme-dsn/texte-2027/bloc-S21.G00.30.txt`). Il ne s'ecrit que dans une case vide : une
        // valeur saisie qui le contredit se dit (`champs::verifier_fiche`), elle ne se remplace pas.
        if p.departement_naissance.is_none() {
            if let Some(dep) = p.nir.dite().and_then(|n| champs::departement_du_nir(n.as_ref())) {
                match FauteDeCase::pose::<droit::fiche::ChangementSalarie>(S::DepartementNaissance.into(), &dep) {
                    Ok(ch) => FicheSalarieDatee::appliquer(p, ch),
                    Err(f) => fautes.push(f),
                }
            }
        }
        // Les initiales du contrat se lisent dans le nom declare, lui-meme derive du nom saisi.
        if p.initiales_contrat.remplie().is_none() {
            let lettres: String = p.nom.portee().into_iter().flat_map(str::chars).filter(|c| c.is_ascii_uppercase()).take(2).collect();
            if !lettres.is_empty() {
                p.initiales_contrat = Some(lettres);
            }
        }
        // LA NATIONALITE DSN SE DEDUIT DU PAYS : avec un pays de nationalite de la liste, la case 30.013 ne se choisit
        // plus, le moteur l'ecrit (`droit::nationalite::codification`). Sans pays, ou avec un pays inconnu (qui se dit sur
        // sa case), la case reste ce qu'elle est.
        if source(S::PaysNationalite.into()) {
            if let Some(code) = p.pays_nationalite.dite() {
                if let Some(pays) = socle::pays::du_code(code.as_ref())? {
                    let attendu = droit::nationalite::codification(&pays);
                    if p.code_nationalite_dsn != Some(attendu) {
                        p.code_nationalite_dsn = Some(attendu);
                    }
                }
            }
        }
        Ok(fautes)
    }
    /// Le nom (declare, sinon lisible, sinon le nom d'usage ou le pseudonyme : un certificat ou une AEM peuvent ne porter
    /// qu'eux), puis le nom et le prenom.
    fn candidats_de_cle(p: &ChampsSalarie) -> Vec<String> {
        let dit = |t: Option<&str>| t.map(str::trim).filter(|t| !t.is_empty()).map(|t| propre(t, false));
        let base = dit(p.nom.portee())
            .or_else(|| dit(p.nom_affichage.portee()))
            .or_else(|| dit(p.nom_usage.portee()))
            .or_else(|| dit(p.pseudonyme.portee()));
        let prenom = dit(p.prenom.portee()).or_else(|| dit(p.prenom_affichage.portee()));
        let ensemble = base.as_ref().map(|b| format!("{}-{}", b, prenom.iter().cloned().collect::<String>()));
        base.into_iter().chain(ensemble).collect()
    }
    fn nommer_neuve(d: &ChampsSalarie, existants: &droit::fiche::Salaries) -> R<Option<IdSalarie>> {
        cle_neuve::<Self>(d, existants, IdSalarie::lire).map(Some)
    }
    fn existante<'a>(f: &'a mut droit::fiche::Salaries, cle: Option<&IdSalarie>) -> Option<&'a mut Self> {
        f.fiches.get_mut(cle?)
    }
    fn ou_neuve<'a>(f: &'a mut droit::fiche::Salaries, cle: Option<&IdSalarie>) -> R<&'a mut Self> {
        let cle = cle.ok_or_else(|| socle::refus!("Une fiche de salarié se nomme par sa clé."))?;
        Ok(f.fiches.entry(cle.clone()).or_default())
    }
    fn contient(f: &droit::fiche::Salaries, cle: &IdSalarie) -> bool {
        f.fiches.contains_key(cle) || f.illisibles.contains_key(cle.as_str())
    }
    fn montree(ctx: &Contexte, cle: Option<&IdSalarie>) -> Option<ChampsSalarie> {
        ctx.salaries.get(cle?).map(|f| Self::retenue(f.champs.clone()))
    }
    fn brute<'a>(ctx: &'a Contexte, cle: Option<&IdSalarie>) -> Option<&'a FicheSalarieDatee> {
        ctx.salarie_brut(cle?)
    }
    fn entete(ctx: &Contexte, cle: Option<&IdSalarie>, p: &ChampsSalarie) -> R<super::rendue::EnteteDeLaFiche> {
        super::rendue::entete_du_salarie(ctx, cle, p)
    }
    fn reprendre_la_saisie(ctx: &Contexte, changees: &[CaseDeFiche], plate: &mut ChampsSalarie, fautes: &mut Vec<FauteDeCase>) -> R<Vec<CaseDeFiche>> {
        super::rendue::reprendre_le_salarie(ctx, changees, plate, fautes)
    }
    fn proposer(plate: &mut ChampsSalarie, changees: Option<&[CaseDeFiche]>) -> R<Vec<CaseDeFiche>> {
        super::rendue::proposer_au_salarie(plate, changees)
    }
    fn differentes(a: &ChampsSalarie, b: &ChampsSalarie) -> Vec<CaseDeFiche> {
        a.cases_differentes(b)
    }
    fn retenue(p: ChampsSalarie) -> ChampsSalarie {
        ChampsSalarie { actif: Some(!p.archivee()), ..p }
    }
    fn refuser(ctx: &Contexte, cle: Option<&IdSalarie>, avant: &ChampsSalarie, apres: &ChampsSalarie) -> R<()> {
        // LE MATRICULE D'UN SALARIE SANS NIR NE SE CHANGE PAS : il finit son numero technique temporaire.
        if let (Some(_), Some(a), Some(b)) = (cle, avant.code_salarie.remplie(), apres.code_salarie.remplie()) {
            // Un NIR a saisir de nouveau en est un : le matricule ne finit aucun numero provisoire.
            let illisible = cle.and_then(|k| ctx.salarie_brut(k)).is_some_and(|f| droit::fiche::porte_un_illisible(f.nir.as_deref()));
            if a != b && !illisible && apres.nir.portee().is_none() && avant.nir.portee().is_none() {
                return Err(socle::refus!(
                    "Le matricule de cette fiche passerait de {} à {}, et le salarié n'a pas de numéro de sécurité sociale : il est \
                     déclaré sous un numéro provisoire qui finit par son matricule. Le changer ferait de lui une deuxième personne pour \
                     les organismes. Saisissez d'abord le numéro que la caisse lui a donné.",
                    a, b
                ));
            }
        }
        // UN NIR, UNE PERSONNE : `forcer` ne leve pas ce refus.
        if let Some(nir) = apres.nir.dite() {
            let autres: Vec<&str> =
                ctx.salaries.iter().filter(|(k, s)| Some(*k) != cle && s.nir.dite() == Some(nir)).map(|(k, _)| k.as_str()).collect();
            if !autres.is_empty() {
                return Err(socle::refus!(
                    "Le NIR {} est déjà celui de la fiche {}. Un NIR désigne une personne et une seule : complétez ou désarchivez cette \
                     fiche-là plutôt que d'en créer une seconde.",
                    nir,
                    autres.join(", ")
                ));
            }
        }
        // UN MATRICULE, UN SALARIE : la DSN rapproche chaque salarie de ses declarations par son matricule (S21.G00.30.019,
        // dont « le choix de la valeur revient a l'employeur », `norme-dsn/texte/bloc-S21.G00.30.txt`, l. 327-329) ; deux
        // fiches au meme matricule s'y confondraient. `forcer` ne leve pas ce refus.
        if let Some(matricule) = apres.code_salarie.remplie().map(str::trim).filter(|m| !m.is_empty()) {
            let porteur = ctx.salaries.iter().find(|(k, s)| Some(*k) != cle && s.code_salarie.portee().is_some_and(|m| m.trim() == matricule));
            if let Some((k, s)) = porteur {
                let qui = match s.nomme() {
                    Some(n) => n,
                    None => k.to_string(),
                };
                return Err(socle::refus!(
                    "Le matricule {} est déjà celui de {} (fiche {}). Un matricule désigne un salarié et un seul : la DSN \
rapproche chacun de ses déclarations par lui. En choisir un autre, ou laisser la case vide pour prendre le suivant.",
                    matricule, qui, k
                ));
            }
        }
        Ok(())
    }
    fn completer_neuve(ctx: &Contexte, plate: &mut ChampsSalarie) -> R<Option<droit::fiche::Matricule>> {
        // Le matricule d'une fiche neuve : le suivant, que la fiche garde comme donne d'office (`matricule_d_office` : une
        // DSN reprise qui arrive le remplace, `importation::matricules`). Un matricule saisi ou lu est garde tel quel, et
        // n'est pas d'office. L'ANCIENNETE PART DE L'EMBAUCHE, pas du jour de la fiche : la validation du premier
        // engagement la pose (`anciennete_a_l_embauche`).
        if plate.code_salarie.remplie().map(str::trim).is_none_or(str::is_empty) {
            let m = matricule_suivant(&lire_fichier::<FicheSalarieDatee>(ctx)?)?;
            plate.code_salarie = Some(m.clone());
            return Ok(Some(m));
        }
        Ok(None)
    }
    fn memoriser(brute: &mut FicheSalarieDatee, memoire: Option<droit::fiche::Matricule>) {
        brute.matricule_d_office = memoire;
    }
}

impl SorteDeFiche for FicheSpectacleDatee {
    const NOM: NomDeFiche = NomDeFiche::Spectacle;
    const FICHIER: socle::fichiers::CheminRelatif = droit::contexte::SPECTACLES;
    type Fichier = droit::fiche::Spectacles;
    type Cle = IdSpectacle;
    type Memoire = ();

    fn cle_dite(cle: &IdSpectacle) -> String {
        cle.to_string()
    }
    fn nommee(cle: IdSpectacle) -> FicheNommee {
        FicheNommee::Spectacle(cle)
    }
    fn a_juger(p: &ChampsSpectacle) -> FicheAJuger<'_> {
        FicheAJuger::Spectacle(p)
    }
    fn proposee(p: ChampsSpectacle) -> FicheProposee {
        FicheProposee::Spectacle(p)
    }
    fn de_la_proposee(f: &mut FicheProposee) -> Option<&mut ChampsSpectacle> {
        match f {
            FicheProposee::Spectacle(p) => Some(p),
            FicheProposee::Entreprise(_) | FicheProposee::Salarie(_) => None,
        }
    }
    fn est_vide(p: &ChampsSpectacle) -> bool {
        p.est_vide()
    }
    /// Le titre (pas « A COMPLETER »), sinon le numero d'objet.
    fn candidats_de_cle(p: &ChampsSpectacle) -> Vec<String> {
        let titre = p.titre.portee().map(str::trim).filter(|t| !t.is_empty() && !t.eq_ignore_ascii_case(A_COMPLETER));
        match (titre, p.numero_objet.dite()) {
            (Some(t), _) => vec![propre(t, true)],
            (None, Some(n)) => vec![format!("objet-{}", n)],
            (None, None) => Vec::new(),
        }
    }
    fn nommer_neuve(d: &ChampsSpectacle, existants: &droit::fiche::Spectacles) -> R<Option<IdSpectacle>> {
        cle_neuve::<Self>(d, existants, IdSpectacle::lire).map(Some)
    }
    fn existante<'a>(f: &'a mut droit::fiche::Spectacles, cle: Option<&IdSpectacle>) -> Option<&'a mut Self> {
        f.fiches.get_mut(cle?)
    }
    fn ou_neuve<'a>(f: &'a mut droit::fiche::Spectacles, cle: Option<&IdSpectacle>) -> R<&'a mut Self> {
        let cle = cle.ok_or_else(|| socle::refus!("Une fiche de spectacle se nomme par sa clé."))?;
        Ok(f.fiches.entry(cle.clone()).or_default())
    }
    fn contient(f: &droit::fiche::Spectacles, cle: &IdSpectacle) -> bool {
        f.fiches.contains_key(cle) || f.illisibles.contains_key(cle.as_str())
    }
    fn montree(ctx: &Contexte, cle: Option<&IdSpectacle>) -> Option<ChampsSpectacle> {
        ctx.spectacles.get(cle?).cloned().map(Self::retenue)
    }
    fn brute<'a>(ctx: &'a Contexte, cle: Option<&IdSpectacle>) -> Option<&'a FicheSpectacleDatee> {
        ctx.spectacle_brut(cle?.as_str())
    }
    /// L'EN-TETE D'UN SPECTACLE : son titre (« Nouveau spectacle » pour une fiche neuve, « Spectacle à nommer » pour un
    /// numero que l'import a lu sans titre, sinon le titre, ou la cle), puis son numero d'objet, ou sa cle.
    /// Une fiche titree montre son cout de l'annee, que la route `couts` range par titre.
    fn entete(ctx: &Contexte, cle: Option<&IdSpectacle>, p: &ChampsSpectacle) -> R<super::rendue::EnteteDeLaFiche> {
        let titre = p.titre.as_deref().filter(|t| !t.is_empty());
        // Le cout se lit sous le titre tel que `couts` le range.
        let cout = titre.map(str::to_string);
        let numero = p.ecrite(droit::fiche::CaseSpectacle::NumeroObjet.into()).mot().map(|t| t.trim().to_string()).filter(|t| !t.is_empty());
        let titre = titre.map(str::trim).filter(|t| !t.is_empty());
        Ok(match cle {
            None => super::rendue::EnteteDeLaFiche::de("Nouveau spectacle".to_string(), None, None),
            Some(c) => {
                let titre = match titre {
                    Some(t) if !crate::ouverture::a_nommer(Some(t)) => t.to_string(),
                    Some(_) => "Spectacle à nommer".to_string(),
                    None => Self::cle_dite(c),
                };
                let sous_titre = match numero {
                    Some(n) => n,
                    None => Self::cle_dite(c),
                };
                super::rendue::EnteteDeLaFiche::de(titre, Some(sous_titre), None).coutant(ctx, cout, None)
            }
        })
    }
    fn differentes(a: &ChampsSpectacle, b: &ChampsSpectacle) -> Vec<CaseDeFiche> {
        a.cases_differentes(b)
    }
    fn retenue(p: ChampsSpectacle) -> ChampsSpectacle {
        ChampsSpectacle { actif: Some(!p.archivee()), ..p }
    }
    fn refuser(ctx: &Contexte, cle: Option<&IdSpectacle>, _avant: &ChampsSpectacle, apres: &ChampsSpectacle) -> R<()> {
        // UN NUMERO D'OBJET, UN SPECTACLE : France Travail l'attribue « pour chaque spectacle ou chaque production » et il
        // « permet d'identifier toutes les personnes ayant travaille » dessus (S21.G00.40.050,
        // `norme-dsn/texte/bloc-S21.G00.40.txt`, l. 1379-1385) ; deux fiches au meme numero se confondraient dans la DSN.
        // `forcer` ne leve pas ce refus.
        let Some(numero) = apres.numero_objet.dite() else { return Ok(()) };
        let porteur = ctx.spectacles.iter().find(|(k, s)| Some(*k) != cle && s.numero_objet.dite().is_some_and(|n| n.meme(numero)));
        if let Some((k, s)) = porteur {
            let qui = match s.titre.remplie().filter(|t| !t.trim().is_empty() && !t.trim().eq_ignore_ascii_case(A_COMPLETER)) {
                Some(t) => format!("du spectacle « {} » (fiche {})", t, k),
                None => format!("de la fiche {}", k),
            };
            return Err(socle::refus!(
                "Le numéro d'objet {} est déjà celui {}. Un numéro d'objet désigne un spectacle et un seul : complétez \
cette fiche-là, ou corrigez le numéro.",
                numero, qui
            ));
        }
        Ok(())
    }
}

/// Le fichier de la fiche `F` de la compagnie, lu par sa forme ; absent, il est vide (une compagnie sans fiche encore).
pub(crate) fn lire_fichier<F: SorteDeFiche>(ctx: &Contexte) -> R<F::Fichier> {
    let chemin = F::FICHIER.dans(&ctx.racine);
    if !chemin.exists() {
        return Ok(F::Fichier::default());
    }
    mur::lire_fiche_posee(&chemin, F::NOM)
}

/// Le fichier ecrit, l'ancien sauvegarde.
pub(crate) fn ecrire_fichier<F: SorteDeFiche>(ctx: &Contexte, fichier: &F::Fichier) -> R<()> {
    let chemin = F::FICHIER.dans(&ctx.racine);
    sauver_avant(&chemin)?;
    ecrire(&chemin, fichier)
}

/// Le prochain matricule (S21.G00.30.019, que l'employeur choisit : `norme-dsn/texte-2027/bloc-S21.G00.30.txt`) : le
/// plus grand code salarie numerique que le fichier porte, plus un. Chaque valeur datee compte. Le matricule d'un
/// salarie supprime (`supprimer-salarie` : rien n'est jamais parti sous lui) peut donc se redonner.
fn matricule_suivant(salaries: &droit::fiche::Salaries) -> R<droit::fiche::Matricule> {
    droit::fiche::Matricule::suivant(salaries.matricules().iter().map(|m| &**m))
}

// ------------------------------------------------------------------ la saisie

/// LA FICHE `plate` TELLE QUE L'ECRAN LA MONTRE, sa forme lisible comblee (`champs::a_combler`) : une fiche d'avant ne
/// porte que la forme declaree, et l'ecran propose une forme lisible de depart. Rien n'est ecrit pour autant.
pub(crate) fn comblee<F: SorteDeFiche>(plate: &F::Plate) -> R<F::Plate> {
    let mut montree = plate.clone();
    for c in champs::a_combler(plate)? {
        match c.bloc {
            None => match FauteDeCase::pose::<F::Changement>(c.cle, &c.texte) {
                Ok(ch) => F::appliquer(&mut montree, ch),
                Err(f) => return Err(erreur(Classe::Refuse, socle::mots!("La forme lisible « {} » ne se lit pas : {}", c.cle, f.phrase))),
            },
            Some(b) => F::combler_dans_un_bloc(&mut montree, b, c.cle, c.texte),
        }
    }
    Ok(montree)
}

/// UNE FICHE TAPEE : la fiche typee, chaque case lue par sa porte (`droit::fiche::Changements::lire`), et les fautes de
/// ses cases.
pub(crate) struct Tapee<P> {
    pub(crate) fiche: P,
    pub(crate) fautes: Vec<FauteDeCase>,
}

// ------------------------------------------------------------------ la derivation

/// LA FORME DECLAREE DE CHAQUE LIGNE DE `champs-base.json` QUI SE DEDUIT D'UNE FORME LISIBLE (`derive_de`) dont la case
/// est une `source` : le texte lisible normalise (`champs::normaliser`) ; une forme declaree saisie elle-meme (celle-la, ou
/// une case `Officiel` sans forme lisible, le nom d'usage) se normalise de ce qu'on y a tape. Le resultat est lu par le type de la case declaree (la porte
/// d'un changement, `FauteDeCase::pose`). Sans `forcer`, seul ce qui est vide ou ne respecte pas sa norme se refait. Ce que
/// le type refuse est la faute de la case declaree, dite sur sa forme lisible (`champs::des_fautes`).
fn deriver_par_la_table<F: SorteDeFiche>(p: &mut F::Plate, forcer: bool, source: &dyn Fn(CaseDeFiche) -> bool) -> R<Vec<FauteDeCase>> {
    let mut fautes = Vec::new();
    for c in cases_des_fiches::fiche(F::NOM)? {
        // La forme declaree saisie elle-meme, comme on l'ecrit (« Louise », « Dupont-Lévy ») : c'est elle qui se declare
        // normalisee, en capitales sans accents ; la saisie ne se refuse pas pour cela. Sinon, la forme lisible qu'on vient
        // de saisir, dont elle se deduit (`derive_de`).
        let se_normalise = c.derive_de.is_some() || c.sorte() == Some(droit::fiche::SorteDeCase::Officiel);
        let saisie = match (se_normalise && source(c.cle), p.ecrite(c.cle)) {
            (true, MotEcrit::Mot(d)) if !d.is_empty() => Some(d),
            _ => None,
        };
        let lisible = match (saisie, c.derive_de) {
            (Some(d), _) => d,
            (None, Some(src)) => match (source(src), p.ecrite(src)) {
                (true, MotEcrit::Mot(l)) if !l.is_empty() => l,
                _ => continue,
            },
            (None, None) => continue,
        };
        let attendu = champs::normaliser(&c, &lisible)?;
        match p.ecrite(c.cle) {
            MotEcrit::Mot(t) if t == attendu => continue,
            MotEcrit::Mot(t) if !t.is_empty() && !forcer && champs::faute_de_norme(&c, &t)?.is_none() => continue,
            _ => {}
        }
        match FauteDeCase::pose::<F::Changement>(c.cle, &attendu) {
            Ok(ch) => F::appliquer(p, ch),
            Err(f) => fautes.push(f),
        }
    }
    Ok(fautes)
}

/// Sans accents, en capitales, espaces resserrees.
fn capitales(t: &str) -> String {
    let t: String = champs::sans_accents(t).chars().flat_map(char::to_uppercase).collect();
    t.split(socle::texte::blanc).filter(|m| !m.is_empty()).collect::<Vec<_>>().join(" ")
}

/// Le texte dit d'une case texte, sans ses blancs autour.
fn texte(t: &Option<String>) -> Option<&str> {
    t.portee().map(str::trim).filter(|t| !t.is_empty())
}

/// Les formes declarees du signataire et des contacts. LE CONTACT DSN ET CELUI DE LA MEDECINE DU TRAVAIL INTERNE : la
/// norme les ecrit en « nom et prenom » en une seule rubrique (S20.G00.07.001, `norme-dsn/texte/bloc-S20.G00.07.txt`
/// l. 63-71) ; la fiche les saisit en une case (`nom_prenom_affichage`), dont la forme declaree est la meme en capitales
/// sans accents.
fn deriver_personnes(p: &mut ChampsEntreprise, forcer: bool, source: &dyn Fn(CaseDeFiche) -> bool) {
    let poser = |declaree: &mut Option<String>, lisible: &Option<String>| {
        if let Some(l) = texte(lisible).map(capitales) {
            if forcer || texte(declaree).is_none() {
                *declaree = Some(l);
            }
        }
    };
    if source(CaseEntreprise::Signataire.into()) {
        if let Some(s) = p.signataire.as_mut() {
            poser(&mut s.nom, &s.nom_affichage.clone());
            poser(&mut s.prenom, &s.prenom_affichage.clone());
        }
    }
    if source(CaseEntreprise::DeclarantDsn.into()) {
        if let Some(d) = p.declarant_dsn.as_mut() {
            poser(&mut d.nom_prenom, &d.nom_prenom_affichage.clone());
        }
    }
    if source(CaseEntreprise::ContactSanteTravail.into()) {
        if let Some(c) = p.contact_sante_travail.as_mut() {
            poser(&mut c.nom_prenom, &c.nom_prenom_affichage.clone());
        }
    }
}

/// LE SIREN ET LE NIC SE DEDUISENT DU SIRET (regle 2 : la page ne les pose pas) : le SIRET est le SIREN (9 chiffres) suivi
/// du NIC (5 chiffres) -- c'est sa definition (INSEE), aucune valeur ne se devine. Un SIRET hors de sa forme s'est refuse
/// a la porte.
fn deriver_siren_nic(p: &mut ChampsEntreprise, source: &dyn Fn(CaseDeFiche) -> bool) {
    if !source(CaseEntreprise::Siret.into()) {
        return;
    }
    let Some(siret) = p.siret.clone() else { return };
    let (siren, nic) = (siret.siren(), siret.nic());
    if p.siren.as_ref() != Some(&siren) {
        p.siren = Some(siren);
    }
    if p.nic.as_ref() != Some(&nic) {
        p.nic = Some(nic);
    }
}

/// LES AUTRES ETABLISSEMENTS S'ECRIVENT COMME LE SIEGE : le NIC se lit dans le SIRET (ses cinq derniers chiffres),
/// l'adresse et la commune declarees se fabriquent depuis leur forme lisible comme celles du siege (`champs::normaliser`
/// de sa ligne), puis se lisent par leur type (ce qu'il refuse se dit, l'etablissement nomme) ; l'ancienne forme du
/// versement mobilite se reecrit dans la neuve. Le code risque et le taux se sont types a la porte.
fn deriver_etablissements(p: &mut ChampsEntreprise) -> R<Vec<FauteDeCase>> {
    use droit::fiche::{CaseEntreprise as E, CommuneEmployeur, LigneAdresse};
    let mut fautes = Vec::new();
    let Some(lignes) = p.etablissements.as_mut() else { return Ok(fautes) };
    let fiche = cases_des_fiches::fiche(NomDeFiche::Entreprise)?;
    let regle = |cle: E| fiche.iter().find(|c| c.cle == cle.into()).cloned();
    let (adresse, commune) = (regle(E::Adresse), regle(E::Commune));
    let aujourdhui = droit::contexte::aujourdhui()?;
    for o in lignes.iter_mut() {
        if let Some(siret) = o.siret.as_ref() {
            o.nic = Some(siret.nic());
        }
        let qui = match texte(&o.libelle) {
            Some(q) => q.to_string(),
            None => "un établissement".to_string(),
        };
        let mut faute = |f: Option<String>| {
            if let Some(f) = f {
                fautes.push(FauteDeCase { case: E::Etablissements.into(), chemin: None, phrase: format!("{} : {}", qui, f) });
            }
        };
        if let (Some(c), Some(t)) = (adresse.as_ref(), texte(&o.adresse_affichage)) {
            let ecrit = champs::normaliser(c, t)?;
            match LigneAdresse::lire(&ecrit) {
                Ok(l) => o.adresse = Some(l),
                Err(e) => faute(Some(e.phrase)),
            }
        }
        if let (Some(c), Some(t)) = (commune.as_ref(), texte(&o.commune_affichage)) {
            let ecrit = champs::normaliser(c, t)?;
            match CommuneEmployeur::lire(&ecrit) {
                Ok(l) => o.commune = Some(l),
                Err(e) => faute(Some(e.phrase)),
            }
        }
        // L'ancienne forme du versement mobilite se reecrit dans la neuve. Son taux de zero devient la coche si la commune
        // de l'etablissement a un versement mobilite ce jour (il ne pouvait dire que l'effectif), et s'efface sinon (il
        // disait l'absence de ce versement) ; sans commune connue, la forme reste telle qu'elle est ecrite, et la paie
        // demande la commune ou la coche (`Etablissement::moins_de_onze_au`). Le code INSEE qu'elle portait ne s'efface
        // que lorsque l'adresse donne la commune (`droit::bareme::surcharger` lit l'une, sinon l'autre) ; un taux non
        // nul, que la table de l'Urssaf remplace, ne se garde pas.
        let reste_ecrite = o.ancien_zero() && o.commune_du_versement_mobilite()?.is_none();
        if !reste_ecrite {
            if o.moins_de_onze_au(&aujourdhui)? {
                o.moins_de_onze_salaries = Some(true);
            }
            o.versement_mobilite = match o.commune_de_l_adresse()? {
                Some(_) => None,
                None => o.versement_mobilite.take().and_then(|v| v.code_insee).map(|c| droit::fiche::VersementMobilite { code_insee: Some(c), taux: None }),
            };
        }
    }
    Ok(fautes)
}

// ------------------------------------------------------------------ ce qui change

/// UNE CASE VIDE : sans valeur, un texte blanc ou « A COMPLETER » (le titre d'un spectacle importe sans nom), une liste
/// ou une structure vides. La remplir n'est pas un changement a dater.
pub(crate) fn case_vide(v: Option<&ValeurDeCase>) -> bool {
    v.is_none_or(|v| match v.ecrite() {
        MotEcrit::Mot(t) => t.trim().is_empty() || t.trim().eq_ignore_ascii_case(A_COMPLETER),
        MotEcrit::Nombre(_) => false,
        MotEcrit::Vide | MotEcrit::StructureVide => true,
        MotEcrit::OuiNon(_) => false,
        // Une liste, ou une structure dont une case est ecrite.
        MotEcrit::Structure => false,
    })
}

/// CE QUE LA TABLE DIT DES CASES DES STRUCTURES D'UNE FICHE, pour savoir si une valeur change : celles que l'ecran comble
/// (`cases_des_fiches::formes_lisibles`), qui ne se declarent pas ; et celles ou « Non » se choisit (`cases_des_fiches::oui_non_a_dire` : le
/// conjoint couvert), ou un non est une reponse, pas une case laissee vide.
struct CasesDesStructures {
    lisibles: Vec<CaseDeFiche>,
    a_dire: Vec<CaseDeFiche>,
}

impl CasesDesStructures {
    fn de(nom: NomDeFiche) -> R<CasesDesStructures> {
        Ok(CasesDesStructures { lisibles: cases_des_fiches::formes_lisibles(nom)?, a_dire: cases_des_fiches::oui_non_a_dire(nom)? })
    }

    /// La case `k` d'une structure ne dit rien.
    fn ne_dit_rien(&self, k: &str, v: Option<&ValeurDeCase>) -> bool {
        match self.a_dire.iter().any(|c| c.nom() == k) {
            true => case_vide(v),
            false => sans_valeur(v, self),
        }
    }
}

/// Sans valeur : une case vide (`case_vide`), une case a cocher non cochee, une structure dont aucune case ne dit rien
/// (`CasesDesStructures::ne_dit_rien`). La fiche les montre vides ; un enregistrement qui les laisse ainsi ne change rien.
fn sans_valeur(v: Option<&ValeurDeCase>, des: &CasesDesStructures) -> bool {
    case_vide(v)
        || match v.map(|x| (x.ecrite(), x.cases())) {
            Some((MotEcrit::OuiNon(b), _)) => !b,
            Some((_, Some(cases))) => cases.iter().all(|(k, x)| des.ne_dit_rien(k, x.as_ref())),
            // Une valeur simple non vide, une liste non vide (`case_vide` a dit le reste) : elle a une valeur.
            Some((_, None)) | None => false,
        }
}

/// LA MEME VALEUR, a la forme pres : un nombre ecrit en texte (100 et « 100 »), une structure sans ses formes lisibles
/// ni ses cases laissees vides (`CasesDesStructures`).
fn meme(a: &ValeurDeCase, b: &ValeurDeCase, des: &CasesDesStructures) -> bool {
    if a == b {
        return true;
    }
    if let (Some(x), Some(y)) = (a.cases(), b.cases()) {
        let dites = |s: Vec<(String, Option<ValeurDeCase>)>| -> Vec<(String, ValeurDeCase)> {
            s.into_iter().filter(|(k, v)| !des.lisibles.iter().any(|l| l.nom() == k) && !des.ne_dit_rien(k, v.as_ref())).filter_map(|(k, v)| v.map(|v| (k, v))).collect()
        };
        let (x, y) = (dites(x), dites(y));
        return x.len() == y.len() && x.iter().all(|(k, v)| y.iter().any(|(l, w)| l == k && meme(v, w, des)));
    }
    // Deux valeurs simples se comparent par leur nombre ou leur mot ; une structure ou une liste d'un cote seulement
    // n'est pas la meme valeur.
    let simple = |v: &ValeurDeCase| matches!(v.ecrite(), MotEcrit::Mot(_) | MotEcrit::Nombre(_) | MotEcrit::OuiNon(_));
    simple(a)
        && simple(b)
        && match a.meme_nombre(b) {
            Some(meme) => meme,
            None => a.ecrite().mot().is_some() && a.ecrite() == b.ecrite(),
        }
}

fn meme_case(a: Option<&ValeurDeCase>, b: Option<&ValeurDeCase>, des: &CasesDesStructures) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => meme(a, b, des),
        (a, b) => a.is_none() && b.is_none(),
    }
}

/// La structure `apres` garde chaque case de `avant` qui a une valeur (elle n'en remplit que des vides).
fn seulement_completee(avant: &ValeurDeCase, apres: &ValeurDeCase, des: &CasesDesStructures) -> bool {
    // Autre chose qu'une structure, d'un cote ou de l'autre : rien ne s'y complete.
    let (Some(a), Some(b)) = (avant.cases(), apres.cases()) else { return false };
    a.iter().filter(|(k, x)| !des.ne_dit_rien(k, x.as_ref())).all(|(k, x)| match (x, b.iter().find(|(l, _)| l == k).and_then(|(_, y)| y.as_ref())) {
        (Some(x), Some(y)) => meme(x, y, des),
        _ => false,
    })
}

/// La case avait une valeur : la changer est un changement, a dater. Une case a cocher que la fiche dit a la sienne,
/// cochee ou non.
fn avait_une_valeur(avant: Option<&ValeurDeCase>, des: &CasesDesStructures) -> bool {
    avant.is_some_and(|v| matches!(v.ecrite(), MotEcrit::OuiNon(_))) || !sans_valeur(avant, des)
}

/// LES FAITS QUI NE SE DATENT PAS : une case qui dit un fait du passe, vrai de tout temps, et non une valeur qui vaut a
/// partir d'un jour. La date de la premiere embauche de la compagnie (CSS L. 130-1, II, l'effectif d'une entreprise de
/// moins de cinq ans) : la changer la corrige, elle ne change pas a une date. De meme l'anciennete d'un salarie, le jour
/// ou il est entre dans l'entreprise (« Dans la compagnie depuis », d'ou se compte S21.G00.86.003 a la fin de chaque mois
/// declare : `norme-dsn/texte-2027/bloc-S21.G00.86.txt`, l. 91-95). De meme une date prevue, la premiere representation
/// d'un spectacle (le texte qui la demande : la `note` de sa case dans `champs-base.json`, qui le cite) : la changer la corrige, et la carte (lue au jour de la route) comme le contrat (lu a la fin de sa periode) disent la
/// meme. De meme les services civiques, dont chaque ligne dit son debut et sa fin. Elles s'ecrivent sans date d'effet.
fn faits_sans_date() -> [(NomDeFiche, CaseDeFiche); 4] {
    [
        (NomDeFiche::Entreprise, CaseEntreprise::PremiereEmbauche.into()),
        (NomDeFiche::Entreprise, CaseEntreprise::ServicesCiviques.into()),
        (NomDeFiche::Salarie, droit::fiche::CaseSalarie::DateAnciennete.into()),
        (NomDeFiche::Spectacle, droit::fiche::CaseSpectacle::PremiereRepresentation.into()),
    ]
}

/// LES FAITS QUI COMMENCENT UN JOUR, des leur premiere valeur : une adresse a l'etranger dit un demenagement, et le mois
/// d'avant le depart reste celui d'un salarie domicilie en France (fiche net-entreprises 2981,
/// `net-entreprises-fiche2981-ras-pas-non-residents-20260309.txt`, l. 108-118). Remplie dans une fiche qui existe, elle
/// vaut a partir de sa date d'effet ; avant elle, la case est vide.
fn faits_qui_commencent_un_jour() -> [(NomDeFiche, CaseDeFiche); 1] {
    [(NomDeFiche::Salarie, droit::fiche::CaseSalarie::ResidenceALEtranger.into())]
}

/// LES CASES `cles` QUI CHANGENT LA FICHE `avant` (telle que l'ecran l'a montree) en `apres` ET DEMANDENT LEUR DATE
/// D'EFFET (modele, « Le temps » : toute la configuration est datee, et une valeur sans date rend le passe faux des
/// qu'elle change) : une valeur deja dite qui change, toujours ; une case que la fiche ne dit pas est vide. UNE CASE VIDE
/// QU'ON REMPLIT NE SE DATE PAS : elle comble un manque, sa premiere valeur vaut de tout temps ; ce qui est parti ne se
/// refait pas (regle 4), seul ce qui reste a faire la lit. Sauf `premiere_datee` : une valeur qui, par nature, ne vaut
/// qu'a partir d'un jour (le taux de PAS recu, « le taux personnalise ne s'applique que pour l'avenir »,
/// BOI-IR-PAS-30-10-50 § 20, `bofip/BOI-IR-PAS-30-10-50-20190227.html`). Une fiche neuve n'a rien a dater.
fn changements_a_dater<F: SorteDeFiche>(avant: &F::Plate, apres: &F::Plate, cles: &[CaseDeFiche], premiere_datee: bool) -> R<Vec<CaseDeFiche>> {
    let nom = F::NOM;
    if F::est_vide(avant) {
        return Ok(Vec::new());
    }
    let sans_date = faits_sans_date();
    let commencent = faits_qui_commencent_un_jour();
    let des = CasesDesStructures::de(nom)?;
    Ok(cles
        .iter()
        .copied()
        .filter(|k| {
            let premiere_datee = premiere_datee || commencent.contains(&(nom, *k));
            let dite = avant.valeur_ecrite(*k).filter(|a| !case_vide(Some(a)));
            let a = dite.as_ref();
            let apres = apres.valeur_ecrite(*k);
            let b = apres.as_ref();
            !sans_date.contains(&(nom, *k))
                && !(a.is_some() && b.is_some() && meme_case(a, b, &des))
                && !(sans_valeur(a, &des) && sans_valeur(b, &des))
                && (premiere_datee || avait_une_valeur(a, &des))
                // Une structure dont on remplit des cases vides sans changer celles qui ont une valeur : c'est leur
                // premiere valeur, comme une case vide.
                && (premiere_datee || !matches!((a, b), (Some(a), Some(b)) if seulement_completee(a, b, &des)))
        })
        .collect())
}

/// ECRIRE UNE FICHE DATEE, la seule fonction qui choisit ce qui se date dans une fiche : chaque case qui change de
/// `avant` (la fiche a `lue_au`, celle que l'ecran a montree) a `apres` s'ecrit dans la fiche datee `brute` (`FicheDatee::changer`,
/// `droit::fiche::dater`). Ce qui change une valeur existante vaut a partir de `depuis`, et sans lui se refuse : ce qui
/// precede garde l'ancienne valeur (`changements_a_dater`) ; ce qui suit, jusqu'a `lue_au`, prend la nouvelle (une valeur
/// a venir apres lui reste). Une case vide qu'on remplit prend sa valeur de tout temps,
/// `depuis` ou non ; une valeur `premiere_datee` (le taux de PAS recu) vaut a partir de `depuis` meme dans une case vide :
/// avant lui, la fiche ne disait rien. Les notes s'ecrivent telles quelles. Les cases `a_part` s'ecrivent a part. Rend
/// les cases ecrites. Une valeur illisible ne se redit pas ici : par `redire` seulement.
pub(crate) fn ecrire_datee<F: SorteDeFiche>(
    brute: &mut F,
    avant: &F::Plate,
    apres: &F::Plate,
    premiere_datee: bool,
    depuis: Option<Jour>,
    note: Option<&str>,
    lue_au: &Jour,
) -> R<Vec<CaseDeFiche>> {
    let cles: Vec<CaseDeFiche> = F::differentes(avant, apres).into_iter().filter(|k| !F::a_part().contains(k)).collect();
    let a_dater = changements_a_dater::<F>(avant, apres, &cles, premiere_datee)?;
    if depuis.is_none() && !a_dater.is_empty() {
        return Err(socle::refus!(
            "Changer {} demande sa date d'effet (« à partir du ») : ce qui précède garde l'ancienne valeur, et la date ne \
             se devine pas. Rien n'a été enregistré.",
            libelles_a_dater(F::NOM, &a_dater)?.join(", ")
        ));
    }
    let mut ecritures: Vec<(F::Changement, Option<Jour>, bool)> = Vec::new();
    let mut ecrites = Vec::new();
    let des = CasesDesStructures::de(F::NOM)?;
    for k in cles {
        let (a, b) = (avant.valeur_ecrite(k), apres.valeur_ecrite(k));
        let (a, b) = (a.as_ref(), b.as_ref());
        let rien = b.is_none_or(|v| v.ecrite() == MotEcrit::Mot(String::new()) || (v.cases().is_some() && sans_valeur(Some(v), &des)));
        if (case_vide(a) && rien) || (a.is_some() && b.is_some() && meme_case(a, b, &des)) {
            continue;
        }
        let jours = brute.depuis(k);
        let datee = depuis.is_some() && a_dater.contains(&k);
        let jour = if datee { depuis } else { jours.iter().copied().filter(|j| j.is_none_or(|j| j <= *lue_au)).last().flatten() };
        let ch = F::changement(apres, k).ok_or_else(|| plain(format!("La case {} n'est pas de la fiche {}.", k, F::NOM)))?;
        // Datee, la valeur ne vaut qu'a partir de `depuis`, meme dans une case vide : avant lui, la fiche ne disait rien.
        ecritures.push((ch, jour, datee));
        ecrites.push(k);
    }
    // Datee, elle remplace aussi ce qui s'ecrivait entre `depuis` et `lue_au` : c'est la valeur montree a ce jour qu'on
    // change (`droit::fiche::dater`, `montree_au`).
    for (ch, jour, datee) in ecritures {
        droit::fiche::FicheDatee::changer(brute, ch, jour.as_ref(), datee, note, datee.then_some(lue_au));
    }
    brute.noter(apres);
    Ok(ecrites)
}

/// Les libelles des cases a dater, sans un champ calcule qui change avec la case d'ou il derive (le meme fait).
fn libelles_a_dater(nom: NomDeFiche, a_dater: &[CaseDeFiche]) -> R<Vec<String>> {
    let fiche = cases_des_fiches::fiche(nom)?;
    let derive_d_un_change = |k: &CaseDeFiche| fiche.iter().find(|c| c.cle == *k).and_then(|c| c.derive_de).is_some_and(|s| a_dater.contains(&s));
    Ok(a_dater
        .iter()
        .filter(|k| !derive_d_un_change(k))
        .map(|k| match fiche.iter().find(|c| c.cle == *k) {
            Some(c) => format!("« {} »", c.libelle),
            None => format!("« {} »", k),
        })
        .collect())
}

// ------------------------------------------------------------------ poser des cases

/// POSER DES CASES D'UNE FICHE QUI EXISTE (un geste qui ne touche que quelques cases : la case des
/// permanents, le compte des DPAE, l'anciennete d'un salarie, une fiche archivee, ce que l'import complete) : face a la
/// fiche telle qu'elle est sur le disque a `lue_au` (`ecrire_datee`), l'ancien fichier sauvegarde. Ni derivation ni
/// verification : chaque case est deja dans sa forme. `cle` : celle d'un salarie ou d'un spectacle, `None` pour
/// l'entreprise.
pub(crate) fn poser<F: SorteDeFiche>(ctx: &Contexte, cle: Option<&F::Cle>, changements: Vec<F::Changement>, depuis: Option<Jour>, note: Option<&str>) -> R<()> {
    poser_au::<F>(ctx, cle, changements, false, depuis, note, &ctx.lue_au)
}

/// `poser`, face a la fiche lue a `lue_au` ; `premiere_datee` comme `ecrire_datee`.
pub(crate) fn poser_au<F: SorteDeFiche>(ctx: &Contexte, cle: Option<&F::Cle>, changements: Vec<F::Changement>, premiere_datee: bool, depuis: Option<Jour>, note: Option<&str>, lue_au: &Jour) -> R<()> {
    let mut contenu = lire_fichier::<F>(ctx)?;
    let Some(brute) = F::existante(&mut contenu, cle) else {
        return Err(socle::refus!("La fiche {} {} n'existe pas : rien n'est écrit.", F::NOM, cle.map(F::cle_dite).into_iter().collect::<String>()));
    };
    let avant = brute.au(lue_au);
    let mut apres = avant.clone();
    for ch in changements {
        F::appliquer(&mut apres, ch);
    }
    ecrire_datee::<F>(brute, &avant, &apres, premiere_datee, depuis, note, lue_au)?;
    ecrire_fichier::<F>(ctx, &contenu)
}

// ------------------------------------------------------------------ enregistrer une fiche

/// CE QUE L'ENREGISTREMENT D'UNE FICHE PASSE OUTRE.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Forcer {
    /// Rien : une erreur refuse la fiche.
    Rien,
    /// Ce que l'ecran peut forcer (« Enregistrer quand meme ») : une erreur de forme (`forcable`), jamais ce que le type
    /// d'une case refuse.
    Forme,
    /// Tout : l'import et le questionnaire du salarie posent une fiche a completer, qui le dit (« A COMPLETER »).
    Tout,
}

impl Forcer {
    /// Ces anomalies refusent-elles la fiche ?
    fn refuse(self, anomalies: &[Anomalie]) -> bool {
        let mut erreurs = anomalies.iter().filter(|a| a.gravite == Gravite::Erreur);
        match self {
            Forcer::Rien => erreurs.next().is_some(),
            Forcer::Forme => erreurs.any(|a| !a.forcable),
            Forcer::Tout => false,
        }
    }
}

/// La fiche porte au moins une erreur : elle n'est pas ecrite. Chaque anomalie porte le libelle de sa case
/// (`avec_libelles`), que la boite du refus nomme. Le refus porte a part ses anomalies (posees sur leurs cases), et ce
/// que sa boite montre : ses erreurs, leur nombre en mots, si l'ecran peut les passer outre (`forcable` : toutes sont des
/// erreurs de forme, `Forcer::Forme`), et pourquoi (celles qui bloquent si l'une bloque, sinon celles qui se forcent ;
/// chacune une fois).
fn fiche_refusee(nom: NomDeFiche, anomalies: &[Anomalie]) -> R<Echec> {
    let mut anomalies = anomalies.to_vec();
    avec_libelles(nom, &mut anomalies)?;
    let mut phrases = Vec::new();
    for a in anomalies.iter().filter(|a| a.gravite == Gravite::Erreur) {
        phrases.push(phrase_d_anomalie(nom, a)?);
    }
    let erreurs_dit = if phrases.len() > 1 { format!("{} erreurs", phrases.len()) } else { "Une erreur".to_string() };
    let message = format!("La fiche n'est pas écrite : {}", phrases.join(" ; "));
    let erreurs: Vec<Anomalie> = anomalies.iter().filter(|a| a.gravite == Gravite::Erreur).cloned().collect();
    let forcable = erreurs.iter().all(|a| a.forcable);
    let mut pourquoi: Vec<String> = Vec::new();
    for a in erreurs.iter().filter(|a| forcable || !a.forcable) {
        if !a.pourquoi.is_empty() && !pourquoi.contains(&a.pourquoi) {
            pourquoi.push(a.pourquoi.clone());
        }
    }
    let a_part = crate::enveloppe::APart { anomalies: Some(anomalies), erreurs: Some(erreurs), erreurs_dit: Some(erreurs_dit), forcable: Some(forcable), pourquoi: Some(pourquoi), ..Default::default() };
    Ok(a_part.refus(erreur(Classe::FicheRefusee, message)))
}

/// Pose sur chaque anomalie le libelle de sa case, celui que la fiche montre.
pub(crate) fn avec_libelles(nom: NomDeFiche, anomalies: &mut [Anomalie]) -> R<()> {
    let champs = cases_des_fiches::fiche(nom)?;
    for a in anomalies.iter_mut() {
        // Le code PCS-ESE ne se tape pas : la fiche le remplit du metier choisi (`emplois.rs`).
        if a.champ == droit::fiche::CaseSalarie::PcsEse.into() {
            a.libelle = Some("Métier (il donne le code PCS-ESE)".to_string());
        } else if let Some(c) = champs.iter().find(|c| c.cle == a.champ) {
            a.libelle = Some(c.libelle.clone());
        }
    }
    Ok(())
}

/// UNE FICHE PRETE A S'ECRIRE : telle que l'ecran l'a montree (`avant`), et telle qu'elle sera, ses changements poses
/// et derivee (`apres`), avec les cases que l'ecran a nommees.
pub(crate) struct Preparee<F: SorteDeFiche> {
    cle: Option<F::Cle>,
    avant: F::Plate,
    apres: F::Plate,
    /// Ce que `completer_neuve` a donne a une fiche neuve, que sa fiche datee garde (`SorteDeFiche::memoriser`).
    memoire: F::Memoire,
}

impl<F: SorteDeFiche> Preparee<F> {
    /// LA MEMOIRE QUE L'IMPORT A DECIDEE pour une fiche neuve (`importation::matricules` donne le matricule de chaque
    /// fiche neuve sur l'etat final, et sa fiche l'a deja : `completer_neuve` n'y donne rien) : elle remplace la sienne.
    pub(crate) fn memoire_de_l_import(self, memoire: F::Memoire) -> Preparee<F> {
        Preparee { memoire, ..self }
    }
}

/// PREPARER L'ECRITURE de la fiche `cle` (`None` : une fiche neuve, ou l'entreprise) : la fiche telle que l'ecran l'a
/// montree, ce que `changer` y pose (il rend les cases qu'il nomme), ce que la fiche refuse quoi qu'on force, puis la
/// derivation des formes declarees de ce que ces cases disent.
pub(crate) fn preparer<F: SorteDeFiche>(ctx: &Contexte, cle: Option<&F::Cle>, changer: impl FnOnce(&mut F::Plate) -> Vec<CaseDeFiche>) -> R<Preparee<F>> {
    let mut avant = F::Plate::default();
    if let Some(p) = F::montree(ctx, cle) {
        avant = p;
    }
    let mut apres = avant.clone();
    let nommees = changer(&mut apres);
    refuser_les_fermees::<F>(ctx, &avant, &apres, &nommees)?;
    F::ajuster(&avant, &mut apres);
    let mut fautes = F::reconnaitre(ctx, &avant, &mut apres)?;
    F::refuser(ctx, cle, &avant, &apres)?;
    let memoire = match cle {
        None => F::completer_neuve(ctx, &mut apres)?,
        Some(_) => F::Memoire::default(),
    };
    // Ce que le type d'une forme declaree refuse refuse la fiche, quoi qu'on force : elle ne se relirait pas.
    fautes.extend(F::deriver(&mut apres, true, &|c| nommees.contains(&c))?);
    if !fautes.is_empty() {
        return Err(fiche_refusee(F::NOM, &champs::des_fautes(F::NOM, &fautes)?)?);
    }
    // RIEN NE SE DERIVE DANS UNE CASE QUI NE SE LIT PLUS : lue vide, elle se remplirait de ce qu'une autre case dit. Seule sa
    // reponse l'ecrit (`redire`).
    for k in cases_a_redire::<F>(ctx, cle).into_iter().filter(|k| !nommees.contains(k)) {
        if let Some(ch) = F::changement(&avant, k) {
            F::appliquer(&mut apres, ch);
        }
    }
    Ok(Preparee { cle: cle.cloned(), avant, apres, memoire })
}

/// Les cases de la fiche `cle` qui portent une valeur a saisir de nouveau (`droit::fiche::cases_illisibles`).
fn cases_a_redire<F: SorteDeFiche>(ctx: &Contexte, cle: Option<&F::Cle>) -> Vec<CaseDeFiche> {
    F::brute(ctx, cle).into_iter().flat_map(|b| droit::fiche::cases_illisibles(b)).collect()
}

/// LA CASE `c` EST-ELLE FERMEE DANS CETTE COMPAGNIE ? Seulement dans une compagnie reelle (Leandre, 27/11/2026 : « on
/// accepte en mode démo mais pas en mode réel ») : une fictive, livree ou ajoutee (son marqueur,
/// `compagnie::installation::est_fictive`), garde la case ouverte, ou que tourne le logiciel. La
/// seule lecture de la regle : la route `fiche` (`rendue::case_du_champ`, qui ne montre pas une case fermee) et
/// l'ecriture (`refuser_les_fermees`) la prennent ici.
pub(crate) fn fermee<'c>(ctx: &Contexte, c: &'c cases_des_fiches::Champ) -> R<Option<&'c cases_des_fiches::CaseFermee>> {
    match &c.fermee {
        Some(f) if !compagnie::installation::est_fictive(&ctx.racine)? => Ok(Some(f)),
        Some(_) | None => Ok(None),
    }
}

/// UNE CASE FERMEE NE SE COCHE PAS (`fermee`) : l'ecriture qui cocherait l'une des cases `nommees` se refuse, avec la
/// phrase de la case, et n'ecrit rien. La laisser telle qu'elle est (decochee, ou ce qu'une fiche en ecrit deja) n'est
/// jamais un refus.
fn refuser_les_fermees<F: SorteDeFiche>(ctx: &Contexte, avant: &F::Plate, apres: &F::Plate, nommees: &[CaseDeFiche]) -> R<()> {
    for &k in nommees {
        let cochee = |p: &F::Plate| p.ecrite_au_chemin(k, &[]) == MotEcrit::OuiNon(true);
        if cochee(avant) || !cochee(apres) {
            continue;
        }
        if let Some(c) = cases_des_fiches::champ(F::NOM, k)? {
            if let Some(f) = fermee(ctx, &c)? {
                return Err(socle::refus!("« {} » : {}. Rien n'a été enregistré.", c.libelle, f.pourquoi()));
            }
        }
    }
    Ok(())
}

/// LA PHRASE QUI REFUSE L'ANNEXE DE LA CONVENTION de la fiche Employeur `apres` quand elle n'est pas une de celles de
/// la convention qu'elle dit (`droit::minima::Table::annexes_de`, les choix que la fiche offre), en disant quoi
/// corriger ; rien quand elle en est une, quand elle est vide, ou quand ni elle ni la convention ne changent depuis
/// `avant` (une annexe deja ecrite reste telle qu'elle est, et enregistrer sans rien changer n'est jamais une faute).
fn annexe_hors_de_la_convention(avant: &ChampsEntreprise, apres: &ChampsEntreprise) -> R<Option<String>> {
    let Some(annexe) = apres.annexe_convention else { return Ok(None) };
    if apres.annexe_convention == avant.annexe_convention && apres.idcc == avant.idcc {
        return Ok(None);
    }
    let siennes = droit::minima::table()?.annexes_de(apres.idcc.as_ref());
    if siennes.contains(&annexe) {
        return Ok(None);
    }
    Ok(Some(match &apres.idcc {
        None => format!("« {} » : dites d'abord la convention collective de la structure, ou laissez la case vide", annexe),
        Some(idcc) if siennes.is_empty() => format!("la convention {} n'a pas d'annexe par activité : laissez la case vide", idcc),
        Some(idcc) => format!(
            "« {} » n'est pas une annexe de la convention {} : choisissez l'une des siennes ({}), ou laissez la case vide",
            annexe,
            idcc,
            siennes.iter().map(|a| a.as_str()).collect::<Vec<_>>().join(", ")
        ),
    }))
}

/// Ce que l'ecriture d'une fiche a fait : sa cle (celle d'une fiche neuve est fabriquee ici), les anomalies, si le
/// fichier a change (une fiche enregistree telle qu'elle est n'ecrit rien), et les cases ecrites.
pub(crate) struct FicheEcrite<K> {
    pub(crate) cle: Option<K>,
    pub(crate) anomalies: Vec<Anomalie>,
    pub(crate) ecrit: bool,
    pub(crate) champs: Vec<CaseDeFiche>,
}

/// ECRIRE UNE FICHE PREPAREE : verifiee entiere, telle qu'elle sera (une erreur la refuse, sauf ce que `forcer` passe
/// outre), puis chaque case qui change datee (`ecrire_datee`), et l'ancien fichier sauvegarde.
pub(crate) fn ecrire_fiche<F: SorteDeFiche>(ctx: &Contexte, p: Preparee<F>, forcer: Forcer, depuis: Option<Jour>, note: Option<&str>) -> R<FicheEcrite<F::Cle>> {
    let anomalies = champs::verifier_fiche(F::a_juger(&p.apres))?;
    // Une case que la compagnie doit saisir de nouveau (`crate::redire`) se juge a sa reponse : lue vide ici, elle ne refuse
    // pas les autres.
    let illisibles = cases_a_redire::<F>(ctx, p.cle.as_ref());
    let anomalies: Vec<Anomalie> = anomalies.into_iter().filter(|a| !illisibles.contains(&a.champ)).collect();
    if forcer.refuse(&anomalies) {
        return Err(fiche_refusee(F::NOM, &anomalies)?);
    }
    let mut contenu = lire_fichier::<F>(ctx)?;
    let avant_fichier = contenu.clone();
    let neuve = p.cle.is_none();
    let cle = match p.cle {
        // UNE FICHE NEUVE : la cle se fabrique ici et nulle part ailleurs.
        None => F::nommer_neuve(&p.apres, &contenu)?,
        cle => cle,
    };
    let brute = F::ou_neuve(&mut contenu, cle.as_ref())?;
    let mut champs = ecrire_datee::<F>(brute, &p.avant, &p.apres, false, depuis, note, &ctx.lue_au)?;
    if neuve {
        F::memoriser(brute, p.memoire);
    }
    if F::a_part().iter().any(|k| F::differentes(&p.avant, &p.apres).contains(k)) && F::ecrire_a_part(ctx, brute, &p.apres, depuis, note)? {
        champs.extend(F::a_part());
    }
    let ecrit = contenu != avant_fichier;
    if ecrit {
        ecrire_fichier::<F>(ctx, &contenu)?;
    }
    Ok(FicheEcrite { cle, anomalies, ecrit, champs })
}

/// La cle d'une fiche neuve, lisible et unique dans son fichier : le nom du salarie (puis son prenom), le titre du
/// spectacle (ou son numero d'objet, quand il n'en a pas encore).
/// Un nom en cle : sans accents ni apostrophes, chaque autre signe un tiret, en capitales (ou en minuscules : `bas`).
fn propre(texte: &str, bas: bool) -> String {
    let t = champs::sans_accents(texte).replace(['\'', '\u{2019}'], "");
    let t: String = t.chars().map(|c| if envois::etats::lettre_ou_chiffre(c) { c } else { '-' }).collect();
    let t = t.split('-').filter(|m| !m.is_empty()).collect::<Vec<_>>().join("-");
    if bas {
        t.to_lowercase()
    } else {
        t.to_uppercase()
    }
}

/// Les cles qu'une fiche neuve peut prendre, dans l'ordre, et la derniere ; refus : aucune, elle n'a ni nom ni titre.
fn candidats<F: SorteDeFiche>(d: &F::Plate) -> R<(Vec<String>, String)> {
    let candidats: Vec<String> = F::candidats_de_cle(d).into_iter().filter(|c| !c.is_empty() && !c.starts_with('-') && !c.ends_with('-')).collect();
    let Some(dernier) = candidats.last().cloned() else {
        return Err(socle::refus!("Impossible de nommer cette fiche {} : il lui faut au moins un {}.", F::NOM, if F::NOM == NomDeFiche::Salarie { "nom" } else { "titre" }));
    };
    Ok((candidats, dernier))
}

/// UNE FICHE NEUVE SE NOMME-T-ELLE ? Le refus que son ecriture rendrait (`cle_neuve`), sans rien ecrire : l'apercu de
/// l'import le dit avant d'ecrire.
pub(crate) fn se_nomme<F: SorteDeFiche>(d: &F::Plate) -> R<()> {
    candidats::<F>(d).map(|_| ())
}

fn cle_neuve<F: SorteDeFiche>(d: &F::Plate, existants: &F::Fichier, lire: fn(&str) -> R<F::Cle>) -> R<F::Cle> {
    let (candidats, dernier) = candidats::<F>(d)?;
    for c in &candidats {
        let cle = lire(c)?;
        if !F::contient(existants, &cle) {
            return Ok(cle);
        }
    }
    let mut n = 2;
    loop {
        let cle = lire(&format!("{}-{}", dernier, n))?;
        if !F::contient(existants, &cle) {
            return Ok(cle);
        }
        n += 1;
    }
}

// ------------------------------------------------------------------ l'avertissement

/// UNE VALEUR QUI CHANGE : la case, son libelle, avant et apres ; si c'est une case que le metier decide (`metier` : la
/// boite les dit en une ligne, celle du metier, `emplois::ChampsDuMetier::CASES`).
#[derive(Debug, Clone)]
pub(crate) struct ChangementDit {
    champ: String,
    libelle: String,
    metier: bool,
    /// Avant et apres, tels que la boite qui date le changement les montre : les libelles de la case, jamais ses codes ;
    /// une structure, par les libelles de ses cases (`rendue::valeur_en_mots`) ; vide, rien.
    avant_en_mots: Option<String>,
    apres_en_mots: Option<String>,
    /// Avant et apres, tels que la phrase les dit (`avertissement_en_phrases`) : les libelles de la case, jamais ses codes
    /// (`rendue::valeur_dite`).
    dit: (String, String),
}

/// UNE LIGNE DE LA BOITE QUI DATE UN CHANGEMENT : son titre, avant et apres en mots (vide : rien), et ce qui l'accompagne
/// (`detail`). Le metier se dit en UNE ligne : les cases qu'il decide changent ensemble, ce sont plusieurs ecritures d'un
/// seul fait ; la ligne prend l'intitule (`emploi_affichage`, sinon `emploi`, sinon la premiere) et dit les autres
/// cases en detail.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct LigneADater {
    titre: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    avant: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    apres: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    detail: Option<String>,
}

const LIGNE_DU_METIER: &str = "Métier";

/// Les lignes de la boite : celle du metier d'abord, puis chaque autre changement.
fn lignes_a_dater(changements: &[ChangementDit]) -> Vec<LigneADater> {
    let metier: Vec<&ChangementDit> = changements.iter().filter(|c| c.metier).collect();
    let mut lignes = Vec::new();
    let intitule = metier.iter().find(|c| c.champ == "emploi_affichage").or_else(|| metier.iter().find(|c| c.champ == "emploi")).or(metier.first());
    if let Some(intitule) = intitule {
        let detail: Vec<String> = metier.iter().filter(|c| c.champ != intitule.champ)
            .map(|c| match &c.apres_en_mots {
                Some(apres) => format!("{} : {}", c.libelle, apres),
                None => format!("{} : {}", c.libelle, crate::ouverture::VALEUR_EFFACEE),
            })
            .collect();
        lignes.push(LigneADater {
            titre: LIGNE_DU_METIER.to_string(),
            avant: intitule.avant_en_mots.clone(),
            apres: intitule.apres_en_mots.clone(),
            detail: (!detail.is_empty()).then(|| detail.join(" · ")),
        });
    }
    lignes.extend(changements.iter().filter(|c| !c.metier).map(|c| LigneADater {
        titre: c.libelle.clone(),
        avant: c.avant_en_mots.clone(),
        apres: c.apres_en_mots.clone(),
        detail: None,
    }));
    lignes
}

impl ChangementDit {
    /// Un changement dit en mots (une ligne d'un autre etablissement).
    pub(crate) fn en_mots(champ: &str, libelle: String, avant: String, apres: String) -> ChangementDit {
        let dit = (format!("« {} »", avant), format!("« {} »", apres));
        ChangementDit {
            champ: champ.to_string(),
            libelle,
            avant_en_mots: Some(avant),
            apres_en_mots: Some(apres),
            metier: false,
            dit,
        }
    }
}

/// L'AVERTISSEMENT D'UN ENREGISTREMENT DE FICHE : ce qu'il ferait changer (chaque valeur existante qui change demande sa
/// date d'effet), et la date que le moteur propose (`date_proposee`, `depuis` et `pourquoi`) ; et ce qui se confirme sans
/// se dater (`usage`) ; la boite montre ses `lignes`.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct Avertissement {
    #[serde(skip)]
    changements: Vec<ChangementDit>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    lignes: Vec<LigneADater>,
    #[serde(skip_serializing_if = "Option::is_none")]
    depuis: Option<Jour>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pourquoi: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    usage: Option<String>,
}

/// L'avertissement d'une fiche preparee ; `None` : rien n'est a dater ni a confirmer. N'ecrit rien.
fn avertissement<F: SorteDeFiche>(ctx: &Contexte, p: &Preparee<F>) -> R<Option<Avertissement>> {
    let usage = F::usage(ctx, &p.avant, &p.apres)?;
    let a_dater = cases_a_dater(p)?;
    let mut changements = changements_dits::<F>(ctx, &p.avant, &p.apres, &a_dater)?;
    if !F::est_vide(&p.avant) {
        changements.extend(F::a_dater_a_part(&p.avant, &p.apres));
    }
    if changements.is_empty() {
        return Ok(usage.map(|u| Avertissement { changements, lignes: Vec::new(), depuis: None, pourquoi: None, usage: Some(u) }));
    }
    let (depuis, pourquoi) = date_proposee_pour(ctx, p)?;
    let lignes = lignes_a_dater(&changements);
    Ok(Some(Avertissement { changements, lignes, depuis: Some(depuis), pourquoi: Some(pourquoi), usage }))
}

/// LA DATE QU'UN CHANGEMENT DE LA FICHE PREPAREE `p` PROPOSE, et pourquoi : celle de tout changement (`date_proposee`),
/// jamais avant le jour ou la fiche changee peut valoir (`SorteDeFiche::au_plus_tot`).
fn date_proposee_pour<F: SorteDeFiche>(ctx: &Contexte, p: &Preparee<F>) -> R<(Jour, String)> {
    let proposee = date_proposee(ctx, F::NOM, p.cle.as_ref().and_then(F::salarie))?;
    Ok(match F::au_plus_tot(&p.avant, &p.apres)? {
        Some(plus_tot) if plus_tot.0 > proposee.0 => plus_tot,
        _ => proposee,
    })
}

/// Les cases d'une fiche preparee dont la valeur existante change et demande sa date d'effet (hors des cases a part).
fn cases_a_dater<F: SorteDeFiche>(p: &Preparee<F>) -> R<Vec<CaseDeFiche>> {
    let cles: Vec<CaseDeFiche> = F::differentes(&p.avant, &p.apres).into_iter().filter(|k| !F::a_part().contains(k)).collect();
    changements_a_dater::<F>(&p.avant, &p.apres, &cles, false)
}

/// LA DATE QU'UN ENREGISTREMENT CONFIRME PREND quand la charge n'en dit pas : celle que l'avertissement proposait
/// (`date_proposee`), quand quelque chose se date (`avertissement`) ; `None` sinon.
fn date_d_un_changement_confirme<F: SorteDeFiche>(ctx: &Contexte, p: &Preparee<F>) -> R<Option<Jour>> {
    let se_date = !cases_a_dater(p)?.is_empty() || (!F::est_vide(&p.avant) && !F::a_dater_a_part(&p.avant, &p.apres).is_empty());
    match se_date {
        true => Ok(Some(date_proposee_pour(ctx, p)?.0)),
        false => Ok(None),
    }
}

/// Chaque valeur a dater, telle que la boite la montre.
fn changements_dits<F: SorteDeFiche>(ctx: &Contexte, avant: &F::Plate, apres: &F::Plate, a_dater: &[CaseDeFiche]) -> R<Vec<ChangementDit>> {
    let fiche = cases_des_fiches::fiche(F::NOM)?;
    // La forme lisible de depart d'une fiche qui n'en a pas (`champs::a_combler`), que l'ecran lui a montree.
    let combles = champs::a_combler(avant)?;
    let lisible_avant = |source: CaseDeFiche| match combles.iter().find(|c| c.bloc.is_none() && c.cle == source) {
        Some(c) => Some(ValeurDeCase::texte(c.texte.clone())),
        None => avant.valeur_ecrite(source),
    };
    let mut sortie = Vec::new();
    for k in a_dater {
        let c = fiche.iter().find(|c| c.cle == *k);
        // Un champ calcule qui change avec la case d'ou il derive est le meme fait : la case le dit seule.
        if c.filter(|c| c.calcule()).and_then(|c| c.derive_de).is_some_and(|s| a_dater.contains(&s)) {
            continue;
        }
        let libelle = match c {
            Some(c) => c.libelle.clone(),
            None => k.to_string(),
        };
        let metier = droit::emplois::ChampsDuMetier::CASES.iter().any(|m| CaseDeFiche::from(*m) == *k);
        let mut dit = ChangementDit {
            champ: k.to_string(),
            libelle,
            metier,
            avant_en_mots: None,
            apres_en_mots: None,
            dit: (String::new(), String::new()),
        };
        // La case dont la phrase dit les valeurs : elle-meme, ou celle d'ou elle derive.
        let mut dite = c;
        // La forme lisible d'une forme declaree : c'est elle que la boite montre.
        let mut lisibles = (None, None);
        if let Some(source) = c.filter(|c| c.calcule()).and_then(|c| c.derive_de) {
            if let Some(l) = fiche.iter().find(|x| x.cle == source) {
                dit.libelle = l.libelle.clone();
                dite = Some(l);
            }
            lisibles = (lisible_avant(source), apres.valeur_ecrite(source));
        }
        let (a, b) = match lisibles {
            (None, None) => (avant.valeur_ecrite(*k), apres.valeur_ecrite(*k)),
            (a, b) => (a, b),
        };
        (dit.dit, dit.avant_en_mots, dit.apres_en_mots) = match dite {
            Some(champ) => (
                (super::rendue::valeur_dite(champ, a.clone())?, super::rendue::valeur_dite(champ, b.clone())?),
                super::rendue::valeur_en_mots(Some(champ), a)?,
                super::rendue::valeur_en_mots(Some(champ), b)?,
            ),
            // Une case hors de la table n'a pas de libelles : sa valeur se dit telle qu'elle s'ecrit.
            None => ((en_mots(a.as_ref()), en_mots(b.as_ref())), super::rendue::valeur_en_mots(None, a)?, super::rendue::valeur_en_mots(None, b)?),
        };
        // LE CODE EMPLOI SE DIT PAR SON METIER (« Comédien », pas « COM010 ») : celui que la nomenclature lui donne, au
        // feminin pour une salariee ; un code qu'elle ne connait pas se dit tel qu'il s'ecrit.
        if *k == CaseDeFiche::from(droit::fiche::CaseSalarie::CodeEmploiFt) {
            let feminin = match F::a_juger(apres) {
                FicheAJuger::Salarie(s) => s.sexe() == Some(droit::fiche::Sexe::Feminin),
                _ => false,
            };
            dit.avant_en_mots = metier_en_mots(ctx, dit.avant_en_mots, feminin)?;
            dit.apres_en_mots = metier_en_mots(ctx, dit.apres_en_mots, feminin)?;
        }
        sortie.push(dit);
    }
    Ok(sortie)
}

/// Le metier que la nomenclature donne au code emploi `code` (au feminin : `feminin`), sinon le code tel qu'il
/// s'ecrit ; vide, rien.
fn metier_en_mots(ctx: &Contexte, code: Option<String>, feminin: bool) -> R<Option<String>> {
    let Some(code) = code else { return Ok(None) };
    Ok(Some(match droit::emplois::CodeEmploi::du_code_declare(&droit::fiche::CodeEmploiFt::lire(&code)?)? {
        Some(emploi) if feminin => emploi.metier(&ctx.lu)?.feminin(),
        Some(emploi) => emploi.metier(&ctx.lu)?.libelle(),
        None => code,
    }))
}

/// Une valeur d'une case hors de la table, pour une phrase : vide, ou telle qu'elle s'ecrit, entre guillemets.
fn en_mots(v: Option<&ValeurDeCase>) -> String {
    match v {
        None => "vide".to_string(),
        Some(v) => format!("« {} »", v.en_mots()),
    }
}

/// L'avertissement en phrases : ce qui se confirme, chaque valeur qui change (`ChangementDit::dit`), puis la date proposee
/// et ce que la personne fait pour l'ecrire.
fn avertissement_en_phrases(a: &Avertissement) -> Vec<String> {
    let mut lignes: Vec<String> = a.usage.iter().cloned().collect();
    lignes.extend(a.changements.iter().map(|c| format!("{} : {} devient {}.", c.libelle, c.dit.0, c.dit.1)));
    match (&a.depuis, &a.pourquoi) {
        (Some(depuis), Some(pourquoi)) => lignes.push(format!("À partir du {}. {} Confirmez pour l'écrire, ou choisissez une autre date.", depuis.jj_mm_aaaa(), pourquoi)),
        _ => lignes.push("Confirmez pour l'écrire.".to_string()),
    }
    lignes
}

// ------------------------------------------------------------------ la route enregistrer-fiche

/// La charge de `enregistrer-fiche` : la fiche nommee (`nom`), sa cle (absente : une fiche neuve, ou l'entreprise ; celle
/// d'un salarie et celle d'un spectacle ont la meme forme, `IdSalarie`, comme le catalogue la declare), ses changements, la
/// date d'effet de ce qui change et pourquoi, et ce qui est lu et passe outre. Une structure, et non une enumeration
/// etiquetee par `nom` : serde lit une enumeration en deux temps et y perd le chemin de la case qu'il refuse, que la
/// phrase du refus nomme (une date d'effet tapee qui n'existe pas).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ChargeEnregistrer {
    nom: NomDeFiche,
    cle: Option<IdSalarie>,
    /// Chacun se lit seul dans le type de sa case (`droit::fiche::Changements::lire`) : toutes les fautes ensemble.
    changements: socle::forme::Liste,
    depuis: Option<Jour>,
    note: Option<String>,
    forcer: Option<bool>,
    confirme: Option<bool>,
}

/// L'enregistrement d'une fiche, sa cle dans le type de sa fiche.
pub(crate) struct Enregistrement<K> {
    cle: Option<K>,
    changements: socle::forme::Liste,
    depuis: Option<Jour>,
    note: Option<String>,
    forcer: Option<bool>,
    confirme: Option<bool>,
}

/// Ce que rend `enregistrer-fiche` : l'avertissement (rien n'est ecrit), ou ce qui l'est.
#[derive(Serialize)]
#[serde(untagged)]
pub(crate) enum FicheEnregistree<K> {
    Avertie { avertissement: Avertissement, phrase: socle::texte::Phrase, phrases: Vec<String> },
    Ecrite { cle: Option<K>, ecrits: Vec<CaseDeFiche>, #[serde(skip)] enregistre_a: Option<socle::paris::Moment>, enregistre_dit: String, phrase: socle::texte::Phrase },
}

impl<K> FicheEnregistree<K> {
    /// Ce qui est ecrit, et `suite` a la fin de sa phrase ; un avertissement, qui n'ecrit rien, tel quel.
    fn disant(self, suite: Vec<String>) -> Self {
        match self {
            FicheEnregistree::Ecrite { cle, ecrits, enregistre_a, enregistre_dit, phrase } if !suite.is_empty() => {
                FicheEnregistree::Ecrite { cle, ecrits, enregistre_a, enregistre_dit, phrase: socle::phrase!("{} {}", phrase, suite.join(" ")) }
            }
            telle => telle,
        }
    }
}

impl<K: Serialize> crate::enveloppe::Dite for FicheEnregistree<K> {
    fn phrase(&self) -> Option<&socle::texte::Phrase> {
        match self {
            FicheEnregistree::Avertie { phrase, .. } | FicheEnregistree::Ecrite { phrase, .. } => Some(phrase),
        }
    }
}

/// `enregistrer-fiche` : une fiche de l'ecran, ecrite (`ecrire_fiche`). Une valeur existante qui change demande sa date
/// d'effet : sans `confirme`, la route rend l'avertissement (`avertissement`) et n'ecrit rien ; la meme charge avec
/// `confirme` ecrit, a partir de `depuis` (la date proposee, s'il manque).
pub(crate) fn enregistrer_fiche(ctx: &Contexte, charge: ChargeEnregistrer) -> R<crate::enveloppe::Rendu> {
    use crate::enveloppe::en_json;
    // Ce que la fiche ecrit peut etre ce qui manquait a un chapitre refuse : ceux de son salarie (ceux de tous, pour la
    // fiche de l'employeur ou d'un spectacle) se reessaient (`reessayer_les_refus`), dans la meme marche.
    let brouillon = engagement::stock::Brouillon::au_besoin(&ctx.racine);
    let ChargeEnregistrer { nom, cle, changements, depuis, note, forcer, confirme } = charge;
    let rendu = match nom {
        NomDeFiche::Entreprise => {
            if cle.is_some() {
                return Err(erreur(Classe::MalFormee, socle::mots!("La fiche de l'employeur n'a pas de clé : retirez `cle`.")));
            }
            let avant = lire_fichier::<FicheEntrepriseDatee>(ctx)?;
            let r = enregistrer::<FicheEntrepriseDatee>(ctx, Enregistrement { cle: None, changements, depuis, note, forcer, confirme })?;
            let restent = ou_comme_avant::<FicheEntrepriseDatee, _>(ctx, &avant, || {
                reessayer_les_refus(ctx, None)?;
                crate::atmp::recalculer_au_nouveau_taux(ctx)
            })?;
            en_json(r.disant(restent))
        }
        NomDeFiche::Salarie => {
            let avant = lire_fichier::<FicheSalarieDatee>(ctx)?;
            let r = enregistrer::<FicheSalarieDatee>(ctx, Enregistrement { cle: cle.clone(), changements, depuis, note, forcer, confirme })?;
            if let Some(c) = &cle {
                ou_comme_avant::<FicheSalarieDatee, _>(ctx, &avant, || reessayer_les_refus(ctx, Some(c)))?;
            }
            en_json(r)
        }
        NomDeFiche::Spectacle => {
            let cle = cle.map(|c| IdSpectacle::lire(c.as_str())).transpose()?;
            let avant = lire_fichier::<FicheSpectacleDatee>(ctx)?;
            let r = enregistrer::<FicheSpectacleDatee>(ctx, Enregistrement { cle, changements, depuis, note, forcer, confirme })?;
            ou_comme_avant::<FicheSpectacleDatee, _>(ctx, &avant, || reessayer_les_refus(ctx, None))?;
            en_json(r)
        }
    };
    if let Some(b) = brouillon {
        b.ecrire()?;
    }
    rendu
}

/// CE QUE LA FICHE ENTRAINE, OU RIEN : la fiche est ecrite, `suite` recalcule les paies qui la lisent ; si elle refuse, le
/// fichier reprend ce qu'il disait (`avant`), et le refus dit vrai en disant que rien n'est ecrit.
fn ou_comme_avant<F: SorteDeFiche, T>(ctx: &Contexte, avant: &F::Fichier, suite: impl FnOnce() -> R<T>) -> R<T> {
    let fait = suite();
    if fait.is_err() {
        ecrire_fichier::<F>(ctx, avant)?;
    }
    fait
}

/// `engagement::etats::reessayer_les_refus`, sur la compagnie relue : ce que le geste vient d'ecrire s'y lit. Tant qu'un fichier d'engagements ne se lit pas : un chapitre ne se
/// recalcule pas sans les engagements de son salarie, et les refus se reessaient a la fiche enregistree d'apres.
pub(crate) fn reessayer_les_refus(ctx: &Contexte, salarie: Option<&IdSalarie>) -> R<()> {
    let relu = mur::relu(ctx)?;
    match engagement::stock::Stock::du_dossier(&relu.racine, &relu.lu.catalogues)?.tous_les_fichiers_se_lisent() {
        Err(e) if e.vient_du_disque() => return Err(e),
        Err(_) => return Ok(()),
        Ok(()) => {}
    }
    let compagnie = engagement::variables::variables_de_la_compagnie(&relu.lu);
    let departs = envois::journal::lu(&relu.racine)?.departs;
    engagement::etats::reessayer_les_refus(&relu, &compagnie, salarie, &departs)
}

fn enregistrer<F: SorteDeFiche>(ctx: &Contexte, e: Enregistrement<F::Cle>) -> R<FicheEnregistree<F::Cle>> {
    let Enregistrement { cle, changements, depuis, note, forcer, confirme } = e;
    // UNE CASE QUE SON TYPE REFUSE refuse la fiche, avec toutes les autres : rien n'est ecrit.
    let (changements, fautes, _) = droit::fiche::Changements::<F::Changement>::lire(&changements, F::montree(ctx, cle.as_ref()).as_ref()).map_err(|e| e.reclasser(Classe::MalFormee))?;
    if !fautes.is_empty() {
        return Err(fiche_refusee(F::NOM, &champs::des_fautes(F::NOM, &fautes)?)?);
    }
    let note = note.as_deref().map(str::trim).filter(|n| !n.is_empty());
    let (forcer, confirme) = (forcer == Some(true), confirme == Some(true));
    let illisibles = cases_a_redire::<F>(ctx, cle.as_ref());
    if illisibles.is_empty() {
        return enregistrer_ce_qui_se_lit::<F>(ctx, cle, changements.0, depuis, note, forcer, confirme);
    }
    // LA FICHE PORTE UNE VALEUR A SAISIR DE NOUVEAU (`crate::redire`) : un changement de sa case la redit (`redire`), les
    // autres s'enregistrent comme d'ordinaire. Une autre case renvoyee telle que la fiche la montre ne change rien.
    let montree = F::montree(ctx, cle.as_ref());
    let comme_montree = |ch: &F::Changement| {
        montree.as_ref().is_some_and(|m| {
            let mut apres = m.clone();
            F::appliquer(&mut apres, ch.clone());
            F::differentes(m, &apres).is_empty()
        })
    };
    let (mut a_redire, mut autres) = (Vec::new(), Vec::new());
    for ch in changements.0 {
        let k = F::case_changee(&ch);
        if illisibles.contains(&k) {
            a_redire.push(ch);
            continue;
        }
        if comme_montree(&ch) {
            continue;
        }
        autres.push(ch);
    }
    if a_redire.is_empty() {
        return enregistrer_ce_qui_se_lit::<F>(ctx, cle, autres, depuis, note, forcer, confirme);
    }
    // Un seul enregistrement, tout ou rien : la valeur redite d'abord, et les autres cases se jugent avec elle. Un refus ou
    // une question sur les autres remet le fichier tel qu'il etait ; ce que le moteur inscrit apres une saisie vient a la fin.
    let avant = lire_fichier::<F>(ctx)?;
    let (cle, mut ecrits, enregistre_a, enregistre_dit, phrase) = match redire::<F>(ctx, cle, a_redire, note, forcer, confirme)? {
        FicheEnregistree::Ecrite { cle, ecrits, enregistre_a, enregistre_dit, phrase } => (cle, ecrits, enregistre_a, enregistre_dit, phrase),
        avertie @ FicheEnregistree::Avertie { .. } => return Ok(avertie),
    };
    let redites = ecrits.clone();
    let mut phrases = vec![phrase.to_string()];
    if !autres.is_empty() {
        match mur::relu(ctx).and_then(|relu| enregistrer_ce_qui_se_lit::<F>(&relu, cle.clone(), autres, depuis, note, forcer, confirme)) {
            Ok(FicheEnregistree::Ecrite { ecrits: x, phrase, enregistre_a, .. }) => {
                if enregistre_a.is_some() {
                    phrases = vec![phrase.to_string()];
                }
                ecrits.extend(x);
            }
            autre => {
                ecrire_fichier::<F>(ctx, &avant)?;
                return autre;
            }
        }
    }
    phrases.extend(F::apres_ecriture(ctx, cle.as_ref(), &redites)?);
    Ok(FicheEnregistree::Ecrite { cle, ecrits, enregistre_a, enregistre_dit, phrase: socle::phrase!("{}", phrases.join(" ")) })
}

/// ENREGISTRER LES CASES `changements` DE LA FICHE `cle`, dont aucune ne porte de valeur a saisir de nouveau.
fn enregistrer_ce_qui_se_lit<F: SorteDeFiche>(ctx: &Contexte, cle: Option<F::Cle>, changements: Vec<F::Changement>, depuis: Option<Jour>, note: Option<&str>, forcer: bool, confirme: bool) -> R<FicheEnregistree<F::Cle>> {
    let p = preparer::<F>(ctx, cle.as_ref(), |plate| {
        changements
            .into_iter()
            .map(|ch| {
                let k = F::case_changee(&ch);
                F::appliquer(plate, ch);
                k
            })
            .collect()
    })?;
    // CONFIRME, la boite ne se montre plus : seule la date qu'elle proposait sert, quand la charge n'en dit pas.
    let depuis = match (confirme, depuis) {
        (true, Some(d)) => Some(d),
        (true, None) => date_d_un_changement_confirme(ctx, &p)?,
        (false, depuis) => {
            if let Some(a) = avertissement(ctx, &p)? {
                let phrase = if a.depuis.is_some() { "Ce qui change se date : rien n'est écrit." } else { "À confirmer : rien n'est écrit." };
                return Ok(FicheEnregistree::Avertie { phrases: avertissement_en_phrases(&a), avertissement: a, phrase: socle::texte::Phrase::fixe(phrase) });
            }
            depuis
        }
    };
    let neuve = F::NOM != NomDeFiche::Entreprise && cle.is_none();
    // UNE DATE DANS UN MOIS DEJA PARTI se dit, sans rien refuser : ce qui est parti (une DSN, des documents) dit encore
    // l'ancienne valeur. Une date d'apres n'en dit rien.
    let touche_le_parti = match depuis {
        Some(d) => super::dernier_mois_parti(ctx, F::NOM, p.cle.as_ref().and_then(F::salarie))?.filter(|m| d.mois_civil() <= *m).map(|m| {
            format!(
                "Ce qui est parti jusqu'à {} garde l'ancienne valeur.",
                m.libelle(socle::mois::Graphie::Accentuee)
            )
        }),
        None => None,
    };
    let e = ecrire_fiche::<F>(ctx, p, if forcer { Forcer::Forme } else { Forcer::Rien }, depuis, note)?;
    let en_erreur = e.anomalies.iter().any(|a| a.gravite == Gravite::Erreur);
    // Une fiche creee se nomme ensuite par sa cle (la saisie d'une carte, `cle` d'une autre ecriture) : la reponse la rend.
    let phrase = match (e.ecrit, neuve, forcer && en_erreur) {
        (false, _, _) => crate::enveloppe::RIEN_N_A_CHANGE,
        (true, _, true) => "Enregistré malgré les erreurs.",
        (true, true, false) => "Fiche créée.",
        (true, false, false) => "Enregistré.",
    };
    let enregistre_a = e.ecrit.then(|| socle::temps::secondes().a_la_seconde());
    let enregistre_dit = crate::enveloppe::enregistre_dit(enregistre_a);
    let inscrit = if e.ecrit { F::apres_ecriture(ctx, e.cle.as_ref(), &e.champs)? } else { Vec::new() };
    let touche_le_parti = if e.ecrit { touche_le_parti } else { None };
    let phrase = socle::phrase!("{}", std::iter::once(phrase.to_string()).chain(touche_le_parti).chain(inscrit).collect::<Vec<_>>().join(" "));
    Ok(FicheEnregistree::Ecrite { cle: e.cle, ecrits: e.champs, enregistre_a, enregistre_dit, phrase })
}

/// LA REPONSE A LA DEMANDE D'UNE VALEUR QUI NE SE LIT PLUS (`crate::redire`) : chaque changement redit une case de la
/// fiche `cle` qui porte une valeur illisible. Quelle que soit la case (celles qui s'ecrivent a part comprises : le taux
/// AT/MP, les autres etablissements), sa premiere valeur illisible (`droit::fiche::premiere_illisible`) est remplacee,
/// a son `depuis` (aucun : de tout temps), par la reponse : la valeur saisie, ou vide expres. Elle ne demande aucune date
/// d'effet (elle a la sienne : `depuis` de la charge ne compte pas) ; ce que le moteur inscrit apres une saisie
/// (`SorteDeFiche::apres_ecriture`), `enregistrer` le fait une fois tout ecrit.
///
/// La case se juge sur la fiche telle que l'ecran la montre, ou elle vaut ce que l'entree illisible lui faisait valoir :
/// vide ; seules se jugent les cases que la reponse ecrit, jamais les autres cases de la fiche. Ce qui se derive de la
/// case la suit, a la meme date, si l'entree redite est sa derniere ; sinon rien d'autre ne bouge. Une reponse apres laquelle cette entree est encore illisible refuse : elle ne rend jamais « Enregistré ».
fn redire<F: SorteDeFiche>(ctx: &Contexte, cle: Option<F::Cle>, changements: Vec<F::Changement>, note: Option<&str>, forcer: bool, confirme: bool) -> R<FicheEnregistree<F::Cle>> {
    let absente = || socle::refus!("La fiche {} {} n'existe pas : rien n'est écrit.", F::NOM, cle.as_ref().map(F::cle_dite).into_iter().collect::<String>());
    let montree = F::montree(ctx, cle.as_ref()).ok_or_else(absente)?;
    let mut contenu = lire_fichier::<F>(ctx)?;
    let brute = F::existante(&mut contenu, cle.as_ref()).ok_or_else(absente)?;
    let mut ecrits: Vec<CaseDeFiche> = Vec::new();
    let mut usages: Vec<String> = Vec::new();
    let mut anomalies: Vec<Anomalie> = Vec::new();
    for ch in changements {
        let k = F::case_changee(&ch);
        let libelle = crate::redire::libelle_dit(F::NOM, k)?;
        let Some(sienne) = droit::fiche::premiere_illisible(&*brute, k) else {
            return Err(socle::refus!("Rien à saisir de nouveau pour {} : sa valeur se lit. Rien n'a été enregistré.", libelle));
        };
        let vide = F::changement(&F::Plate::default(), k).ok_or_else(|| plain(format!("La case {} n'est pas de la fiche {}.", k, F::NOM)))?;
        let mut avant = montree.clone();
        F::appliquer(&mut avant, vide);
        let mut apres = avant.clone();
        F::appliquer(&mut apres, ch);
        F::ajuster(&avant, &mut apres);
        let mut fautes = F::reconnaitre(ctx, &avant, &mut apres)?;
        F::refuser(ctx, cle.as_ref(), &avant, &apres)?;
        fautes.extend(F::deriver(&mut apres, true, &|c| c == k)?);
        if !fautes.is_empty() {
            return Err(fiche_refusee(F::NOM, &champs::des_fautes(F::NOM, &fautes)?)?);
        }
        // CE QUI SE DERIVE DE LA CASE (le nom declare du nom saisi, l'adresse…) la suit a sa date quand l'entree redite est
        // la derniere de la case : rien ne vient apres elle. Une entree plus ancienne ne touche pas la derivee, qu'une
        // valeur plus recente de la case a faite : elle ne bouge pas.
        let derniere = brute.depuis(k).last() == Some(&sienne);
        let derivees = F::differentes(&avant, &apres).into_iter().filter(|c| derniere && *c != k);
        let cases: Vec<CaseDeFiche> = std::iter::once(k).chain(derivees).collect();
        // Seules se jugent les cases que la reponse ecrit : une erreur qu'une autre case porte deja (forcee, ou posee « A
        // COMPLETER » par l'import) n'est pas ce qu'on saisit, et ne bloque pas la reponse.
        let jugees: Vec<Anomalie> = champs::verifier_fiche(F::a_juger(&apres))?.into_iter().filter(|a| cases.contains(&a.champ)).collect();
        if (if forcer { Forcer::Forme } else { Forcer::Rien }).refuse(&jugees) {
            return Err(fiche_refusee(F::NOM, &jugees)?);
        }
        anomalies.extend(jugees);
        usages.extend(F::usage(ctx, &avant, &apres)?);
        for c in &cases {
            let ch = F::changement(&apres, *c).ok_or_else(|| plain(format!("La case {} n'est pas de la fiche {}.", c, F::NOM)))?;
            FicheDatee::changer(brute, ch, sienne.as_ref(), false, note, None);
        }
        if droit::fiche::premiere_illisible(&*brute, k) == Some(sienne) {
            return Err(socle::refus!(
                socle::du_logiciel!("Après cette réponse, {} ne se lit toujours pas : rien n'a été enregistré."),
                libelle
            ));
        }
        for c in cases {
            if !ecrits.contains(&c) {
                ecrits.push(c);
            }
        }
    }
    if !usages.is_empty() && !confirme {
        let a = Avertissement { changements: Vec::new(), lignes: Vec::new(), depuis: None, pourquoi: None, usage: Some(usages.join(" ")) };
        return Ok(FicheEnregistree::Avertie { phrases: avertissement_en_phrases(&a), avertissement: a, phrase: socle::texte::Phrase::fixe("À confirmer : rien n'est écrit.") });
    }
    ecrire_fichier::<F>(ctx, &contenu)?;
    let en_erreur = anomalies.iter().any(|a| a.gravite == Gravite::Erreur);
    let enregistre_a = Some(socle::temps::secondes().a_la_seconde());
    let enregistre_dit = crate::enveloppe::enregistre_dit(enregistre_a);
    let dit = if en_erreur { "Enregistré malgré les erreurs." } else { "Enregistré." };
    Ok(FicheEnregistree::Ecrite { cle, ecrits, enregistre_a, enregistre_dit, phrase: socle::texte::Phrase::fixe(dit) })
}

// ------------------------------------------------------------------ la verification

/// LES ANOMALIES D'UNE FICHE TAPEE `t`, comme a l'ecriture : derivee (`SorteDeFiche::deriver`, sans forcer : seul ce qui
/// est vide ou faux se refait), verifiee par la table, puis les fautes de ses cases (a la porte, a la reconnaissance, a la
/// derivation), chacune sur sa case. La fiche rendue (`fiches::rendue`) les dit.
pub(crate) fn anomalies_saisies<F: SorteDeFiche>(ctx: &Contexte, t: &Tapee<F::Plate>) -> R<Vec<Anomalie>> {
    let mut derivee = t.fiche.clone();
    let mut fautes = t.fautes.clone();
    fautes.extend(F::reconnaitre(ctx, &F::Plate::default(), &mut derivee)?);
    fautes.extend(F::deriver(&mut derivee, false, &|_| true)?);
    let mut anomalies = champs::verifier_fiche(F::a_juger(&derivee))?;
    anomalies.extend(champs::des_fautes(F::NOM, &fautes)?);
    Ok(anomalies)
}

/// LES ANOMALIES D'UNE FICHE ENREGISTREE `plate` (telle que le moteur la retient, `SorteDeFiche::retenue`), verifiee
/// telle qu'elle est, par la table : la pastille de sa ligne dans la liste (`liste_des_fiches`), les erreurs du bandeau
/// (`ouverture::configuration`) et la fiche ouverte sans saisie (`fiches::rendue`) les comptent ensemble.
pub(crate) fn anomalies_enregistrees<F: SorteDeFiche>(plate: &F::Plate) -> R<Vec<Anomalie>> {
    champs::verifier_fiche(F::a_juger(plate))
}

/// LES ANOMALIES `anomalies` DE LA FICHE `cle`, AVEC CE QUI NE SE LIT PLUS : une valeur que son fichier porte et que le
/// type de sa case ne lit plus se montre sur sa case, jamais vide (`redire::anomalies_de`), et y porte sa seule anomalie :
/// la verification, qui la lirait vide, ne dit rien de cette case. La fiche rendue (`rendue`) et les erreurs du bandeau
/// (`ouverture`) les comptent ainsi.
pub(crate) fn avec_les_illisibles<F: SorteDeFiche>(ctx: &Contexte, cle: Option<&F::Cle>, anomalies: Vec<Anomalie>) -> Vec<Anomalie> {
    let Some(brute) = F::brute(ctx, cle) else { return anomalies };
    // Sans cle, la fiche que `brute` rend est celle de l'employeur.
    let nommee = match cle {
        Some(c) => F::nommee(c.clone()),
        None => FicheNommee::Entreprise,
    };
    let illisibles = crate::redire::anomalies_de(brute, &nommee);
    let autres: Vec<Anomalie> = anomalies.into_iter().filter(|a| !illisibles.iter().any(|i| i.champ == a.champ)).collect();
    illisibles.into_iter().chain(autres).collect()
}

/// CE QUE L'ECRAN DIT D'UNE ANOMALIE `a` DE LA FICHE `nom` : sa case, nommee comme la fiche la montre (son libelle), et
/// son message (« Département de naissance : le NIR dit… ») ; une case sans libelle, son message seul. Jamais le nom de
/// la case dans le code : il n'est pas fait pour l'ecran.
fn phrase_d_anomalie(nom: NomDeFiche, a: &Anomalie) -> R<String> {
    Ok(match cases_des_fiches::champ(nom, a.champ)?.map(|c| c.libelle).filter(|l| !l.is_empty()) {
        Some(l) => socle::forme::case_refusee(&l, &a.message),
        None => a.message.clone(),
    })
}

