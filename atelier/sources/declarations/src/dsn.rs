//! La DSN mensuelle, dans la version de la norme NEODeS que son mois principal declare appelle
//! (`norme::de_la_mensuelle`, `logiciel/donnees/norme-dsn-base.json`).
//!
//! Le fichier est une suite de lignes `RUBRIQUE,'valeur'` separees par CRLF,
//! ecrites en latin-1 par l'appelant. Le moteur refuse plutot que d'ecrire une
//! valeur qu'il ne sait pas.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fmt::Display;
use std::path::Path;

use droit::assiette::Assiette;
use droit::base_assujettie::{BaseAssujettie, TypeDeComposant};
use droit::code_cotisation::{CleDeTotalisation, CodeCotisation81, IdentifiantDAffiliation};
use droit::nature_declaration::NatureDeLaDeclaration;
use droit::type_declaration::TypeDeLaDeclaration;
use droit::bordereau::{AssietteDuBordereau, MontantDuBordereau};
use droit::bareme::{self, bareme_applique, EntrepriseLue};
use droit::fiche::QuiSeRemplit as _;
use droit::fiche::{ChampsEntreprise, DeclarantDsn, Lue, Nic};
use droit::forme_bareme::{CotisationDsn, CotisationSupplementaire, IdDeCotisation, Pile, Rubrique, PREVOYANCE};
use documents::bordereau::{self, Destinataire, LigneBordereau, TauxDeLaLigne};
use droit::autre_revenu_brut::AutreElementDeRevenuBrut;
use droit::contexte::IdSalarie;
use engagement::calcul::Paie;
use engagement::etats::PrelevementDeLaCorrection;
use droit::contexte::{aujourdhui, Contexte};
use droit::natures::{contrat_court, Fraction, IdentifiantDeDeclaration, ListeDeLaNorme, Mesure, MotifDeRupture, Nature, NumeroDOrdre, RemunerationDeChaquePaie, RubriqueDeLaNorme, TypeDActivite, TypeDeRemuneration, UniteDeMesure};
use socle::date::{Anciennete, Duree, EnJours, Jour, Periode};
use socle::mode::Mode;
use socle::mois::{Annee, Mois};
use socle::echec::{refus_avec, Lieu, R};
use socle::grandeurs::{ecrit::norme, Cachets, Heures, Jours, Montant, Signe, Taux, Unites};
use socle::refus;
use droit::organismes::{AdhesionDeLaCotisation, CodeCtp, Ctp, IdentifiantDOrganisme, OrganismeDeLaDsn, Organismes, QualifiantDAssiette, ReferenceDAdhesion, RoleDuContrat, Versement};
use engagement::numeros::NumeroContrat;
use engagement::variables::VariablesDeLaCompagnie;
use droit::pas::{self, TauxRecu, ZoneDuPas};

pub const LOGICIEL: &str = "PUPPETPAIE";
pub const VERSION: &str = "1.0.0";

/// Le code de `v` si la liste de la norme `norme` l'a ; sinon le refus `HorsDeLaVersion` (« Une rubrique assortie d'une
/// liste de valeurs ne peut contenir qu'une des valeurs indiquees dans cette liste », cahier 2027.1.1 p. 86,
/// `texte-2027/chapitre-4-controles.txt` l. 164). Le seul chemin par lequel un code d'une liste de la norme devient une
/// valeur de fichier (`Fichier::ecrire_code`, `changements_contrat`).
pub(crate) fn code_admis<T: droit::natures::ListeDeLaNorme>(norme: &crate::norme::Norme, v: T) -> R<&'static str> {
    if norme.a_dans_sa_liste(v)? {
        return Ok(v.code_de_la_norme());
    }
    let bornes = match (v.depuis(), v.jusqu_a()) {
        (Some(d), Some(j)) => format!("il n'y est que de {} à {}", d, j),
        (Some(d), None) => format!("il n'y est qu'à partir de {}", d),
        (None, Some(j)) => format!("il n'y est que jusqu'à {}", j),
        (None, None) => String::new(),
    };
    Err(socle::echec::erreur(
        socle::echec::Classe::HorsDeLaVersion,
        socle::mots!(
            "{} « {} » ({}) : la liste de la norme {} ne l'a pas ({}) ; la déclaration serait rejetée. Rien n'est écrit.",
            T::quoi(),
            v.code_de_la_norme(),
            T::RUBRIQUE,
            norme.version,
            bornes
        ),
    ))
}

/// L'accumulateur de lignes DSN, et la version de la norme du fichier qu'il fabrique.
pub struct Fichier {
    /// Les lignes ecrites, `(rubrique, valeur)`, dans l'ordre : une ligne garde sa rubrique jusqu'au texte (`texte`).
    pub lignes: Vec<(RubriqueDeLaNorme, String)>,
    norme: Option<crate::norme::Norme>,
    /// L'Urssaf de l'etablissement que ce fichier declare (`droit::urssaf::identifiant`), que ses lignes 81 nomment.
    urssaf: Option<IdentifiantDOrganisme>,
    /// L'individu en cours d'ecriture n'a qu'UN bloc « Contrat - S21.G00.40 » dans la declaration : S21.G00.78.006 ne
    /// s'ecrit pas. « Dans le cas de la declaration d'un contrat unique, cette rubrique n'est pas a renseigner. »
    /// (cahier technique 2026.1, p. 298, `atelier/reference/norme-dsn/texte/bloc-S21.G00.79.txt` l. 9-14).
    /// Pose par `generer` individu par individu ; faux ailleurs (la rubrique s'ecrit).
    pub contrat_unique: bool,
    /// Chaque base 31 ecrite, l'affiliation qu'elle cite (78.005) et l'adhesion sous laquelle elle se declare :
    /// (rang de l'individu, contrat, 70.012 cite, reference de l'adhesion), que `verifier_affiliations` retrouve dans
    /// le texte. Le rang est le nombre de S21.G00.30.002 ecrits jusque-la : le numero de contrat est celui d'un salarie
    /// et le 70.012 se compte par individu (CCH-12), deux individus peuvent donc porter les memes.
    citees: Vec<(usize, Option<NumeroContrat>, IdentifiantDAffiliation, ReferenceDAdhesion)>,
}

impl Fichier {
    /// S21.G00.30.002, le nom de l'individu, obligatoire : chaque individu l'ecrit une fois (`bloc_individu`).
    const NOM: RubriqueDeLaNorme = droit::rubrique!("S21.G00.30.002");

    /// Un morceau de fichier sans version (un bloc qu'on insere, un essai) : il ne decide d'aucune rubrique.
    pub fn nouveau() -> Fichier {
        Fichier { lignes: Vec::new(), norme: None, urssaf: None, contrat_unique: false, citees: Vec::new() }
    }

    /// Le fichier d'une version de la norme : `S10.G00.00.006` s'ecrit depuis elle (`ecrire_la_version`), et les
    /// rubriques qu'une version a retirees ou ajoutees se decident par elle (`norme()`).
    pub fn en_norme(norme: crate::norme::Norme) -> Fichier {
        Fichier { lignes: Vec::new(), norme: Some(norme), urssaf: None, contrat_unique: false, citees: Vec::new() }
    }

    /// Ce fichier, qui declare un etablissement dont l'Urssaf est `urssaf`.
    pub fn d_un_etablissement(self, urssaf: IdentifiantDOrganisme) -> Fichier {
        Fichier { urssaf: Some(urssaf), ..self }
    }

    /// Ce que ce fichier ecrit de l'organisme `o` ; l'Urssaf, dans un fichier qui n'en nomme pas, refuse.
    fn identifiant(&self, o: &OrganismeDeLaDsn) -> R<IdentifiantDOrganisme> {
        match (o, &self.urssaf) {
            (OrganismeDeLaDsn::Identifie(i), _) => Ok(i.clone()),
            (OrganismeDeLaDsn::Urssaf, Some(u)) => Ok(u.clone()),
            (OrganismeDeLaDsn::Urssaf, None) => Err(socle::echec::erreur(
                socle::echec::Classe::DefautDuLogiciel,
                socle::du_logiciel!("Ce fichier déclare une cotisation à l'Urssaf sans dire l'Urssaf de l'établissement."),
            )),
        }
    }

    /// S21.G00.78.005 d'une base 31 du contrat `contrat` : l'affiliation `id` que son bloc 70 a ecrite pour l'adhesion
    /// `reference`, notee pour `verifier_affiliations`.
    fn citer(&mut self, contrat: Option<NumeroContrat>, id: IdentifiantDAffiliation, reference: ReferenceDAdhesion) {
        self.add(droit::rubrique!("S21.G00.78.005"), &id);
        let individu = self.lignes.iter().filter(|(r, _)| *r == Fichier::NOM).count();
        self.citees.push((individu, contrat, id, reference));
    }

    /// La version de la norme de ce fichier ; un morceau sans version refuse de decider.
    pub fn norme(&self) -> R<&crate::norme::Norme> {
        self.norme.as_ref().ok_or_else(|| {
            socle::echec::a_la_cle(
                socle::du_logiciel!("Une DSN s'écrit sans version de la norme : les rubriques qu'elle admet ne se décident pas."),
                "S10.G00.00.006",
                "Fichier::en_norme",
            )
        })
    }

    /// `S10.G00.00.006`, le numero de version de la norme utilisee.
    pub fn ecrire_la_version(&mut self) -> R<()> {
        let v = self.norme()?.version;
        self.add(<droit::natures::VersionDeLaNorme as droit::natures::ListeDeLaNorme>::RUBRIQUE, v);
        Ok(())
    }

    /// UN CODE D'UNE LISTE DE LA NORME (`droit::natures::ListeDeLaNorme`), dans sa rubrique : il ne s'ecrit que si la
    /// liste de la version de ce fichier l'a (« Une rubrique assortie d'une liste de valeurs ne peut contenir qu'une des
    /// valeurs indiquees dans cette liste », cahier 2027.1.1 p. 86, `texte-2027/chapitre-4-controles.txt` l. 164).
    pub fn ecrire_code<T: droit::natures::ListeDeLaNorme>(&mut self, v: T) -> R<()> {
        let code = code_admis(self.norme()?, v)?;
        self.add(T::RUBRIQUE, code);
        Ok(())
    }

    pub fn add(&mut self, rubrique: RubriqueDeLaNorme, valeur: impl Display) {
        self.lignes.push((rubrique, valeur.to_string()));
    }

    /// Une valeur absente ne s'ecrit pas « None » : c'est un refus.
    pub fn add_opt(&mut self, rubrique: RubriqueDeLaNorme, valeur: Option<impl Display>) -> R<()> {
        match valeur {
            Some(v) => {
                self.add(rubrique, v);
                Ok(())
            }
            None => Err(absente(rubrique)),
        }
    }

    /// LE COMPLEMENT D'ADRESSE (S10.G00.01.009, S21.G00.06.007, S21.G00.11.006 : « Complement de la localisation de la
    /// construction », facultatif, X [1,50], `atelier/reference/norme-dsn/texte/bloc-S21.G00.06.txt` l. 98-110) : la
    /// seconde ligne de l'adresse, ecrite entiere quand la fiche la dit, absente sinon.
    pub fn add_complement(&mut self, rubrique: RubriqueDeLaNorme, case: &Option<droit::fiche::LigneAdresse>) {
        if let Some(t) = case.remplie() {
            self.add(rubrique, t);
        }
    }

    /// La valeur `case` que la rubrique exige, celle de la case `nom` de `fiche` : vide, elle refuse en la nommant, et y mene
    /// (`CaseARemplir::manque`).
    pub fn add_case<T: AsRef<str>, F: droit::fiche::QuiSeRemplit>(&mut self, rubrique: RubriqueDeLaNorme, case: &Option<T>, fiche: &F, nom: F::Case) -> R<()> {
        match case {
            None => Err(fiche.a_remplir(nom).manque()),
            Some(t) => {
                self.add(rubrique, t.as_ref());
                Ok(())
            }
        }
    }

    /// Le texte du fichier : chaque ligne `rubrique,'valeur'`, terminee par CR LF.
    pub fn texte(&self) -> String {
        let mut t = self.lignes.iter().map(|(r, v)| format!("{},'{}'", r, v)).collect::<Vec<_>>().join("\r\n");
        t.push_str("\r\n");
        t
    }
}

/// UNE LIGNE QUE LE MOTEUR A ECRITE (`Fichier::add` : `rubrique,'valeur'`), relue : sa rubrique, aucune si la ligne n'en
/// ecrit pas, et sa valeur sans ses guillemets.
fn ligne_ecrite(l: &str) -> (Option<RubriqueDeLaNorme>, String) {
    match l.split_once(',') {
        Some((k, v)) => (RubriqueDeLaNorme::lue(k), v.trim().trim_matches('\'').to_string()),
        None => (None, String::new()),
    }
}

#[track_caller]
fn absente(rubrique: RubriqueDeLaNorme) -> socle::echec::Echec {
    refus!(
        "{} : valeur absente. Une rubrique DSN sans valeur ne s'écrit pas — et surtout pas avec le mot None.",
        rubrique
    )
}

/// Le bloc `S10.G00.02` (contact émetteur), commun à la mensuelle et aux signalements : UNE personne, celle que les
/// organismes contactent (`declarant_dsn` de la fiche Employeur), civilité, nom, courriel et téléphone. Cahier
/// technique DSN 2026.1, p. 132 (`norme-dsn/texte/bloc-S10.G00.02.txt`, lignes 15-45) : « Acteur à contacter, chez
/// le déclarant » ; `02.001` : « 01 - monsieur / 02 - madame » ; `02.002` : « Nom, prénom de l'agent de l'émetteur
/// pouvant donner des précisions sur cet envoi ». Le nom ne vient plus du signataire (le courriel et le téléphone
/// venaient déjà du déclarant : deux personnes dans le même bloc), et la civilité n'est plus « 01 » en dur : elle
/// se lit dans la fiche, sinon refus.
pub fn contact_emetteur(f: &mut Fichier, ent: &ChampsEntreprise) -> R<()> {
    let decl = ent.declarant_dsn.exigee(&ent, droit::fiche::CaseEntreprise::DeclarantDsn)?;
    let civilite = match decl.civilite.code() {
        Some(c @ ("01" | "02")) => c,
        autre => {
            return Err(droit::fiche::CaseARemplir::de_l_entreprise(droit::fiche::CaseEntreprise::DeclarantDsn).a_la_case(droit::fiche::CaseDeclarantDsn::Civilite).refus(socle::echec::Classe::Refuse, socle::mots!(
                "La civilité de la personne que les organismes contactent {} : Monsieur ou Madame. Rien n'est écrit.",
                match autre {
                    Some(c) => format!("vaut « {} », ni 01 ni 02", c),
                    None => "manque".to_string(),
                }
            )).selon(&droit::avis::textes()?.civilite_du_contact))
        }
    };
    f.add(droit::rubrique!("S10.G00.02.001"), civilite);
    if decl.nom_prenom.remplie().is_none() {
        return Err(droit::fiche::CaseARemplir::de_l_entreprise(droit::fiche::CaseEntreprise::DeclarantDsn).a_la_case(droit::fiche::CaseDeclarantDsn::NomPrenom).refus(
            socle::echec::Classe::Refuse,
            socle::mots!("Il manque le nom de la personne que les organismes contactent. Il s'écrit en S10.G00.02.002 et S20.G00.07.001. Rien n'est écrit."),
        ));
    }
    f.add_case(droit::rubrique!("S10.G00.02.002"), &decl.nom_prenom, &droit::fiche::LeContactDsn, droit::fiche::CaseDeclarantDsn::NomPrenom)?;
    f.add_case(droit::rubrique!("S10.G00.02.004"), &decl.email, &droit::fiche::LeContactDsn, droit::fiche::CaseDeclarantDsn::Email)?;
    f.add_case(droit::rubrique!("S10.G00.02.005"), &decl.tel, &droit::fiche::LeContactDsn, droit::fiche::CaseDeclarantDsn::Tel)?;
    Ok(())
}

/// Le bloc `S20.G00.07` (contact chez le declare) de la personne que les organismes contactent (`declarant_dsn`), commun
/// a la mensuelle et aux signalements : nom, telephone, courriel, type.
pub fn contact_chez_le_declare(f: &mut Fichier, ent: &ChampsEntreprise) -> R<()> {
    let decl = ent.declarant_dsn.exigee(&ent, droit::fiche::CaseEntreprise::DeclarantDsn)?;
    f.add_case(droit::rubrique!("S20.G00.07.001"), &decl.nom_prenom, &droit::fiche::LeContactDsn, droit::fiche::CaseDeclarantDsn::NomPrenom)?;
    f.add_case(droit::rubrique!("S20.G00.07.002"), &decl.tel, &droit::fiche::LeContactDsn, droit::fiche::CaseDeclarantDsn::Tel)?;
    f.add_case(droit::rubrique!("S20.G00.07.003"), &decl.email, &droit::fiche::LeContactDsn, droit::fiche::CaseDeclarantDsn::Email)?;
    f.add(droit::rubrique!("S20.G00.07.004"), type_du_contact(decl));
    Ok(())
}

/// LE TYPE DU CONTACT CHEZ LE DECLARE (S20.G00.07.004), commun a la mensuelle, aux signalements et a l'amorcage. Le
/// moteur ne declare qu'UN contact (`declarant_dsn`) : celui qui repond aux organismes pour toute la declaration. La
/// norme (cahier technique 2027.1.1, `norme-dsn/texte-2027/bloc-S20.G00.07.txt`, rubrique « Type », les valeurs
/// lignes 67-80) donne la liste ; « 04 - Contact chez le declare recouvrant, entre autres, des cotisations de Securite
/// Sociale (Urssaf CN, MSA) et contributions assurance chomage et cotisations AGS (France Travail) » est celui-la. Les
/// types 14 et 17 (referent handicap des 250 salaries et plus, medecine du travail interne) ne sont pas ce contact-la.
/// Une compagnie neuve n'a donc rien a choisir (la fiche ne montre pas cette case, et « Pour demarrer » ne la
/// demande pas) ; une valeur posee dans la fiche (`declarant_dsn.qualite`) reste lue telle quelle.
pub const TYPE_CONTACT_ORDINAIRE: &str = "04";

/// Le type du contact a ecrire en S20.G00.07.004 : celui de la fiche s'il y en a un, sinon [`TYPE_CONTACT_ORDINAIRE`].
fn type_du_contact(decl: &DeclarantDsn) -> &str {
    match decl.qualite.remplie() {
        Some(q) => q,
        None => TYPE_CONTACT_ORDINAIRE,
    }
}

/// L'IDENTIFIANT DU SERVICE DE PREVENTION ET DE SANTE AU TRAVAIL DE L'ETABLISSEMENT (S21.G00.11.025 : « Cette rubrique doit
/// etre renseignee par l'identifiant du service de prevention et de sante au travail (SPST). La definition de cet
/// identifiant est precisee dans la fiche consigne dediee », `X [1,14]`, conditionnelle en mensuelle ; cahier 2027.1.1,
/// `norme-dsn/texte-2027/bloc-S21.G00.11.txt` l. 232-237 ; la norme 2026 a deja la rubrique, `norme-dsn/texte/bloc-S21.G00.11.txt` l. 38). La fiche consigne est la 3370 de
/// net-entreprises (`atelier/reference/sources/net-entreprises-base-connaissances/net-entreprises-fiche3370-spst-dsn-
/// mensuelle-20260826.txt`) : la declaration est « attendue en DSN à partir de la version de norme P27V01 » (l. 2) ;
/// « Les rubriques permettant de renseigner le SPST en DSN doivent être renseignées à partir des valeurs disponibles en
/// colonne « mt_lib_court » du référentiel (par exemple : MT189) » (l. 11) ; un employeur qui recourt a un seul SPST
/// interentreprises y porte « La valeur [qui] provient du référentiel Urssaf (« MTXX ») » (l. 16), un SPST autonome
/// « MT01 » (l. 19), qui demande le contact de type 17 (`contact_sante_travail`). La fiche ne porte qu'un service pour la
/// compagnie : c'est celui de l'etablissement ; le SPST « particulier » d'un salarie (S21.G00.30.030, cas 3 et 4 de la
/// fiche) ne s'ecrit pas.
///
/// L'identifiant vient du code de la fiche (`medecine_travail`, celui de la DPAE) : `CodeMedecine::identifiant_spst`, MT01
/// pour la medecine interne (MT999). Les deux codes viennent du meme referentiel (la fiche 3370, l. 10 ; la page du jeu,
/// `urssaf-sst-dpae/`) ; qu'ils soient le meme code est une inference. Rend l'identifiant quand la fiche dit son service et
/// que la version du fichier est 2027 ou apres ; sinon rien.
fn spst_ecrit(f: &Fichier, ent_e: &ChampsEntreprise) -> R<Option<droit::fiche::IdentifiantSpst>> {
    let Some(code) = ent_e.medecine_travail.dite() else { return Ok(None) };
    if !norme_du_spst(f.norme()?)?
        || !usage_admet(f, droit::rubrique!("S21.G00.11.025"), NatureDeLaDeclaration::Mensuelle)?
    {
        return Ok(None);
    }
    code.identifiant_spst().map(Some)
}

/// La version `n` a-t-elle les rubriques du SPST (`spst_ecrit`) : 2027 ou apres ?
fn norme_du_spst(n: &crate::norme::Norme) -> R<bool> {
    Ok(crate::norme::Norme::rang(n.version)? >= crate::norme::Norme::rang(droit::natures::VersionDeLaNorme::P27V01)?)
}

/// LA MENSUELLE DE `mois` DECLARE-T-ELLE LE SERVICE DE SANTE AU TRAVAIL (`spst_ecrit`) ?
pub fn declare_le_service_de_sante(mois: Mois) -> R<bool> {
    norme_du_spst(&crate::norme::de_la_mensuelle(mois)?)
}

/// LE CONTACT DE LA MEDECINE DU TRAVAIL INTERNE (S20.G00.07 de type 17). Norme 2027 (cahier technique 2027.1.1,
/// `norme-dsn/texte-2027/bloc-S20.G00.07.txt` l. 46-65 et 81, CCH-11 de S20.G00.07.004) : « Si et seulement si la
/// declaration contient un bloc Etablissement - S21.G00.11 avec la rubrique Identifiant du SPST - S21.G00.11.025 renseignee
/// avec la valeur MT01 - MEDECINE INTERNE ETABLISSEMENT [...], alors un bloc Contact chez le declare - S20.G00.07 de type 17
/// [...] doit obligatoirement etre present. Dans le cas contraire, il est interdit. » ; c'est « le medecin du travail ou
/// un interlocuteur place sous sa responsabilite, pour la transmission des arrets de travail ». Il vient de la fiche
/// (`contact_sante_travail`, montre et demande quand le code vaut MT999, `champs-base.json`) ; sans lui, la DSN refuse.
fn contact_sante_travail(f: &mut Fichier, ent_e: &ChampsEntreprise) -> R<()> {
    if !spst_ecrit(f, ent_e)?.is_some_and(|s| s.interne()) {
        return Ok(());
    }
    let c = ent_e.contact_sante_travail.dite();
    let lu = |k: fn(&droit::fiche::ContactSanteTravail) -> &Option<String>| c.and_then(|c| k(c).portee());
    let (nom_prenom, tel, email) = (lu(|c| &c.nom_prenom), lu(|c| &c.tel), c.and_then(|c| c.email.portee()));
    let (Some(nom_prenom), Some(tel), Some(email)) = (nom_prenom, tel, email) else {
        let manque: Vec<&str> = [(nom_prenom, "nom et prénom"), (tel, "téléphone"), (email, "courriel")]
            .into_iter()
            .filter(|(k, _)| k.is_none())
            .map(|(_, l)| l)
            .collect();
        return Err(droit::fiche::CaseARemplir::de_l_entreprise(droit::fiche::CaseEntreprise::ContactSanteTravail).refus(
            socle::echec::Classe::Refuse,
            socle::mots!(
                "La médecine du travail de la compagnie est interne (code MT999) : la DSN déclare qui y répond, le médecin du travail ou une personne sous sa responsabilité (S20.G00.07, type 17). Manque : {}. Rien n'est écrit.",
                manque.join(", ")
            ),
        ));
    };
    f.add(droit::rubrique!("S20.G00.07.001"), nom_prenom);
    f.add(droit::rubrique!("S20.G00.07.002"), tel);
    f.add(droit::rubrique!("S20.G00.07.003"), email);
    f.add(droit::rubrique!("S20.G00.07.004"), "17");
    Ok(())
}

/// Un montant de la paie, ou son oppose dans une regularisation qui annule ce qui etait declare : sous son signe, tel
/// que la norme l'ecrit (`norme::montant`).
pub fn ms(x: Montant, signe: Signe) -> String {
    norme::montant(signe.de(x))
}

fn cle_salarie(p: &Paie) -> IdSalarie {
    p.salarie.id.clone()
}

// ------------------------------------------------- les emplois multiples (S21.G00.40.036)

/// L'emploi qu'un contrat declare : ce que le bloc 40 en dit (PCS-ESE `40.004`, code emploi `40.005`, libelle
/// `40.006`), lu sur la fiche telle que l'engagement l'a faite (`emplois::emploi_de`).
fn emploi_declare(p: &Paie) -> (Option<String>, Option<String>, Option<String>) {
    let s = &p.salarie;
    (s.pcs_ese.en_texte(), s.code_emploi_ft.en_texte(), s.emploi.en_texte())
}

/// Les contrats d'une periode de paie : la paie ecrite de chaque engagement valide du mois
/// (`engagement::etats::validees_du_mois`), dans l'ordre de l'ecran ; rien si le mois n'a pas de saisie. Un engagement
/// en saisie n'y est pas : une declaration ne lit que l'engagement valide. Ils completent ceux qu'une declaration
/// porte : la DSN d'un etablissement ne porte pas les contrats d'un autre, un signalement n'en porte qu'un.
pub fn contrats_du_mois(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, mois: Mois, departs: &engagement::departs::Departs) -> R<Vec<Paie>> {
    let mut paies: Vec<Paie> = engagement::etats::validees_du_mois(ctx, compagnie, mois, departs)?.into_iter().flat_map(|(_, paies)| paies).collect();
    // Un contrat fini dont des rappels de salaire se versent ce mois (`engagement::etats::versements_valides_du_mois`) :
    // la DSN du mois le declare, son bloc 40 compris.
    paies.extend(engagement::etats::versements_valides_du_mois(ctx, compagnie, mois)?);
    Ok(paies)
}

/// `S21.G00.40.036` (code emplois multiples) du contrat `p` : « 02 - emplois multiples » si le salarie tient plus
/// d'un emploi chez la compagnie dans la periode de paie, « 01 - emploi unique » sinon. Cahier technique DSN 2026.1,
/// p. 199 (`norme-dsn/texte/bloc-S21.G00.40.txt`, lignes 1174-1183) : « Cette rubrique précise si le salarié a
/// plusieurs emplois chez un même employeur au cours d'une même période de paie. » `autres` : les contrats de la
/// meme periode (ceux de la declaration et ceux des engagements valides du mois), de tous les salaries ; seuls ceux de
/// `p` comptent.
/// INFERENCE, ecrite comme telle : un emploi est ce que le bloc 40 decrit (PCS, code, libelle), la norme ne le
/// definit pas autrement ; deux contrats du meme metier restent un emploi. L'aide a la codification de l'Agirc-Arrco dit
/// plus : « Un salarié peut cumuler, au cours d'une même période d'activité, deux contrats – le « Code emplois multiples –
/// S21.G00.40.036 » doit alors être déclaré avec la valeur « 02 – emplois multiples » »
/// (`agirc-arrco/agirc-arrco-aide-codification-dsn-ct2026-v1.0-20251201.txt`, l. 5090-5092), avec un emploi cadre et un
/// emploi non cadre pour exemple.
pub fn emplois_multiples(p: &Paie, autres: &[&Paie]) -> &'static str {
    let cle = cle_salarie(p);
    let mut emplois: BTreeSet<(Option<String>, Option<String>, Option<String>)> = autres.iter().filter(|q| cle_salarie(q) == cle).map(|q| emploi_declare(q)).collect();
    emplois.insert(emploi_declare(p));
    if emplois.len() > 1 {
        "02"
    } else {
        "01"
    }
}

// ------------------------------------------------- l'individu (S21.G00.30)

/// LE BLOC 30 D'UN INDIVIDU, de son NIR a son matricule, tel que sa fiche le dit (`s` : la DSN mensuelle y met les
/// identifiants du mois declare, `changements_individu::identite_du_mois`). La codification UE se lit par
/// `droit::nationalite::codification_ue` (quatre valeurs, et un ancien 03 se relit) ; le pays de naissance dans la liste livree (`pays.rs`,
/// un code inconnu refuse). L'adresse mel (30.018) est conditionnelle (usage « C », et « conditionne a l'accord
/// explicite » de l'individu : `atelier/reference/norme-dsn/texte/tableaux-des-usages.txt`, `texte/bloc-S21.G00.30.txt`) :
/// elle s'ecrit quand la nature l'admet (`courriel`) et que la fiche la dit.
/// Le niveau du diplome prepare (30.025) suit le contrat d'apprentissage `formation` : la norme l'exige sous les dispositifs 64 et
/// 65 (CCH-11).
pub fn bloc_individu(f: &mut Fichier, nature_dsn: NatureDeLaDeclaration, s: &droit::fiche::FicheSalarie, courriel: bool, formation: Option<&droit::contrat_d_apprentissage::Formation>) -> R<()> {
    crate::ntt::poser_nir(f, s)?;
    f.add_case(droit::rubrique!("S21.G00.30.002"), &s.nom, &s, droit::fiche::CaseSalarie::Nom)?;
    // Le nom d'usage, rubrique conditionnelle (usage C : `atelier/reference/norme-dsn/texte/tableaux-des-usages.txt`,
    // l. 169), quand la fiche le dit.
    if let Some(usage) = s.nom_usage.remplie() {
        f.add(droit::rubrique!("S21.G00.30.003"), usage);
    }
    f.add_case(droit::rubrique!("S21.G00.30.004"), &s.prenom, &s, droit::fiche::CaseSalarie::Prenom)?;
    f.add(droit::rubrique!("S21.G00.30.006"), s.date_naissance.exigee(s, droit::fiche::CaseSalarie::DateNaissance)?.jjmmaaaa());
    f.add_case(droit::rubrique!("S21.G00.30.007"), &s.lieu_naissance, &s, droit::fiche::CaseSalarie::LieuNaissance)?;
    // L'adresse : en France, la voie, le code postal et la localite ; a l'etranger, la voie, la localite si la fiche la
    // dit, le pays et le code de distribution, sans code postal (CCH-12 de S21.G00.30.009 ; cahier technique DSN 2026.1,
    // chapitre 4, « Les contrôles appliqués aux adresses » : `atelier/reference/norme-dsn/texte/chapitre-4-controles.txt`,
    // l. 739-758).
    f.add_case(droit::rubrique!("S21.G00.30.008"), &s.adresse, &s, droit::fiche::CaseSalarie::Adresse)?;
    match s.residence()? {
        droit::fiche::Residence::EnFrance { code_postal } => {
            f.add(droit::rubrique!("S21.G00.30.009"), code_postal);
            f.add_case(droit::rubrique!("S21.G00.30.010"), &s.commune, &s, droit::fiche::CaseSalarie::Commune)?;
        }
        droit::fiche::Residence::ALEtranger(r) => {
            if let Some(localite) = s.commune.remplie() {
                f.add(droit::rubrique!("S21.G00.30.010"), localite);
            }
            f.add(droit::rubrique!("S21.G00.30.011"), r.pays.code());
            f.add(droit::rubrique!("S21.G00.30.012"), r.code_distribution.as_ref().ok_or_else(|| s.sans_code_de_distribution())?);
        }
    }
    f.add(droit::rubrique!("S21.G00.30.013"), s.nationalite_declaree()?.as_str());
    f.add_case(droit::rubrique!("S21.G00.30.014"), &s.departement_naissance, &s, droit::fiche::CaseSalarie::DepartementNaissance)?;
    f.add_case(droit::rubrique!("S21.G00.30.015"), &s.pays_de_naissance()?, s, droit::fiche::CaseSalarie::PaysNaissance)?;
    if let Some(email) = s.email.portee().filter(|_| courriel) {
        f.add(droit::rubrique!("S21.G00.30.018"), email);
    }
    f.add_case(droit::rubrique!("S21.G00.30.019"), &s.code_salarie, &s, droit::fiche::CaseSalarie::CodeSalarie)?;
    if let Some(formation) = formation {
        if usage_admet(f, droit::contrat_d_apprentissage::DiplomePrepare::RUBRIQUE, nature_dsn)? {
            f.ecrire_code(formation.diplome)?;
        }
    }
    Ok(())
}

/// LA REMUNERATION NETTE FISCALE (S21.G00.50.002) d'un versement de net imposable `net_imposable`, dont `non_imposable` du
/// salaire d'un apprenti n'est pas impose : « Plusieurs abattements et exonérations (déterminées en fonction d'un seuil) ne
/// sont pas à déduire : cas des [...] apprentis et stagiaires. [...] Si le revenu [...] est intégralement non imposable, la
/// rubrique est renseignée à zéro » (`bloc-S21.G00.50.txt`).
fn remuneration_nette_fiscale(net_imposable: Montant, non_imposable: Montant) -> Montant {
    match net_imposable.est_nul() {
        true => Montant::ZERO,
        false => net_imposable + non_imposable,
    }
}

/// CE QUI EST EXONERE DE LA REMUNERATION D'UN APPRENTI sur la paie `p` (`Assiette::ApprentiExonere`) : zero d'un autre contrat.
fn exonere_de_l_apprenti(p: &Paie) -> R<Montant> {
    Ok(match base_de_la_paie(p, Assiette::ApprentiExonere)? {
        Some(m) => m,
        None => Montant::ZERO,
    })
}


// ----------------------------------------------------- les entrees

/// Un arret de travail a reporter, tel que le magasin des imprevus le garde (`engagement::imprevus::ArretSaisi`).
#[derive(Clone, Debug)]
pub struct Arret {
    pub saisi: engagement::imprevus::ArretSaisi,
}

impl Arret {
    /// L'arret en sa forme, pour les regles du magasin.
    pub fn forme(&self) -> &engagement::imprevus::ArretSaisi {
        &self.saisi
    }

    /// Une periode commune avec `p` : la regle du bloc 60 (`imprevus::arret_croise`).
    pub fn couvre(&self, p: &Periode) -> R<bool> {
        engagement::imprevus::arret_croise(&self.saisi, p)
    }

    /// L'arret se reporte-t-il dans la DSN mensuelle de `mois` ? La regle de tout imprevu (`a_reporter`).
    pub fn a_reporter(&self, mois: Mois, departs: &engagement::departs::Departs) -> R<bool> {
        a_reporter(&engagement::imprevus::Imprevu::Arret(self.saisi.clone()), mois, departs)
    }

    /// L'arret suspend-il le contrat de cette paie ? La regle des imprevus (`imprevus::du_contrat`) : le meme salarie, la
    /// meme date de debut du contrat, le meme numero quand l'un et l'autre en ont un.
    fn du_contrat(&self, p: &Paie) -> R<bool> {
        engagement::imprevus::du_contrat(&self.saisi, &cle_salarie(p), p.engagement.numero.as_ref(), &p.engagement.contrat().debut())
    }
}

/// L'IMPREVU (un arret, bloc 60 ; une autre suspension, bloc 65) SE DECLARE-T-IL DANS LA DSN MENSUELLE DE `mois` ? Celle
/// de chaque mois qu'il croise (`imprevus::croise`) ; et, s'il a fini avant `mois` et n'a ete saisi qu'apres le depart de
/// la derniere DSN mensuelle d'un mois anterieur qui declarait son contrat (aucune ne le portait), la DSN de `mois` quand
/// elle part apres sa saisie, sous son contrat, avec ses dates d'origine.
///
/// Pour l'arret, cahier technique 2026.1, § 2.5.2 (`atelier/reference/norme-dsn/texte/chapitre-2-principes-de-constitution.txt`) :
/// « il est nécessaire de reporter les informations d'un signalement dans la DSN mensuelle consécutive à l'émission du
/// signalement afin que l'évènement signalé soit pris en compte dans le traitement d'un évènement futur » ; § 2.5 : l'arret
/// est reporte dans la DSN mensuelle même si les impacts de l'absence sont portés dans une paie ultérieure.
/// Pour tout evenement, § 1.4.3.3 (`norme-dsn/texte/chapitre-1-la-norme.txt`, l. 327-331) : « Tout évènement connu entre
/// la date de clôture de la paie et la date d'exigibilité de la DSN correspondante ne peut pas être déclaré au sein de la
/// DSN mensuelle qui correspond au versement. L'évènement sera donc déclaré par une DSN ultérieure (DSN M+1, M+n selon la
/// date de connaissance de l'évènement). » ; § 2.1.2.1 (`chapitre-2-principes-de-constitution.txt`, l. 84-87) : « Une
/// correction est un évènement connu après la date de clôture de la paie. Il donne lieu à la déclaration d'une correction
/// dans la DSN suivante. » La date de debut reste la date reelle (65.002 : « la date réelle de début de la suspension »,
/// fiche net-entreprises 3272, `atelier/reference/sources/net-entreprises-base-connaissances/net-entreprises-fiche3272-suspension-contrat-bloc-65-20260610.txt`,
/// l. 21) : le format n'interdit qu'une date posterieure a la periode declaree (`norme-dsn/dsn-cahier-technique-2026.1-formats.txt`,
/// § 4.4.12, l. 8288-8291). Un imprevu dont le contrat n'a rien declare de reel ne se declare que dans les mois qu'il croise.
pub fn a_reporter(imp: &engagement::imprevus::Imprevu, mois: Mois, departs: &engagement::departs::Departs) -> R<bool> {
    use engagement::imprevus::Suspend;
    if engagement::imprevus::croise(imp, &Periode::du_mois(mois))? {
        return Ok(true);
    }
    let origine = socle::annee!("1900").premier_jour();
    if !engagement::imprevus::croise(imp, &Periode::du_au(origine, mois.premier_jour().veille()?)?)? {
        return Ok(false);
    }
    // Un contrat sans numero n'a rien declare.
    Ok(imp.contrat_numero().is_some_and(|numero| saisi_apres_la_derniere_dsn(imp, numero, mois, departs)))
}

/// L'imprevu a-t-il ete saisi apres le depart de la derniere DSN mensuelle d'un mois anterieur a `mois` qui declarait le
/// contrat `numero`, et avant celui de la DSN de `mois` ?
fn saisi_apres_la_derniere_dsn(imp: &engagement::imprevus::Imprevu, numero: &engagement::numeros::NumeroContrat, mois: Mois, departs: &engagement::departs::Departs) -> bool {
    use engagement::imprevus::Suspend;
    // Une date du journal (« 2026-10-15T10:00:00 ») et une date de saisie (« 2026-11-03 11:39 ») a la minute.
    let minute = |t: &str| t.replacen('T', " ", 1).chars().take(16).collect::<String>();
    let saisi = socle::paris::ecrit::saisie::texte(imp.saisi_le());
    let mut avant: Option<String> = None;
    for d in departs.de(imp.salarie(), numero).iter().filter(|d| d.envoi == engagement::departs::Envoi::Dsn) {
        // Le mois que la DSN declarait : celui qui la porte (une correction), sinon le sien.
        let Some(declarante) = d.par.or(d.mois) else { continue };
        let le = minute(&d.le.iso());
        if declarante == mois && le < saisi {
            return false;
        }
        if declarante < mois && avant.as_ref().is_none_or(|a| le > *a) {
            avant = Some(le);
        }
    }
    avant.is_some_and(|a| a < saisi)
}

/// LES SUSPENSIONS (bloc 65) QUE LA DSN DE `mois` REPORTE : celles du magasin des imprevus finies avant `mois` que la
/// regle de tout imprevu y met (`a_reporter`) ; celles qui croisent `mois`, l'engagement du mois les porte deja
/// (`imprevus::suspensions_du_mois`).
pub fn suspensions_reportees(ctx: &Contexte, mois: Mois, departs: &engagement::departs::Departs) -> R<Vec<engagement::imprevus::SuspensionSaisie>> {
    let mut out = Vec::new();
    for imp in engagement::imprevus::tous(&ctx.racine)? {
        if engagement::imprevus::croise(&imp, &Periode::du_mois(mois))? || !a_reporter(&imp, mois, departs)? {
            continue;
        }
        if let engagement::imprevus::Imprevu::Suspension(s) = imp {
            out.push(s);
        }
    }
    Ok(out)
}

/// LES BLOCS 65 DU CONTRAT DE `p` DANS LA DSN MENSUELLE : ceux que son engagement porte (les suspensions qui croisent son
/// mois), et les suspensions reportees (`suspensions_reportees`) de son contrat qu'il ne porte pas deja, dans l'ordre de
/// leur debut.
fn suspensions_declarees(p: &Paie, reportees: &[engagement::imprevus::SuspensionSaisie]) -> R<Vec<engagement::imprevus::Suspension>> {
    let e = &p.engagement;
    let mut siennes = e.suspensions.clone();
    for s in reportees {
        if !engagement::imprevus::du_contrat(s, &cle_salarie(p), e.numero.as_ref(), &e.contrat().debut())? {
            continue;
        }
        engagement::imprevus::verifier_motif_de_suspension(s.motif, &qui_contrat(p))?;
        let bloc = engagement::imprevus::Suspension { motif: s.motif, debut: s.debut, fin: s.fin };
        if !siennes.contains(&bloc) {
            siennes.push(bloc);
        }
    }
    siennes.sort_by_key(|s| s.debut);
    Ok(siennes)
}

/// Ceux des arrets qui suspendent le contrat de cette paie (`Arret::du_contrat`).
fn arrets_du_contrat<'a>(arrets: &[&'a Arret], p: &Paie) -> R<Vec<&'a Arret>> {
    let mut out = Vec::new();
    for a in arrets {
        if a.du_contrat(p)? {
            out.push(*a);
        }
    }
    Ok(out)
}

/// Le bloc « Arret de travail - S21.G00.60 » (`signalement.bloc_60`).
///
/// Ce que chaque nature admet du bloc se lit dans le tableau des usages (cahier technique 2026.1, p. 363-382,
/// `atelier/reference/norme-dsn/texte/tableaux-des-usages.txt`, bloc S21.G00.60) : la subrogation (60.004 a 60.008) est
/// C en 01, O ou C en 04, I en 05 et en 07 ; la date de l'accident (60.012), I en 01 et en 07. `nature` est celle du
/// fichier, jamais une autre.
pub fn bloc_60(f: &mut Fichier, a: &Arret, nature: NatureDeLaDeclaration, banque: Option<&droit::fiche::Banque>) -> R<()> {
    let v = &a.saisi;
    f.add(droit::rubrique!("S21.G00.60.001"), &v.motif);
    // La veille du debut prescrit, ou ce jour s'il a ete travaille (S21.G00.60.002, `imprevus::dernier_jour_declare`).
    f.add(droit::rubrique!("S21.G00.60.002"), engagement::imprevus::dernier_jour_declare(v)?.jjmmaaaa());
    f.add(droit::rubrique!("S21.G00.60.003"), v.fin_previsionnelle.jjmmaaaa());
    let subrogation = if usage_admet(f, droit::rubrique!("S21.G00.60.004"), nature)? { v.subrogation } else { None };
    if let Some(subrogation) = subrogation {
        f.add(droit::rubrique!("S21.G00.60.004"), subrogation);
        if crate::signalement::avec_subrogation(a)? {
            let Some((iban, bic)) = banque.and_then(|b| b.iban.remplie().zip(b.bic.remplie())) else {
                return Err(socle::refus!("Subrogation demandée : l'IBAN et le BIC de la compagnie manquent. Saisissez-les dans la fiche Employeur, pas dans l'arrêt.").selon(&droit::avis::textes()?.compte_de_la_subrogation));
            };
            let sub = v.periode_de_subrogation.ok_or_else(|| socle::fichiers::absent("periode_de_subrogation"))?;
            f.add(droit::rubrique!("S21.G00.60.005"), sub.debut().jjmmaaaa());
            f.add(droit::rubrique!("S21.G00.60.006"), sub.fin().jjmmaaaa());
            f.add(droit::rubrique!("S21.G00.60.007"), iban);
            f.add(droit::rubrique!("S21.G00.60.008"), bic);
        }
    }
    if let Some(reprise) = v.reprise {
        f.add(droit::rubrique!("S21.G00.60.010"), reprise.jjmmaaaa());
        if let Some(motif) = v.reprise_motif {
            f.add(droit::rubrique!("S21.G00.60.011"), motif);
        }
    }
    if usage_admet(f, droit::rubrique!("S21.G00.60.012"), nature)? {
        if let Some(accident) = v.date_accident {
            f.add(droit::rubrique!("S21.G00.60.012"), accident.jjmmaaaa());
        }
    }
    Ok(())
}

/// Une correction d'un mois depose : ce qui a ete declare, et la paie corrigee.
///
/// `declare` est le dernier etat DECLARE du contrat, ecrit depuis la paie que la DSN a declaree (`versement_declare::de_la_paie`) : les blocs negatifs
/// (50.002, 50.004, 51, 53, 54, 58, 78, 79, 81) l'annulent tel qu'il est parti, et l'agrege (bordereau Urssaf du mois
/// d'origine, versements 20) en retranche ce que ses lignes 78 et 81 recomposent (`assiette_declaree`,
/// `cumuler_le_declare`) ; le bloc 55 se lit dans les blocs negatifs ecrits (`composants_de_versement`). `avant` est
/// la paie d'avant refaite par le moteur du jour : elle ne donne plus que le contrat (ses bornes, sa nature, son statut,
/// sa pile de bareme), aucun montant.
pub struct Regularisation {
    pub mois: Mois,
    pub avant: Paie,
    pub declare: crate::versement_declare::VersementDeclare,
    pub apres: Paie,
    /// Le net a payer avant impot deja verse au salarie pour ce contrat, lu dans la derniere paie declaree
    /// (`produire_regularisations::versement_declare_de`) : ce qui dit si la correction verse ou reprend quelque chose,
    /// et a quel montant net social correspondait ce qui a ete paye (`blocs_58_de_la_correction`).
    pub net_deja_verse: Montant,
    /// Le jour ou la correction a ete ecrite (`decidee_le`) : la date de la modification (S21.G00.41.001) quand elle
    /// change la date de debut du contrat (`changements_contrat::ancienne_date_de_debut`). `None` : inconnu.
    pub decidee_le: Option<Jour>,
}

impl Regularisation {
    /// UN CONTRAT AJOUTE apres la limite : aucune DSN ne l'a declare pour ce mois.
    fn ajoute(&self) -> bool {
        self.declare.lignes.is_empty() && self.declare.declaree.is_none()
    }
}

/// Les parametres de `generer`, avec leurs defauts.
pub struct Options {
    pub date_constitution: Option<Jour>,
    pub fraction: Fraction,
    pub type_declaration: TypeDeLaDeclaration,
    pub mode: Mode,
    pub ordre: NumeroDOrdre,
    pub remplace: Option<IdentifiantDeDeclaration>,
    pub etablissement: Option<Nic>,
    /// Sur un annule et remplace (type 03 ou 05) : la declaration remplacee portait-elle un versement DGFiP
    /// (S21.G00.20.002 = DGFIP_PAS) ? `None` : on ne sait pas, et la DSN refuse s'il n'y a rien a reverser ce mois-ci.
    pub remplacee_versait_pas: Option<bool>,
}

impl Options {
    /// Une premiere DSN mensuelle normale (fraction 11), en reel, constituee le jour de son depot.
    pub fn normale() -> Options {
        Options {
            date_constitution: None,
            fraction: Fraction::NON_FRACTIONNEE,
            type_declaration: TypeDeLaDeclaration::Normale,
            mode: Mode::Reel,
            ordre: NumeroDOrdre::PREMIER,
            remplace: None,
            etablissement: None,
            remplacee_versait_pas: None,
        }
    }
}

// ------------------------------------------------------- les cotisations

/// Une cotisation d'un versement (`dsn.cotisations`).
#[derive(Clone, Debug)]
pub struct Cotisation {
    pub bloc78: BaseAssujettie,
    pub base78: Montant,
    /// Le code de cotisation (81.001) ; `None` : une base du bloc 78 sans cotisation (`cotisations_dsn` du bareme), qui
    /// ne porte pas de montant.
    pub code81: Option<CodeCotisation81>,
    pub org: Option<OrganismeDeLaDsn>,
    /// L'adhesion sous laquelle se declare sa base 31 : celle que le bareme nomme, ou celle d'une contribution du mois.
    /// Sa base cite (S21.G00.78.005) l'affiliation que le bloc 70 du contrat a ecrite pour elle dans la declaration
    /// (`affiliation_citee`).
    pub adhesion: Option<AdhesionDeLaCotisation>,
    pub cle_total: Option<CleDeTotalisation>,
    pub code_insee: Option<droit::fiche::CodeInsee>,
    pub base81: Option<Montant>,
    /// Le taux de la ligne (81.007), tel que le bareme ou le bulletin l'ecrit.
    pub taux: Option<Taux>,
    pub montant: Option<Montant>,
    /// Les composants d'une base 31 (S21.G00.79.001, et chaque montant 79.004), un par assiette de la cotisation
    /// (`composants_79`) : le type que le bareme donne a chacune de ses lignes, sur la base que la ligne a retenue ; pour
    /// une cotisation a son taux, le sien (`CotisationDsn::composant_79`) sur sa base. Vide hors d'une base 31.
    pub composants79: Vec<(TypeDeComposant, Montant)>,
    /// La part patronale de la CET (`parts_patronales_agirc_arrco`) : son code se lit dans la version de la norme du
    /// fichier (`Norme::cotisation_cet_patronale`), pas dans `code81`.
    pub cet: bool,
}

/// UNE CONTRIBUTION DECLAREE SOUS UNE ADHESION AUDIENS ce mois-la (la CASC-SVP, une contribution de branche :
/// `contributions_dsn`) : sa reference d'adhesion, son libelle, les lignes du bulletin qu'elle somme, et sa place
/// d'affiliation (`placer`), d'ou se fait l'identifiant de son bloc 70 (que sa base 31 cite), pour chaque section des organismes
/// qui l'a, par population (la section d'une nature de contrat, `Nature::section_des_organismes`).
#[derive(Clone, Debug)]
pub struct ContributionDuMois {
    pub reference: ReferenceDAdhesion,
    /// La cle de son adhesion (`Adhesion::cle`), que porte sa cotisation (`AdhesionDeLaCotisation::Contrat`).
    pub cle: droit::organismes::CleDeContrat,
    pub libelle: droit::organismes::ReferenceDeContrat,
    pub lignes: Vec<IdDeCotisation>,
    pub natures: std::collections::BTreeMap<droit::natures::Paie, PlaceDAffiliation>,
}

/// LA PLACE D'UNE AFFILIATION parmi les adhesions du contrat : l'affectation que la pile de bareme de sa paie donne a
/// l'adhesion, ou celle comptee a une contribution du mois (`place_de_la_reference`), d'ou la DSN tire l'identifiant
/// technique de l'affiliation (S21.G00.70.012, que cite 78.005 : `identifiant_d_affiliation`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlaceDAffiliation(usize);

impl PlaceDAffiliation {
    /// La place qui suit `adhesions` adhesions.
    fn apres(adhesions: usize) -> PlaceDAffiliation {
        PlaceDAffiliation(adhesions)
    }
}

/// LE RANG D'UN CONTRAT sous l'individu dans une DSN : l'ordre de ses blocs 40, les contrats payes ce mois, puis ceux
/// qu'une regularisation ajoute (`generer`), d'ou se numerotent ses affiliations (70.012, 78.005 :
/// `identifiant_d_affiliation`). Ce n'est pas le numero de versement (`NumeroDeVersement`) : une regularisation d'un
/// contrat paye ce mois garde le rang de ce contrat. Il ne se fait que par le premier et le suivant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RangDuContrat(usize);

impl RangDuContrat {
    /// Le premier contrat sous l'individu ; le seul, dans un fichier qui n'en porte qu'un.
    pub const PREMIER: RangDuContrat = RangDuContrat(0);

    /// Le contrat qui suit.
    fn suivant(self) -> RangDuContrat {
        RangDuContrat(self.0 + 1)
    }
}

/// Le premier identifiant technique d'une affiliation que le moteur ecrit (« 202 »).
const PREMIER_IDENTIFIANT: usize = 202;

/// L'IDENTIFIANT DE L'AFFILIATION a la place `place` du contrat de rang `rang` sous l'individu (S21.G00.70.012, que cite
/// 78.005) : « 202 » et suivants, chaque contrat se reservant `places` identifiants (`places_par_contrat`), dans l'ordre
/// de ses rangs. Le seul endroit ou il se compose. Une place au-dela des `places` serait celle du contrat suivant : un
/// defaut du logiciel.
fn identifiant_d_affiliation(rang: RangDuContrat, place: PlaceDAffiliation, places: usize) -> R<IdentifiantDAffiliation> {
    if place.0 >= places {
        return Err(socle::echec::erreur(
            socle::echec::Classe::DefautDuLogiciel,
            format!(
                socle::du_logiciel!("L'affiliation à la place {} d'un contrat qui se réserve {} identifiants (S21.G00.70.012) prendrait celui du contrat suivant."),
                place.0 + 1,
                places
            ),
        ));
    }
    IdentifiantDAffiliation::lire(&(PREMIER_IDENTIFIANT + places * rang.0 + place.0).to_string())
}

/// Pourquoi un identifiant d'affiliation ne dit pas de place (`place_de`).
enum PlaceIllisible {
    /// Il n'ecrit pas un nombre.
    PasUnNombre,
    /// Il est avant le premier identifiant (`PREMIER_IDENTIFIANT`) : le moteur n'en fait pas.
    AvantLaPremiere,
}

impl PlaceIllisible {
    /// La faute, dite pour l'affectation `a` (`qui` : le contrat ; `de` : ce qu'elle affecte, « d'une base 31 ») : un
    /// nombre avant 202 est une faute du logiciel (le moteur fait les identifiants a partir de 202,
    /// `identifiant_d_affiliation`) ; un texte qui n'est pas un nombre ne se lit pas.
    fn faute(self, a: &IdentifiantDAffiliation, qui: &str, de: &str) -> socle::echec::Echec {
        match self {
            PlaceIllisible::AvantLaPremiere => socle::echec::erreur(
                socle::echec::Classe::DefautDuLogiciel,
                format!(socle::du_logiciel!("{} : l'affectation {}{} est avant la première place (202)."), qui, a, de),
            ),
            PlaceIllisible::PasUnNombre => refus!("{} : l'affectation {}{} ne se lit pas.", qui, socle::fichiers::repr(a.as_str().trim()), de),
        }
    }
}

/// La place qu'ecrit un identifiant d'affiliation du contrat de rang 1 (celui que le bareme nomme, `202`, `203` :
/// `CleDeCotisationDsn::affectation`) ; l'appelant refuse ce qui ne se lit pas.
fn place_de(a: &IdentifiantDAffiliation) -> Result<PlaceDAffiliation, PlaceIllisible> {
    let n = a.as_str().trim().parse::<usize>().map_err(|_| PlaceIllisible::PasUnNombre)?;
    n.checked_sub(PREMIER_IDENTIFIANT).map(PlaceDAffiliation).ok_or(PlaceIllisible::AvantLaPremiere)
}

/// Les assiettes que le calcul a ecrites dans la paie, telles quelles : rien ne se recalcule.
pub fn bases(p: &Paie) -> R<HashMap<Assiette, Montant>> {
    let b = &p.bases;
    let mut out = HashMap::new();
    // Une base en euros ; une base en heures n'est pas un montant que la DSN declare.
    let lue = |a: Assiette| -> R<Montant> { b.get(&a).and_then(|x| x.montant()).ok_or_else(|| socle::echec::paie_illisible(a.nom())) };
    out.insert(Assiette::Brut, p.base_des_cotisations()?);
    out.insert(Assiette::BrutCs, lue(Assiette::BrutCs)?);
    out.insert(Assiette::Csg, p.base_csg);
    out.insert(Assiette::BrutX115, lue(Assiette::BrutX115)?);
    out.insert(Assiette::BrutX110, lue(Assiette::BrutX110)?);
    out.insert(Assiette::Zero, Montant::ZERO);
    // La tranche 1 journaliere d'un intermittent (`calcul::calculer`, 7.6).
    if !p.engagement.nat()?.mensuelle() {
        out.insert(Assiette::T1Journaliere, lue(Assiette::T1Journaliere)?);
    }
    // Les assiettes plafonnees d'un intermittent (`calcul::calculer`, 7.6) : les bases 02 et 07 portent ce que le
    // bulletin a calcule, sur le meme plafond (point 22). L'assiette du forfait social, quand la paie le doit (7.6).
    out.insert(Assiette::CsgRemplacement, csg_du_remplacement(p)?);
    out.insert(Assiette::ContributionDeRupture, base_de_la_paie(p, Assiette::ContributionDeRupture)?.into_iter().sum());
    for a in [
        Assiette::T1Mensuelle, Assiette::T2Mensuelle, Assiette::ApecMensuelle, Assiette::CetMensuelle, Assiette::PssPeriode,
        Assiette::T2Conventionnelle, Assiette::BrutPlafonne, Assiette::BrutX115Plafonne, Assiette::BrutChomage,
        Assiette::T1MensuelleX115, Assiette::T1Annuelle, Assiette::T2Annuelle, Assiette::CetAnnuelle, Assiette::ForfaitSocial,
    ] {
        if b.contains_key(&a) {
            out.insert(a, lue(a)?);
        }
    }
    // Les assiettes abattues d'une paie sous deduction forfaitaire specifique (`calcul::calculer`, 7.5 bis), que
    // `cle_abattue` fait lire aux bases de securite sociale et d'Agirc-Arrco.
    if p.deduction_forfaitaire.is_some() {
        for a in [Assiette::BrutDfs, Assiette::BrutX115Dfs, Assiette::BrutX110Dfs, Assiette::BrutPlafonneDfs, Assiette::BrutX115PlafonneDfs] {
            if b.contains_key(&a) {
                out.insert(a, lue(a)?);
            }
        }
    }
    Ok(out)
}

fn base(bases: &HashMap<Assiette, Montant>, a: Assiette) -> R<Montant> {
    bases.get(&a).copied().ok_or_else(|| socle::fichiers::absent(a.nom()))
}

/// La cle de `bases` que lit une base 78 de code `bloc78`, ou une cotisation qu'elle porte, pour cette paie : sous
/// deduction forfaitaire specifique et sous une base qu'elle abat (`BaseAssujettie::abattue_par_la_dfs`), la forme
/// abattue que le bulletin a calculee (`brut_dfs`...). Une cle sans forme abattue refuse : la DSN ne se fait pas sur une
/// assiette que le bulletin n'a pas.
pub fn cle_abattue(p: &Paie, bloc78: BaseAssujettie, a: Assiette) -> R<Assiette> {
    if p.deduction_forfaitaire.is_none() || !bloc78.abattue_par_la_dfs() || a == Assiette::Zero {
        return Ok(a);
    }
    if let Some(abattue) = a.abattue().filter(|ab| p.bases.contains_key(ab)) {
        return Ok(abattue);
    }
    Err(socle::echec::cle(socle::mots!(
        "{} : la déduction forfaitaire spécifique abat la base {}, mais le calcul n'a pas sa forme abattue \
(aucun texte déposé ne la dit). Rien n'est écrit.",
        qui_contrat(p),
        bloc78
    ), a.nom()))
}

/// Le brut que la paie declare en 51 de type 001 : sous deduction forfaitaire specifique, le brut abattu. Guide Urssaf
/// « Comment declarer et regulariser les cotisations Urssaf en DSN » du 04/06/2026, p. 36
/// (`atelier/reference/sources/editeur-dsn/guide-urssaf-regularisation.txt`, l. 1440-1459) : les revenus bruts du montant
/// net social se recomposent par « 51 de type 001 + 54 de type 10 - 54 de type 35 » ; le BOSS (montant net social, Q 26,
/// `atelier/reference/sources/montant-net-social/`, l. 387-393) veut le brut entier, « independamment des abattements » :
/// le 51 de type 001 est donc le brut moins la deduction que porte le 54 de type 10 (`autre_revenu`). La gratification
/// d'un stagiaire dans la franchise, que le montant net social compte et qui ne cotise pas, y est : « du montant de la
/// rémunération brute versée au stagiaire à titre de gratification de stage, sans déduction de la franchise » (fiche
/// net-entreprises 1332, `atelier/reference/sources/apprentissage-et-stages/`).
pub fn brut_du_51(p: &Paie) -> R<Montant> {
    Ok(match (&p.deduction_forfaitaire, base_de_la_paie(p, Assiette::BrutDfs)?) {
        // Le brut abattu porte la prevoyance reintegree (`calcul::Contenu::prevoyance_reintegree`), qui n'est pas versee :
        // elle se declare en composant de la base 03, pas en revenu.
        (Some(_), Some(abattu)) => abattu - p.prevoyance_reintegree,
        _ => p.brut + p.gratification_exoneree().into_iter().sum::<Montant>(),
    })
}

/// L'assiette `a` que le calcul a ecrite dans la paie (`Paie::bases`), en euros, `None` s'il ne l'a pas ecrite ; une
/// base en heures se refuse en nommant son assiette (`BaseDeCotisation::en_euros`).
fn base_de_la_paie(p: &Paie, a: Assiette) -> R<Option<Montant>> {
    p.bases.get(&a).map(|b| b.en_euros(a)).transpose()
}

/// L'indemnite d'activite partielle abattue de la paie, zero sans elle (`calcul::remplacement`).
fn csg_du_remplacement(p: &Paie) -> R<Montant> {
    Ok(base_de_la_paie(p, Assiette::CsgRemplacement)?.into_iter().sum())
}

fn somme_lignes(p: &Paie, ids: &[IdDeCotisation], patronale_seule: bool) -> Montant {
    p.lignes
        .iter()
        .filter(|l| ids.iter().any(|id| l.est(id)))
        .fold(Montant::ZERO, |s, l| s + if patronale_seule { l.montant_pat } else { l.montant_pat + l.montant_sal })
}

/// LE BAREME QUE LA DSN LIT POUR UN MOIS ET UN ETABLISSEMENT (`bar_du`), et la pile de chaque paie qu'il a deja empilee : elle lit
/// la pile d'une paie a chaque bloc qui la declare (versement, bases, cotisations, bordereau), et elle ne depend que de
/// ce bareme et de la paie (`bareme_de`).
pub struct BaremeDuMois {
    bar: Pile,
    /// Les contributions de branche du mois, posees par la DSN (`contributions_dsn`).
    pub contributions_du_mois: Vec<ContributionDuMois>,
    /// La compagnie telle que ce bareme la lit (`Contexte::entreprise_lue`, au meme jour).
    pub entreprise: EntrepriseLue,
    /// La compagnie est exoneree de la taxe d'apprentissage ce mois-la (`engagement::taxe_apprentissage`) : ni cotisation
    /// 130, ni CTP 992 ou 993, et le code 074 de l'etablissement.
    taxe_apprentissage_exoneree: bool,
    /// La paie qu'on lit est deja declaree (`versement_ecrit`) : ses taux se lisent sur ses lignes (`taux_declare`).
    deja_declaree: bool,
    piles: std::sync::Mutex<HashMap<String, std::sync::Arc<Pile>>>,
}

impl BaremeDuMois {
    pub fn nouveau(bar: Pile, entreprise: EntrepriseLue) -> BaremeDuMois {
        BaremeDuMois { bar, contributions_du_mois: Vec::new(), entreprise, taxe_apprentissage_exoneree: false, deja_declaree: false, piles: Default::default() }
    }
}

impl std::ops::Deref for BaremeDuMois {
    type Target = Pile;
    fn deref(&self) -> &Pile {
        &self.bar
    }
}

/// Ce que la pile declare de la reduction generale, `None` : le salarie n'y a pas droit.
fn reduction_dsn(pile: &Pile) -> Option<&droit::forme_bareme::CodesDeLaReductionEnDsn> {
    pile.declaration_de_la_reduction.as_ref()
}

/// Ce que les lignes 81 que le moteur compose a l'Urssaf ou a France Travail declarent, tel qu'un refus les nomme.
const PART_URSSAF: &str = "la part Urssaf de la réduction générale";
const PART_CHOMAGE: &str = "la part chômage de la réduction générale";
const HEURES_EN_PLUS: &str = "la réduction et la déduction des heures en plus (114, 021), à l'Urssaf";

/// L'ORGANISME DE LA PREMIERE COTISATION `code` DE LA PILE, chez qui `pour` (une ligne 81 que le moteur compose) se
/// declare. S21.G00.81.002, « Urssaf : SIRET de l'Urssaf », « France Travail : SIRET de France Travail (uniquement pour
/// les employeurs [...] d'artistes du spectacle [...]) » (`atelier/reference/norme-dsn/texte/bloc-S21.G00.81.txt`
/// l. 367-389) : une ligne recouvree par l'un ou l'autre le nomme. Sans lui, refus : la ligne s'ecrirait sans organisme.
fn org_de(pile: &Pile, code: CodeCotisation81, pour: &str) -> R<OrganismeDeLaDsn> {
    pile.cotisations_dsn.iter().find(|c| c.code81 == Some(code)).and_then(|c| c.org.clone()).ok_or_else(|| {
        socle::echec::a_la_cle(
            socle::du_logiciel!("Le barème de l'année ne nomme pas l'organisme d'une cotisation que la DSN déclare."),
            "cotisations_dsn.org",
            format!(
                "barème {} : aucune cotisation {} (cotisations_dsn) ne nomme son organisme (S21.G00.81.002), chez qui se déclare {}. Rien n'est écrit.",
                pile.annee, code, pour
            ),
        )
    })
}

/// La pile de bareme de cette paie, sur le bareme du mois choisi.
fn bareme_de(p: &Paie, bar: &BaremeDuMois) -> R<std::sync::Arc<Pile>> {
    bareme_du_contrat(&p.engagement, &p.salarie, bar, droit::cpf_cdd::OuSeDitLeMotif::SurLaCarte)
}

/// La pile de bareme du contrat `e` de `salarie` (une paie calculee ou importee), sur le bareme du mois choisi. `ou` :
/// ou se dit le motif d'un CDD qui manque (sur la carte d'ici, ou dans la reprise d'un contrat importe).
fn bareme_du_contrat(e: &engagement::Engagement, salarie: &droit::fiche::SalarieDuContrat, bar: &BaremeDuMois, ou: droit::cpf_cdd::OuSeDitLeMotif) -> R<std::sync::Arc<Pile>> {
    let nat = e.nat()?;
    let fin = e.periode_payee()?.fin();
    let cpf_cdd = droit::cpf_cdd::ouvre_cpf_cdd(e.nature, e.motif_recours, &engagement::numeros::le_contrat(e.numero.as_ref(), &e.salarie), ou)?;
    let caisse = droit::caisse_conges::affilie(&nat, salarie, &e.contrat())?;
    let majoration = droit::majoration_chomage::due(&nat, e.motif_recours, &e.contrat())?;
    let apprenti = e.en_apprentissage()?;
    // Les dates d'un contrat au mois : sa dispense de sante se juge sur elles.
    let dates = nat.mensuelle().then(|| e.contrat());
    let cle = format!("{}|{:?}|{}|{:?}|{}|{}|{}|{}|{}", fin.iso(), dates, nat.cle, salarie, nat.mensuelle(), caisse, cpf_cdd, majoration, apprenti);
    if let Some(pile) = socle::memoire::tenu(&bar.piles).get(&cle) {
        return Ok(pile.clone());
    }
    let pile = std::sync::Arc::new(bareme_applique(bar, &bar.entreprise, salarie, &nat, &e.contrat(), &fin, caisse, cpf_cdd, majoration, apprenti)?);
    socle::memoire::tenu(&bar.piles).insert(cle, pile.clone());
    Ok(pile)
}

/// LA BASE `bloc78` DE LA PAIE `p` (S21.G00.78.004 sous ce code), telle que la paie la porte : la base du calcul que le
/// bareme de cette paie declare sous ce code (`cotisations_dsn`, `base78` ; abattue sous deduction forfaitaire
/// specifique : `cle_abattue`), lue dans ses bases (`Paie::bases`), rien de recalcule (une paie importee :
/// `base_declaree_importee`). Zero quand le bareme ne declare rien sous ce code.
pub fn base_declaree(p: &Paie, bar: &BaremeDuMois, bloc78: BaseAssujettie) -> R<Montant> {
    let bar = bareme_de(p, bar)?;
    let Some(cle) = bar.cotisations_dsn.iter().filter(|c| c.bloc78 == bloc78).map(|c| c.base78).find(|k| *k != Assiette::Zero) else {
        return Ok(Montant::ZERO);
    };
    Ok(match cle_abattue(p, bloc78, cle)? {
        Assiette::Brut => p.base_des_cotisations()?,
        Assiette::Csg => p.base_csg + csg_du_remplacement(p)?,
        // Une base en euros ; une base en heures n'est pas un montant que la DSN declare, et se refuse en nommant son assiette.
        k => match p.bases.get(&k) {
            Some(b) => b.en_euros(k)?,
            None => return Err(socle::echec::paie_illisible(k.nom())),
        },
    })
}

/// LA BASE `bloc78` D'UNE PAIE IMPORTEE, telle que ses pieces la disent, sous la cle que le bareme de son contrat declare
/// sous ce code (comme `base_declaree`) ; `None` : les pieces ne la disent pas. Zero quand le bareme ne declare rien sous
/// ce code. Une paie importee n'a pas de deduction forfaitaire specifique : rien ne s'y abat.
pub fn base_declaree_importee(p: &engagement::importe::PaieImportee, bar: &BaremeDuMois, bloc78: BaseAssujettie) -> R<Option<Montant>> {
    let bar = bareme_du_contrat(&p.engagement, &p.salarie, bar, droit::cpf_cdd::OuSeDitLeMotif::DansLaReprise)?;
    let Some(cle) = bar.cotisations_dsn.iter().filter(|c| c.bloc78 == bloc78).map(|c| c.base78).find(|k| *k != Assiette::Zero) else {
        return Ok(Some(Montant::ZERO));
    };
    Ok(match cle {
        Assiette::Brut => p.brut,
        k => p.bases.get(&k).map(|b| b.en_euros(k)).transpose()?,
    })
}

/// La ligne de la paie `p` que la cotisation `c` declare.
fn sa_ligne<'a>(p: &'a Paie, c: &CotisationDsn) -> Option<&'a engagement::calcul::LigneCotisation> {
    c.paie_la_ligne.as_ref().and_then(|id| p.lignes.iter().find(|l| l.est(id)))
}

/// UN VERSEMENT DE MOBILITE QUE LA PAIE `p` N'A PAS CALCULE (l'effectif n'etait pas connu) ne se declare ni au contrat, ni au
/// bordereau, meme si le bareme du jour de la DSN en porte un : la DSN declare ce que la paie a calcule, et sa correction
/// n'annule que lui.
fn mobilite_non_calculee(p: &Paie, c: &CotisationDsn) -> bool {
    c.bloc78 == BaseAssujettie::VersementMobilite && sa_ligne(p, c).is_none()
}

/// LE TAUX AUQUEL LA PAIE DECLAREE `p` A DECLARE LA COTISATION `c`, quand il a pu changer depuis : l'accident du travail (la
/// notification, l'arrondi d'un artiste) et le versement mobilite se lisent sur ses lignes, comme la ligne 23 qui les annule
/// (`taux_at_declare`) ; les autres sont ceux du bareme du mois, comme ceux d'une paie sans cette ligne.
fn taux_declare(p: &Paie, c: &droit::forme_bareme::CotisationDsn) -> Option<droit::forme_bareme::TauxDeCotisation> {
    let ecrit = if c.code81 == Some(CodeCotisation81::AccidentDuTravail) {
        p.taux_atmp().map(au_centieme)
    } else if c.bloc78 == BaseAssujettie::VersementMobilite {
        sa_ligne(p, c).and_then(|l| l.taux_pat).map(au_centieme)
    } else {
        None
    };
    ecrit.map(|t| droit::forme_bareme::TauxDeCotisation::de(t, None)).or_else(|| c.taux.clone())
}

/// Le taux qu'une paie applique, tel que la DSN l'a declare : a deux decimales. Une paie d'artiste d'avant la decision D93
/// en porte trois, que la DSN arrondissait au pair.
fn au_centieme(applique: Taux) -> Taux {
    applique.a_decimales(2)
}

/// LA PAIE A-T-ELLE PAYE LE COMPLEMENT que `c` declare ? Le calcul l'a decide une fois, sur la remuneration et les heures
/// comparees a son seuil de SMIC (`calcul::cotisations`) : la ligne du bulletin porte alors plus que son taux reduit. La ligne
/// d'un rappel qui fait passer le seuil ne porte aucun taux, sa paie n'ayant pas le meme avec et sans lui
/// (`rappel::lignes_en_difference`) : le complement y est. Une paie sans cette ligne (un contrat annule) n'a rien paye. Une
/// cotisation sans seuil est toujours due.
fn complement_paye(p: &Paie, bar: &Pile, c: &CotisationDsn) -> R<bool> {
    let Some(seuil) = c.seuil_smic else { return Ok(true) };
    let manque = || socle::echec::livree(&droit::contexte::BAREME, "rubriques_bulletin.complement");
    let rubrique = bar.rubriques_bulletin.iter().find(|r| r.complement.as_ref().is_some_and(|k| k.seuil_smic == Some(seuil))).ok_or_else(manque)?;
    let reduit = rubrique.taux_pat.as_ref().ok_or_else(manque)?.taux();
    Ok(p.lignes.iter().find(|l| l.est(&rubrique.id)).is_some_and(|l| l.taux_pat.is_none_or(|t| t > reduit)))
}

/// Les cotisations d'un versement, dans l'ordre du bareme.
pub fn cotisations(p: &Paie, bar: &BaremeDuMois) -> R<Vec<Cotisation>> {
    let contribs = bar.contributions_du_mois.clone();
    let sans_la_taxe = bar.taxe_apprentissage_exoneree;
    let deja_declaree = bar.deja_declaree;
    let exclus = roles_non_affilies(p, &bar.entreprise.fiche)?;
    let onze_au_debut = bar.entreprise.effectifs.doit_la_taxe_d_un_apprenti(p.engagement.contrat().debut().annee())?;
    let bar = bareme_de(p, bar)?;
    let bases = bases(p)?;
    let mut out: Vec<Cotisation> = Vec::new();
    // La part patronale de la CET des 131 de la paie (sa base, son montant, son taux : `parts_patronales_agirc_arrco`), et
    // le 131 de l'assiette deplafonnee sous lequel elle se declare, une fois.
    let mut cet: (Montant, Montant, Option<Taux>) = (Montant::ZERO, Montant::ZERO, None);
    let mut sous_le_deplafonne: Option<Cotisation> = None;
    // Le 131 de la tranche 1 (celui qui fait la somme de `retraite_t1`), sous la base duquel se declare le 142.
    let mut de_la_tranche_1: Option<Cotisation> = None;
    let exonere = exonere_de_l_apprenti(p)?;
    let du_remplacement = csg_du_remplacement(p)?;
    for c in &bar.cotisations_dsn {
        // « En cas d'exonération de la part principale de la taxe d'apprentissage, les cotisations en valeur 130 du bloc 81 ne
        // doivent pas être renseignées » (guide Urssaf du 12/03/2026, l. 1693).
        if sans_la_taxe && c.code81 == Some(CodeCotisation81::TaxeDApprentissage) {
            continue;
        }
        if !complement_paye(p, &bar, c)? {
            continue;
        }
        if mobilite_non_calculee(p, c) {
            continue;
        }
        // Le forfait social se declare (base 05, cotisation 071) si et seulement si la paie en porte l'assiette : le calcul
        // l'a decide une fois (`calcul::calculer`, 7.6 et 7.7 : la compagnie le doit, et il n'est pas nul). La pile de tout
        // contrat porte sa cotisation (`bareme::bareme_forfait_social`) : ni l'effectif du jour de la DSN, ni une paie
        // validee par un moteur qui ne le calculait pas ne changent ce que la paie a calcule.
        if c.base78 == Assiette::ForfaitSocial && !bases.contains_key(&Assiette::ForfaitSocial) {
            continue;
        }
        let bloc78 = c.bloc78;
        let abattue = |a: Assiette| -> R<Montant> { base(&bases, cle_abattue(p, bloc78, a)?) };
        let mut l = Cotisation {
            bloc78,
            // La base de la CSG porte le salaire et l'indemnite d'activite partielle, chacun sous ses cotisations.
            base78: if c.base78 == Assiette::Csg { abattue(c.base78)? + du_remplacement } else { abattue(c.base78)? },
            code81: c.code81,
            org: c.org.clone(),
            adhesion: c.adhesion.clone(),
            cle_total: c.cle_total,
            code_insee: c.code_insee.clone(),
            base81: None,
            taux: None,
            montant: None,
            composants79: Vec::new(),
            cet: false,
        };
        // Les lignes du bulletin d'un 131 (`lignes_du_131`). Un 131 dont aucune n'est au bulletin ne se declare pas : la
        // tranche 2 et la CET qui ne sont pas dues (`calcul::calculer` ne les imprime pas), la tranche 1 de l'annee d'un
        // intermittent deja passee au-dela du plafond annuel. La fiche net-entreprises 2556 (cas n° 4, l. 975-1137 :
        // un salarie paye sous le plafond n'a de 131 que sous l'assiette plafonnee, son assiette deplafonnee ne porte
        // que l'Apec) ; sa base 78 se declare, elle.
        let unifie = c.code81 == Some(AGIRC_ARRCO_UNIFIE);
        let du_131 = if unifie { lignes_du_131(c)? } else { Vec::new() };
        let au_bulletin = !unifie || du_131.iter().any(|id| p.lignes.iter().any(|x| x.est(id)));
        // Les composants ne se comptent que pour une base 31 que le salarie a ce mois-la : celle d'une affiliation qu'il
        // n'a pas ne se declare pas (plus bas, `rattachements`).
        let ses_composants = bloc78 == BaseAssujettie::PrevoyanceSanteRetraite && !matches!(&c.adhesion, Some(AdhesionDeLaCotisation::Role(r)) if exclus.contains(r));
        if let Some(lignes) = c.lignes.as_ref().filter(|l| !l.is_empty() && au_bulletin) {
            // « 59,56 = 95,67 – 36,11 » : le 131 d'un apprenti est net de l'exoneration de sa part salariale (Agirc-Arrco,
            // exonerations, 2e exemple).
            let exonerees = match (unifie, exonere.est_nul()) {
                (true, false) => engagement::apprentissage::parts_exonerees(&p.lignes, exonere)?
                    .into_iter()
                    .filter(|(x, _)| lignes.contains(x))
                    .map(|(_, m)| m)
                    .sum(),
                _ => Montant::ZERO,
            };
            l.montant = Some(somme_lignes(p, lignes, false) - exonerees);
            if ses_composants {
                let cotisation = match (&c.adhesion, c.code81) {
                    (Some(a), _) => format!("la cotisation de l'adhésion {}", a),
                    (None, Some(code)) => format!("la cotisation {}", code),
                    (None, None) => "une base de prévoyance".to_string(),
                };
                l.composants79 = composants_79(p, &bar, lignes, &cotisation)?;
            }
        } else if let Some(taux) = if deja_declaree { taux_declare(p, c) } else { c.taux.clone() }.filter(|_| au_bulletin) {
            let b = abattue(c.base.ok_or_else(|| socle::fichiers::absent("base"))?)?;
            l.base81 = Some(b);
            if ses_composants {
                let composant = c.composant_79.as_ref().ok_or_else(|| socle::echec::livree(&droit::contexte::BAREME, "cotisations_dsn.composant_79"))?;
                l.composants79 = vec![(composant.genre, b)];
            }
            l.taux = Some(taux.taux());
            l.montant = Some(taux.montant(b));
        }
        // Une cotisation qui porte un montant se declare sous son code (81.001) : le bareme le dit.
        if l.montant.is_some() && l.code81.is_none() {
            return Err(socle::echec::livree(&droit::contexte::BAREME, "cotisations_dsn.code81"));
        }
        out.push(l);
        if unifie {
            let l131 = out[out.len() - 1].clone();
            if l131.bloc78.deplafonnee_agirc_arrco() {
                sous_le_deplafonne = Some(l131.clone());
            }
            if du_131.contains(&droit::forme_bareme::RETRAITE_T1) {
                de_la_tranche_1 = Some(l131.clone());
            }
            if au_bulletin {
                out.extend(parts_patronales_agirc_arrco(p, &bar, &du_131, &l131, &mut cet)?);
            }
        }
    }
    // LA CONTRIBUTION SUR L'INDEMNITE DE RUPTURE (093), sous la base 03, si et seulement si la paie en porte l'assiette ; a
    // l'Urssaf, comme la maladie sous la meme base.
    if let Some(assiette) = base_de_la_paie(p, Assiette::ContributionDeRupture)? {
        let regle = &bar.contribution_de_rupture;
        let rang = out
            .iter()
            .rposition(|c| c.bloc78 == regle.bloc78 && c.code81 == Some(CodeCotisation81::AssuranceMaladie))
            .ok_or_else(|| socle::echec::livree(&droit::contexte::BAREME, "cotisations_dsn"))?;
        let l = Cotisation { code81: Some(regle.code81), base81: Some(assiette), taux: Some(regle.taux_pat), montant: Some(assiette.fois_taux(regle.taux_pat).au_centime()), ..out[rang].clone() };
        out.insert(rang + 1, l);
    }
    // La part patronale de la CET, sous l'assiette deplafonnee du 131 de la tranche 2 : « En 2027, le montant de CET est
    // a declarer entierement sous l'assiette deplafonnee » (fiche net-entreprises 2556, l. 85) ; en 2026, c'est l'une des
    // deux options (l. 505-507), et la CET qu'un cadre intermittent paie fondue dans sa tranche 1 (`sans_la_cet`) s'y
    // ajoute a celle de sa tranche 2. La CET n'a pas la base de la tranche 2 : elle part dans un 146 a elle, ce que le
    // guide Urssaf admet (« il est tolere de multiplier les blocs [...] 146 [...] pour declarer separement chacun des
    // elements sous ce meme code », p. 38).
    if let (Some(t), false) = (cet.2, cet.1.est_nul()) {
        let sous = sous_le_deplafonne.ok_or_else(|| {
            refus!(
                "{} : la paie porte une contribution d'équilibre technique, mais le barème ne déclare aucun 131 sous une \
assiette déplafonnée (03, 22 ou 23), sous laquelle sa part patronale se déclare (fiche net-entreprises 2556). Rien n'est écrit.",
                qui_contrat(p)
            )
        })?;
        let org = org_de(&bar, CodeCotisation81::AssuranceMaladie, "la part patronale Agirc-Arrco (142, 146), à l'Urssaf")?;
        out.push(Cotisation { cet: true, ..part_patronale(&sous, org, AGIRC_ARRCO_PATRONALE_T2, cet.0, t, cet.1) });
    }
    // UN 131 NE PART JAMAIS SANS SON 142. SIG-18 (cahier technique 2026.1, `norme-dsn/texte/bloc-S21.G00.81.txt`
    // l. 158-163) : un 131 sous une base 78 du mois veut « au moins un bloc [...] 142 [...] sous le même bloc
    // "Versement individu" » ; la fiche net-entreprises 2556 (l. 61) : un 142 « est attendu dès lors qu'il est déclaré une
    // cotisation [...] 131 ». Quand la part patronale de tranche 1 est nulle (un intermittent passe au-dela du plafond de
    // l'annee, dont la paie est toute en tranche 2 ; un mois sans brut), `parts_patronales_agirc_arrco` n'ecrit rien, et
    // le 142 se declare ici a 0,00, sous la base du 131 de la tranche 1 (la 43 d'un intermittent, fiche 2556 l. 63 ; la 02
    // d'un permanent, l. 61) : l'Urssaf (81.002), son assiette (81.003, « à renseigner pour une cotisation », p. 308) et
    // le taux patronal de tranche 1 du bareme (81.007, « à renseigner pour une cotisation », p. 310 ; « ainsi que le
    // taux », guide Urssaf du 04/06/2026 p. 34). Aucun texte n'interdit un 142 nul : 81.004 admet 0.00 (CSL 00, p. 309).
    // Rien ne demande un 146 : SIG-18 ne parle que du 142, et la fiche 2556 (l. 89) n'attend aucun 146 sans tranche 2.
    let porte_un_131 = out.iter().any(|c| c.code81 == Some(AGIRC_ARRCO_UNIFIE) && c.montant.is_some());
    if porte_un_131 && !out.iter().any(|c| c.code81 == Some(AGIRC_ARRCO_PATRONALE_T1)) {
        let t1 = de_la_tranche_1.ok_or_else(|| {
            refus!(
                "{} : le barème déclare un 131 (Agirc-Arrco), mais aucun 131 de la tranche 1 (la ligne {}), sous la base \
duquel le 142 que l'Urssaf attend sous le même versement (SIG-18) se déclare. Rien n'est écrit.",
                qui_contrat(p),
                droit::forme_bareme::RETRAITE_T1.as_str()
            )
        })?;
        let r = bar.rubrique(&droit::forme_bareme::RETRAITE_T1).ok_or_else(|| socle::fichiers::absent(droit::forme_bareme::RETRAITE_T1.as_str()))?;
        let taux = r.taux_pat.as_ref().ok_or_else(|| socle::fichiers::absent("taux_pat"))?.taux();
        let org = org_de(&bar, CodeCotisation81::AssuranceMaladie, "la part patronale Agirc-Arrco (142, 146), à l'Urssaf")?;
        out.push(part_patronale(&t1, org, AGIRC_ARRCO_PATRONALE_T1, t1.base78, taux, Montant::ZERO));
    }
    let nat = p.engagement.nat()?;
    let nature = nat.section_des_organismes();
    for contrib in &contribs {
        if nat.stage() || !contrib.natures.contains_key(&nature) {
            continue;
        }
        // Apres la derniere cotisation affectee a une adhesion ; sans elle, a la fin.
        let apres = match out.iter().rposition(|l| l.adhesion.is_some()) {
            Some(i) => i + 1,
            None => out.len(),
        };
        out.insert(
            apres,
            Cotisation {
                bloc78: BaseAssujettie::PrevoyanceSanteRetraite,
                base78: base(&bases, Assiette::Zero)?,
                code81: Some(CodeCotisation81::PrevoyanceAssuranceMutuelle),
                org: None,
                adhesion: Some(AdhesionDeLaCotisation::Contrat(contrib.cle.clone())),
                cle_total: None,
                code_insee: None,
                base81: None,
                taux: None,
                montant: Some(somme_lignes(p, &contrib.lignes, false)),
                composants79: composants_79(p, &bar, &contrib.lignes, &format!("la contribution {}", contrib.cle.as_str().to_uppercase()))?,
                cet: false,
            },
        );
    }
    if let Some(rg) = &p.reduction_generale {
        if !rg.montant.est_nul() {
            let dsn = bar.dsn_de_la_reduction()?;
            let urssaf = Some(org_de(&bar, CodeCotisation81::AssuranceMaladie, PART_URSSAF)?);
            let ft = Some(org_de(&bar, CodeCotisation81::AssuranceChomage, PART_CHOMAGE)?);
            // Sous la base 03 : abattue sous deduction forfaitaire specifique (`cle_abattue`), comme la reduction
            // elle-meme se calcule sur le brut abattu (`droit::reduction::reduction_generale_sous_dfs`).
            let brut_03 = bases[&cle_abattue(p, BaseAssujettie::BruteDeplafonnee, Assiette::Brut)?];
            for (code, org, part, cle) in [
                (dsn.code81_urssaf, urssaf, rg.urssaf, dsn.cle_total_urssaf),
                (dsn.code81_chomage, ft, rg.chomage, dsn.cle_total_chomage),
                // La part retraite n'a pas de cle au bareme : elle se totalise sous son code. Sans organisme :
                // S21.G00.81.002, « AGIRC-ARRCO : non concerné » (`bloc-S21.G00.81.txt` l. 372).
                (dsn.code81_retraite, None, rg.agirc_arrco, dsn.code81_retraite.into()),
            ] {
                if !part.est_nul() {
                    out.push(Cotisation {
                        bloc78: BaseAssujettie::BruteDeplafonnee,
                        base78: brut_03,
                        code81: Some(code),
                        org,
                        adhesion: None,
                        cle_total: Some(cle),
                        code_insee: None,
                        base81: Some(brut_03),
                        taux: None,
                        montant: Some(-part),
                        composants79: Vec::new(),
                        cet: false,
                    });
                }
            }
        }
    }
    // L'EXONERATION D'UN APPRENTI : la remuneration exoneree (81.003), sans montant (`CodeCotisation81::exoneration_sans_montant`) ;
    // a l'Urssaf sous les bases 02 et 03 (001 ou 002, selon le dispositif du contrat), a l'Agirc-Arrco sous la base 02 (109, sans
    // organisme) : fiche net-entreprises 1265, le tableau des combinaisons,
    // `net-entreprises-fiche1265-combinaisons-78-79-81-p27v01-20260630.txt`.
    if !exonere.est_nul() {
        let urssaf = org_de(&bar, CodeCotisation81::AssuranceMaladie, "l'exonération d'un apprenti (001, 002), à l'Urssaf")?;
        let code = droit::contrat_d_apprentissage::code_de_l_exoneration(onze_au_debut);
        let sous = |bloc78: BaseAssujettie| out.iter().find(|c| c.bloc78 == bloc78 && c.adhesion.is_none()).map(|c| c.base78).ok_or_else(|| socle::echec::livree(&droit::contexte::BAREME, "cotisations_dsn"));
        let (plafonnee, deplafonnee) = (sous(BaseAssujettie::BrutePlafonnee)?, sous(BaseAssujettie::BruteDeplafonnee)?);
        for (bloc78, base78, code, org) in [
            (BaseAssujettie::BrutePlafonnee, plafonnee, code, Some(urssaf.clone())),
            (BaseAssujettie::BruteDeplafonnee, deplafonnee, code, Some(urssaf)),
            (BaseAssujettie::BrutePlafonnee, plafonnee, CodeCotisation81::ApprentiRetraiteComplementaire, None),
        ] {
            out.push(Cotisation {
                bloc78,
                base78,
                code81: Some(code),
                org,
                adhesion: None,
                cle_total: Some(code.into()),
                code_insee: None,
                base81: Some(exonere),
                taux: None,
                montant: None,
                composants79: Vec::new(),
                cet: false,
            });
        }
    }
    // LA GRATIFICATION D'UN STAGIAIRE DANS LA FRANCHISE : « 022 », a l'Urssaf, sous la base 03, la gratification exoneree en
    // 81.003 (`norme-dsn/texte/bloc-S21.G00.81.txt` ; fiche net-entreprises 1265,
    // `net-entreprises-fiche1265-combinaisons-78-79-81-p26v01-20250716.txt`, l. 49). Rien au-dela de la franchise : rien
    // d'autre ne se declare, la base 03 est a zero.
    if let Some(exoneree) = p.gratification_exoneree() {
        if p.brut.est_nul() {
            out.clear();
        }
        out.push(Cotisation {
            bloc78: BaseAssujettie::BruteDeplafonnee,
            base78: base(&bases, Assiette::Brut)?,
            code81: Some(CodeCotisation81::GratificationDeStage),
            org: Some(org_de(&bar, CodeCotisation81::AssuranceMaladie, "la gratification d'un stagiaire (022), à l'Urssaf")?),
            adhesion: None,
            cle_total: Some(CodeCotisation81::GratificationDeStage.into()),
            code_insee: None,
            base81: Some(exoneree),
            taux: None,
            montant: None,
            composants79: Vec::new(),
            cet: false,
        });
    }
    // LES HEURES EN PLUS (`engagement::heures_en_plus`) : « 114 - Montant de réduction des heures supplémentaires/
    // complémentaires » et « 021 - Déduction patronale au titre des heures supplémentaires », sous la base 03 (fiche
    // net-entreprises 1265, tableau des combinaisons P26V01, feuille URSSAF CN, `net-entreprises-fiche1265-combinaisons-78-
    // 79-81-p26v01-20250716.txt`, l. 48 et 77), a l'Urssaf, signees '-' comme la reduction generale (guide Urssaf du
    // 04/06/2026, `editeur-dsn/guide-urssaf-regularisation.txt`, l. 1353 : « Au niveau individuel, le montant de reduction
    // doit etre signe »). 81.003 : la remuneration des heures ; de la reduction, la base de sa ligne (pour un apprenti, la part de
    // ces heures qui depasse son exoneration : BOSS, exoneration contrat d'apprentissage, § 140).
    if let Some(remuneration) = base_de_la_paie(p, Assiette::HeuresEnPlus)?.filter(|m| !m.est_nul()) {
        let urssaf = Some(org_de(&bar, CodeCotisation81::AssuranceMaladie, HEURES_EN_PLUS)?);
        let brut_03 = bases[&cle_abattue(p, BaseAssujettie::BruteDeplafonnee, Assiette::Brut)?];
        for (code, id) in [(CODE81_REDUCTION_HEURES, engagement::heures_en_plus::REDUCTION), (CODE81_DEDUCTION_HEURES, engagement::heures_en_plus::DEDUCTION)] {
            let siennes = || p.lignes.iter().filter(|l| l.est(&id));
            let montant = siennes().fold(Montant::ZERO, |a, l| a + (l.montant_pat + l.montant_sal));
            if montant.est_nul() {
                continue;
            }
            let assiette = match code {
                CODE81_REDUCTION_HEURES => siennes().filter_map(|l| l.base.montant()).fold(Montant::ZERO, |a, m| a + m),
                _ => remuneration,
            };
            out.push(Cotisation {
                bloc78: BaseAssujettie::BruteDeplafonnee,
                base78: brut_03,
                code81: Some(code),
                org: urssaf.clone(),
                adhesion: None,
                cle_total: Some(code.into()),
                code_insee: None,
                base81: Some(assiette),
                taux: None,
                montant: Some(montant),
                composants79: Vec::new(),
                cet: false,
            });
        }
    }
    // L'INDEMNITE D'ACTIVITE PARTIELLE : sa CSG et sa CRDS, sous la base 04 de la paie, aux taux des revenus de remplacement et
    // sur son assiette entiere, comme le CTP 060 la porte au bordereau (« ASSUJ/CHOMAGE PARTIEL », 6,70 %) ; ce que le
    // salaire minimum en retire part au bordereau seul (CTP 616), « l'Urssaf ne demande pas de données nominatives de
    // manière obligatoire » (sa table des CTP, 616).
    if !du_remplacement.est_nul() {
        let csg = &bar.activite_partielle.csg;
        for (code, taux) in [(CodeCotisation81::Csg, csg.taux), (CodeCotisation81::Crds, csg.crds)] {
            let rang = out.iter().rposition(|c| c.bloc78 == BaseAssujettie::Csg).ok_or_else(|| socle::echec::livree(&droit::contexte::BAREME, "cotisations_dsn"))?;
            let du_salaire = out.iter().find(|c| c.code81 == Some(code)).cloned().ok_or_else(|| socle::echec::livree(&droit::contexte::BAREME, "cotisations_dsn"))?;
            out.insert(rang + 1, Cotisation { base81: Some(du_remplacement), taux: Some(taux), montant: Some(du_remplacement.fois_taux(taux).au_centime()), ..du_salaire });
        }
    }
    // La base 31 d'une affiliation que le salarie n'a pas ce mois-la (`rattachements`) ne se declare pas : elle citerait
    // (78.005) un bloc 70 absent. Sa cotisation est nulle -- sinon la paie et l'affiliation se contredisent.
    let mut gardees = Vec::with_capacity(out.len());
    for c in out {
        let exclue = matches!(&c.adhesion, Some(AdhesionDeLaCotisation::Role(r)) if exclus.contains(r));
        if c.bloc78 == BaseAssujettie::PrevoyanceSanteRetraite && exclue {
            if let Some(m) = c.montant.filter(|m| !m.est_nul()) {
                return Err(refus!(
                    "{} : une cotisation {} de {} sous une affiliation prévoyance que le salarié n'a pas ce mois-là \
(S21.G00.70). La paie et l'affiliation se contredisent ; rien n'est déclaré.",
                    qui_contrat(p),
                    code_declare(&c)?,
                    // La phrase dit le montant comme la DSN l'ecrit : sa porte.
                    norme::montant(m)
                ));
            }
            continue;
        }
        gardees.push(c);
    }
    Ok(regrouper_par_base(gardees))
}

/// LES COMPOSANTS DE LA BASE 31 d'une cotisation faite des `lignes` (sous l'adhesion `adhesion`) : « autant de blocs 79
/// (Composants de base assujettie) que d'assiettes entrant dans le calcul de la cotisation » (FAQ DSN des organismes
/// complementaires, `atelier/reference/sources/faq-dsn-organismes-complementaires/net-entreprises-faq-dsn-oc-declarants-
/// v4-202310.txt` l. 1509-1510, et son exemple : un 79 de type 11 et un de type 13 sous un seul 81). Pour chaque ligne
/// que la pile de la paie porte, dans leur ordre : le type que le bareme lui donne (`Rubrique::composant_79`, que porte
/// toute ligne d'une cotisation de base 31, et sans deux lignes du meme type : test de structure du bareme livre), et sa
/// base au bulletin ; une ligne que le bulletin n'imprime pas (nulle : `calcul::calculer`) a une assiette nulle, son
/// composant se declare a 0 (« Il convient de déclarer les mêmes Composants de base assujettie 79 que pour une
/// cotisation non nulle », meme FAQ, l. 1691-1694). Une ligne que la pile n'a pas n'est pas une assiette de la
/// cotisation pour cette paie (la tranche 2 d'un permanent que sa convention ne porte pas, `bareme::bareme_prevoyance`).
/// Aucune ligne dans la pile : la sante d'un mois suspendu (`bareme::sans_sante`). Sans ligne au bareme de la paie, les
/// composants attendus ne se connaissent pas : « 23 – Sans composant de base assujettie en paie », a zero, que la FAQ admet
/// « Lorsque le logiciel n'est pas en mesure de générer les composants attendus » (l. 1695-1698). Sinon, un defaut du
/// bareme, refuse.
fn composants_79(p: &Paie, pile: &Pile, lignes: &[IdDeCotisation], cotisation: &str) -> R<Vec<(TypeDeComposant, Montant)>> {
    let mut out: Vec<(TypeDeComposant, Montant)> = Vec::new();
    for id in lignes {
        let Some(r) = pile.rubrique(id) else { continue };
        let type_79 = r.composant_79.as_ref().map(|c| c.genre).ok_or_else(|| socle::echec::livree(&droit::contexte::BAREME, &format!("{}.composant_79", id)))?;
        let base = match p.lignes.iter().find(|l| l.est(id)) {
            // Le montant d'un composant (79.004) compte des euros : une base en heures se refuse.
            Some(l) => l.base.montant().ok_or_else(|| refus!("La ligne « {} » du bulletin a une base en heures : le composant de sa base 31 (S21.G00.79.004) ne se déclare pas. Rien n'est écrit.", l.id))?,
            None => Montant::ZERO,
        };
        out.push((type_79, base));
    }
    if out.is_empty() && sante_suspendue(p).is_some() && lignes.contains(&droit::forme_bareme::MUTUELLE) {
        return Ok(vec![(TypeDeComposant::SansComposantEnPaie, Montant::ZERO)]);
    }
    if out.is_empty() {
        return Err(refus!(
            socle::du_logiciel!("{} : {} n'a aucune de ses lignes au barème de la paie : sa base 31 n'a aucun composant (S21.G00.79). Rien n'est écrit."),
            qui_contrat(p),
            cotisation
        ));
    }
    Ok(out)
}

/// Les composants qu'une base 31 declare (`Cotisation::composants79`) : une cotisation de base 31 en a toujours un
/// (`composants_79`, ou `CotisationDsn::composant_79` a son taux) ; sans, c'est un defaut du logiciel, refuse.
fn composants_de_la_base_31(c: &Cotisation) -> R<&[(TypeDeComposant, Montant)]> {
    if c.composants79.is_empty() {
        return Err(refus!(
            socle::du_logiciel!("Une cotisation de prévoyance (S21.G00.81 {}) n'a aucun composant de base assujettie (S21.G00.79) sous sa base 31. Rien n'est écrit."),
            code_declare(c)?
        ));
    }
    Ok(&c.composants79)
}

/// « 131 - Cotisation regime unifie Agirc-Arrco » : modalite Agirc-Arrco, parts salariale et patronale confondues
/// (cahier technique 2026.1, p. 302 lignes 80-81 et p. 305 ligne 287, `atelier/reference/norme-dsn/texte/bloc-S21.G00.81.txt`).
pub const AGIRC_ARRCO_UNIFIE: CodeCotisation81 = CodeCotisation81::AgircArrco;
/// « 142 - Cotisation regime unifie Agirc-Arrco (part patronale tranche T1) » et « 146 - [...] (part patronale tranche
/// T2) » : deux codes de la modalite URSSAF de 81.001 (p. 302, lignes 106-112 ; libelles p. 305, lignes 292 et 296), pas
/// de la modalite Agirc-Arrco (lignes 80-81). SIG-18 (p. 303, lignes 158-163) : un 131 sous une base 78 datee dans le
/// mois principal veut au moins un 142 sous le meme versement.
pub const AGIRC_ARRCO_PATRONALE_T1: CodeCotisation81 = CodeCotisation81::AgircArrcoPatronaleT1;
pub const AGIRC_ARRCO_PATRONALE_T2: CodeCotisation81 = CodeCotisation81::AgircArrcoPatronaleT2;
/// Les lignes du bulletin dont un 131 fait la somme : la retraite des deux tranches (CEG comprise) et la CET.
const LIGNES_AGIRC_ARRCO: [IdDeCotisation; 3] = [droit::forme_bareme::RETRAITE_T1, droit::forme_bareme::RETRAITE_T2, droit::forme_bareme::CET];

/// La part patronale d'une ligne du bulletin, et ce qui y est de la CET. Un cadre intermittent paie la CET FONDUE dans ses
/// lignes de tranche 1 et de tranche 2 (`cet_si_depasse`, `calcul::calculer` 7.7 : `TauxDeCotisation::plus`) ; la retraite et
/// la CEG seules sont ce que la ligne vaudrait sans elle, et la CET le reste. Une ligne que ce calcul ne retrouve pas au centime refuse : sa CET ne
/// se separe pas sans deviner.
fn sans_la_cet(p: &Paie, l: &engagement::calcul::LigneCotisation, r: &Rubrique) -> R<(Montant, Option<(Montant, Taux)>)> {
    let cet_due = base_de_la_paie(p, Assiette::Cet)?.is_some_and(|b| !b.est_nul());
    let Some(cet) = r.cet_si_depasse.as_ref().filter(|_| cet_due) else {
        return Ok((l.montant_pat, None));
    };
    let Some(base) = l.base.montant() else {
        return Err(refus!("La ligne « {} » du bulletin a une base en heures : sa part de la CET ne se sépare pas. Rien n'est écrit.", l.id));
    };
    let taux = r.taux_pat.as_ref().ok_or_else(|| socle::fichiers::absent("taux_pat"))?;
    let sans = taux.montant(base);
    if taux.plus(&cet.pat).montant(base) != l.montant_pat {
        return Err(refus!(
            "La ligne « {} » du bulletin ({} de part patronale sur {}) ne se refait pas, CET comprise, à partir de \
ses taux : la part de la CET (146 en 2026, 148 en 2027) ne s'en sépare pas sans deviner. Rien n'est écrit.",
            l.id,
            // La phrase cite le montant : sa porte.
            socle::texte::euros(l.montant_pat),
            socle::texte::euros(base)
        ));
    }
    Ok((sans, Some((l.montant_pat - sans, cet.pat.taux()))))
}

/// Les parts patronales Agirc-Arrco que l'Urssaf attend a cote d'un 131, sous la meme base 78. Guide Urssaf « Comment
/// declarer et regulariser les cotisations Urssaf en DSN », version du 04/06/2026
/// (`atelier/reference/sources/editeur-dsn/guide-urssaf-regularisation.pdf`, transcription `.txt` a cote), p. 34 et
/// p. 37-38 : « le montant des cotisations parts patronales de retraite complementaire Agirc Arrco (tranche 1) et de CEG
/// (Tranche 1) ainsi que le taux sont a declarer [...] sous le code 142 » ; « le montant des cotisations parts patronales
/// de retraite complementaire Agirc-Arrco (Tranche 2), de CEG (Tranche 2) et de CET (tranches 1 et 2) ainsi que le taux
/// [...] sous le code 146 ». Le 131 garde les deux parts : le meme guide recalcule la retraite complementaire SALARIALE
/// de tranche 1 comme « 81.004 pour le type 131 - 81.004 pour le type 142 » (p. 36, tableau du montant net social).
///
/// Chacune porte l'organisme Urssaf (81.002 « SIRET de l'Urssaf », p. 307), son assiette (81.003, « a renseigner pour une
/// cotisation », p. 308) et son taux (81.007) : ceux de la ligne du bulletin. La CET n'a pas la base de la tranche 2 : elle
/// part dans un 146 a elle, ce que le guide admet (« il est tolere de multiplier les blocs [...] 146 [...] pour declarer
/// separement chacun des elements sous ce meme code », p. 38). Le bloc 78 est celui du 131 : « Chaque cotisation
/// individuelle est rattachee a la base assujettie juridique correspondante » (p. 5), et la modalite Urssaf de 78.001
/// admet les bases 23 et 43 (norme p. 293, ligne 133) ; la fiche net-entreprises 2556 (l. 63) : « pour les cas des
/// techniciens intermittents du spectacle [...] il est attendu la declaration du code de cotisation 142 [...] sous le code
/// de base assujettie 43 », celle du 131 de leur tranche 1. Une part nulle ne s'ecrit pas ici : un 142 nul, que SIG-18
/// demande a cote de tout 131, `cotisations` le declare a 0,00 ; un 146 nul, aucun texte ne le demande. La CET ne s'ecrit pas ici : sa
/// part patronale s'ajoute a `cet` (sa base, son montant, son taux), que `cotisations` declare une fois, sous l'assiette
/// deplafonnee ; son code s'ecrit selon la version du fichier (`Cotisation::cet`, `Norme::cotisation_cet_patronale`).
fn parts_patronales_agirc_arrco(
    p: &Paie, pile: &Pile, ids: &[IdDeCotisation], l131: &Cotisation, cet: &mut (Montant, Montant, Option<Taux>),
) -> R<Vec<Cotisation>> {
    let rubrique = |id: &IdDeCotisation| pile.rubrique(id);
    let dites = |l: &[IdDeCotisation]| l.iter().map(IdDeCotisation::as_str).collect::<Vec<_>>().join(", ");
    let org = org_de(pile, CodeCotisation81::AssuranceMaladie, "la part patronale Agirc-Arrco (142, 146), à l'Urssaf")?;
    let mut out = Vec::new();
    let mut ajouter_a_la_cet = |base: Montant, montant: Montant, t: Taux| -> R<()> {
        if cet.2.is_some_and(|x| x != t) {
            return Err(refus!("La CET des lignes {} n'a pas un seul taux patronal : sa part patronale (146 en 2026, 148 en 2027) ne s'écrit pas.", dites(ids)));
        }
        cet.2 = Some(t);
        cet.0 += base;
        cet.1 += montant;
        Ok(())
    };
    for id in ids {
        // Une tranche 2 nulle, une CET qui n'est pas due ne sont pas au bulletin (`calcul::calculer`).
        let (Some(r), Some(l)) = (rubrique(id), p.lignes.iter().find(|l| l.est(id))) else { continue };
        let (montant, fondue) = sans_la_cet(p, l, r)?;
        // L'assiette (81.003) compte des euros : une base en heures se refuse.
        let base = l.base.montant().ok_or_else(|| refus!("La ligne « {} » du bulletin a une base en heures : sa part Agirc-Arrco ne se déclare pas. Rien n'est écrit.", id))?;
        let taux = match &fondue {
            Some(_) => r.taux_pat.as_ref().ok_or_else(|| socle::fichiers::absent("taux_pat"))?.taux(),
            None => l.taux_pat.ok_or_else(|| refus!("La ligne « {} » du bulletin n'a pas de taux patronal : sa part Agirc-Arrco ne se déclare pas.", id))?,
        };
        // La CET fondue dans les tranches d'un cadre intermittent (`sans_la_cet`) ; la ligne « cet » d'un permanent ou d'un
        // intermittent non-cadre, toute de la CET.
        if let Some((m, t)) = fondue {
            ajouter_a_la_cet(base, m, t)?;
        }
        if *id == droit::forme_bareme::CET {
            ajouter_a_la_cet(base, montant, taux)?;
        } else if !montant.est_nul() {
            let code = if *id == droit::forme_bareme::RETRAITE_T1 { AGIRC_ARRCO_PATRONALE_T1 } else { AGIRC_ARRCO_PATRONALE_T2 };
            out.push(part_patronale(l131, org.clone(), code, base, taux, montant));
        }
    }
    Ok(out)
}

/// LES LIGNES DU BULLETIN D'UN 131 : celles que la cotisation `c` nomme (`lignes`) ; tout 131 est le « montant des
/// cotisations » de sa tranche que le bulletin a calcule (cahier Agirc-Arrco CT2026, 6.3.2, l. 1162 et 1167), la somme
/// de ses lignes. Hors des lignes de retraite, ou sans ligne, refus : sa part patronale (142, 146), que l'Urssaf attend
/// sous le meme versement (SIG-18), ne se lit que sur elles.
fn lignes_du_131(c: &CotisationDsn) -> R<Vec<IdDeCotisation>> {
    let dites = |l: &[IdDeCotisation]| l.iter().map(IdDeCotisation::as_str).collect::<Vec<_>>().join(", ");
    let fait = match &c.lignes {
        Some(ids) if !ids.is_empty() && ids.iter().all(|id| LIGNES_AGIRC_ARRCO.contains(id)) => return Ok(ids.clone()),
        Some(ids) if !ids.is_empty() => format!("des lignes {}", dites(ids)),
        _ => "d'aucune ligne du bulletin".to_string(),
    };
    Err(refus!(
        "Le barème déclare un 131 (Agirc-Arrco) fait {} : sa part patronale (142, 146), que l'Urssaf attend sous le \
même versement, ne se lit que sur les lignes de retraite du bulletin \
({}). Rien n'est écrit.",
        fait,
        dites(&LIGNES_AGIRC_ARRCO)
    ).selon(&droit::avis::textes()?.part_patronale_de_la_retraite))
}

/// Une part patronale Agirc-Arrco (142, 146) a l'Urssaf `org`, sous la base 78 du 131 `l131` : sa base, son taux, son
/// montant (`parts_patronales_agirc_arrco`).
fn part_patronale(l131: &Cotisation, org: OrganismeDeLaDsn, code: CodeCotisation81, base: Montant, taux: Taux, montant: Montant) -> Cotisation {
    Cotisation {
        bloc78: l131.bloc78,
        base78: l131.base78,
        code81: Some(code),
        org: Some(org),
        adhesion: l131.adhesion.clone(),
        cle_total: None,
        code_insee: None,
        base81: Some(base),
        taux: Some(taux),
        montant: Some(montant),
        composants79: Vec::new(),
        cet: false,
    }
}

/// Les cotisations d'une meme base se suivent, pour s'ecrire sous un seul bloc 78. Une base est la « Somme des
/// montants assujettis de maniere homogene a une ou plusieurs cotisations sociales » (norme DSN 2026.1, bloc 78,
/// p. 291 ; `norme-dsn/texte/bloc-S21.G00.78.txt:60`) : la reduction generale (018, 106) et le versement mobilite
/// (081), ajoutes apres les bases 31 et 43, ouvraient sinon un second bloc 03 au meme montant sous le meme
/// versement, et la base 03 nominative valait le double. Ordre stable : une ligne rejoint la derniere de sa base,
/// les autres ne bougent pas.
fn regrouper_par_base(lignes: Vec<Cotisation>) -> Vec<Cotisation> {
    let mut out: Vec<Cotisation> = Vec::with_capacity(lignes.len());
    for l in lignes {
        let meme = |c: &Cotisation| c.bloc78 == l.bloc78 && c.adhesion == l.adhesion && c.base78 == l.base78;
        match out.iter().rposition(meme) {
            Some(i) => out.insert(i + 1, l),
            None => out.push(l),
        }
    }
    out
}

// ------------------------------------------------ adhesions et affiliations

/// LES REFERENCES D'ADHESION EN VIGUEUR auxquelles cette nature rattache (blocs 15, 70.013) : celles de sa section qui
/// valent pour la periode `periode`, puis les contributions du mois `contributions` (`BaremeDuMois::contributions_du_mois`)
/// que sa section porte. Leur place (70.012) ne se lit qu'ou elle s'ecrit (`place_de_la_reference`) : rien ici ne lit
/// le bareme. Un stagiaire n'est affilie a aucune : ni prevoyance, ni sante, ni medecine du travail d'un salarie.
pub fn affiliations(orgs: &Organismes, nat: &Nature, contributions: &[ContributionDuMois], periode: &Periode) -> R<Vec<ReferenceDAdhesion>> {
    if nat.stage() {
        return Ok(Vec::new());
    }
    let cle = nat.section_des_organismes();
    let sec = orgs.par_nature.de(cle);
    if sec.references.is_empty() {
        let pourquoi = match sec.a_confirmer {
            Some(p) => p,
            None => "Leurs références se lisent sur le certificat d'adhésion de l'assureur.",
        };
        return Err(droit::fiche::CaseARemplir::page(droit::page::PageDeLaConfiguration::Organismes).refus(
            socle::echec::Classe::CaseExigee,
            socle::mots!(
                "Contrat {} : la DSN rattache chaque salarié à ses contrats de prévoyance et de santé (S21.G00.70.013), et ceux \
d'un salarié « {} » ne sont pas connus.\n  {}\n  Déclarer quand même le rattacherait aux contrats d'une autre \
population, ce que la plate-forme accepte sans rien dire. Rien n'est écrit.",
                nat.libelle, cle.population(), pourquoi
            ),
        ));
    }
    let mut out: Vec<ReferenceDAdhesion> = sec.references.iter().filter(|r| orgs.adhesion_en_vigueur(r, periode)).cloned().collect();
    for c in contributions {
        if c.natures.contains_key(&cle) {
            out.push(c.reference.clone());
        }
    }
    Ok(out)
}

/// Une affiliation que le contrat declare (bloc S21.G00.70), dans l'ordre de `affiliations`.
pub struct Affiliation {
    /// La reference de l'adhesion (70.013 = 15.005).
    pub reference: ReferenceDAdhesion,
    /// L'option retenue par le salarie (70.004), quand l'organisme la demande pour ce contrat.
    pub option: Option<String>,
    /// Les ayants droit (70.008, 70.011), quand ils entrent dans le calcul de la cotisation.
    pub ayants_droit: Option<bareme::AyantsDroit>,
    /// La date de debut de l'affiliation (70.014), quand ce n'est pas celle du contrat.
    pub debut: Option<Jour>,
    /// Son dernier jour (70.015), quand le contrat de travail continue.
    pub fin: Option<Jour>,
}

/// Ce qui affilie un permanent, ce mois-la, aux deux adhesions de sa nature : la prevoyance de sa convention, selon la
/// regle de sa cotisation (`bareme::affiliation_prevoyance`), et la sante, sauf dispense.
struct AffiliationsDuPermanent {
    prevoyance: bareme::AffiliationPrevoyance,
    sante: bool,
    /// La cle des cases d'un salarie au mois, que la fin d'une dispense lit (`rattachements`).
    au_mois: droit::natures::AuMois,
}

/// `None` pour un contrat qui n'est pas paye au mois : un intermittent est affilie a toutes les adhesions de sa nature ; et
/// pour un stage, dont la nature n'en a aucune (`affiliations`).
fn affiliations_du_permanent(p: &Paie, ent: &ChampsEntreprise) -> R<Option<AffiliationsDuPermanent>> {
    let nat = p.engagement.nat()?;
    let Some(au_mois) = nat.au_mois().filter(|_| !nat.stage()) else {
        return Ok(None);
    };
    let fin = p.engagement.periode_payee()?.fin();
    let prevoyance = bareme::affiliation_prevoyance(ent, &p.salarie, &au_mois, &fin)?;
    // La dispense (CCNEAC XII.2.1.8 ; 3090, accord du 19/07/2024, art. 9.2 ; `sante_dispense`) : le bulletin n'a plus
    // de mutuelle (`bareme_sante`), et le
    // salarie n'est pas rattache au contrat de sante -- 70.014/.015 decrivent la dispense comme ce qui ouvre ou ferme
    // l'affiliation (cahier technique 2026.1, p. 287).
    // Une dispense qui laisse un jour affilie garde l'affiliation du mois (`rattachements` la date).
    let du_mois = bareme::jours_du_contrat(&p.engagement.contrat(), p.engagement.mois)?;
    let dispense = p.salarie.permanent.ouvrir(&au_mois).dispense_de_sante().filter(|d| d.couvre_tout(&du_mois));
    // Un mois entierement suspendu sans indemnisation, garanties suspendues (`calcul::sante_de_la_suspension`) : pas de
    // cotisation au bulletin, et son affiliation se declare, a cotisation nulle. FAQ DSN des organismes complementaires,
    // § 1.2 (`net-entreprises-faq-dsn-oc-declarants-v4-202310.txt`, l. 1687-1690), cotisation nulle « quelle qu'en soit la
    // raison, ce cas de figure incluant l'absence de ligne de cotisation sur le bulletin » : « Le bloc 70 est requis, car son
    // absence conduira l'OC à radier (à tort) le salarié dès le début du mois déclaré. En conséquence, les blocs 78/79/81
    // sont requis. »
    if let Some(motif) = sante_suspendue(p).filter(|_| p.lignes.iter().any(|l| l.est(&droit::forme_bareme::MUTUELLE))) {
        return Err(refus!(
            "{} : sa santé est suspendue ce mois-ci ({}) et le bulletin cotise à la mutuelle. Rien n'est déclaré.",
            qui_contrat(p),
            motif
        ));
    }
    if let Some(d) = dispense.as_ref().filter(|_| p.lignes.iter().any(|l| l.est(&droit::forme_bareme::MUTUELLE))) {
        return Err(socle::echec::cle(
            socle::mots!(
                "{} : la fiche porte une dispense de complémentaire santé (« {} ») et le bulletin cotise à \
la mutuelle{} : il a été calculé sans elle. La DSN ne choisit pas entre l'affiliation et la dispense : \
recalculer le bulletin si le salarié est dispensé, retirer la dispense de la fiche s'il est affilié. Rien n'est \
déclaré.",
                qui_contrat(p),
                d.motif,
                ent.idcc.dite().into_iter().map(|i| format!(" (convention {})", i)).collect::<String>()
            ),
            "sante_dispense",
        ));
    }
    Ok(Some(AffiliationsDuPermanent { prevoyance, sante: dispense.is_none(), au_mois }))
}

/// Pourquoi la sante du salarie est suspendue le mois de la paie `p` (`calcul::sante_de_la_suspension`) ; `None` : elle ne
/// l'est pas.
fn sante_suspendue(p: &Paie) -> Option<&str> {
    p.salarie.sante_suspendue.as_deref().filter(|s| !s.is_empty())
}

/// Les roles (`Organismes::role`) des adhesions de sa nature auxquelles le salarie n'est pas affilie ce mois-la.
fn roles_non_affilies(p: &Paie, ent: &ChampsEntreprise) -> R<Vec<RoleDuContrat>> {
    let mut out = Vec::new();
    if let Some(a) = affiliations_du_permanent(p, ent)? {
        if a.prevoyance == bareme::AffiliationPrevoyance::NonAffilie {
            out.push(RoleDuContrat::Prevoyance);
        }
        if !a.sante {
            out.push(RoleDuContrat::Sante);
        }
    }
    Ok(out)
}

/// Les affiliations que le contrat declare (bloc S21.G00.70), parmi les references `refs` de sa nature (`affiliations`) :
/// celles du salarie ce mois-la, avec ce que l'organisme demande de chacune. Un permanent est rattache a chacune selon
/// son role (`Organismes::role` : sa prevoyance, sa sante).
///
/// Cahier technique DSN 2026.1 (`atelier/reference/norme-dsn/texte/bloc-S21.G00.70.txt`, p. 285-286 ;
/// `bloc-S21.G00.71.txt`, p. 287) : 70.004 « fournies par l'organisme de prévoyance et [...] à renseigner seulement sur
/// sa demande » ; 70.008 et 70.011 « si elle intervient dans le calcul de la cotisation » ; 70.014 « lorsque la date de
/// début d'affiliation au contrat OC ne correspond pas à la date de début du contrat de travail : [...] fin d'une
/// dispense d'affiliation, etc. ». Le moteur date ce qu'il sait : une adhesion ouverte apres le debut du contrat
/// (`depuis`, Thalie Sante au 01/01/2026) et une prevoyance que l'anciennete dans la branche ouvre
/// (`prevoyance_branche_depuis`). La date s'ecrit chaque mois ou le contrat se declare : la condition de la norme reste vraie.
/// `ent` : la fiche de l'employeur que la paie a lue (`BaremeDuMois::entreprise`).
pub fn rattachements(p: &Paie, orgs: &Organismes, ent: &ChampsEntreprise, refs: Vec<ReferenceDAdhesion>) -> R<Vec<Affiliation>> {
    let e = &p.engagement;
    let permanent = affiliations_du_permanent(p, ent)?;
    let fin = e.periode_payee()?.fin();
    let mut out = Vec::new();
    for reference in refs {
        let mut debut: Option<Jour> = None;
        let role = orgs.role(&reference);
        if let Some(a) = &permanent {
            if role == Some(RoleDuContrat::Prevoyance) {
                match &a.prevoyance {
                    bareme::AffiliationPrevoyance::NonAffilie => continue,
                    bareme::AffiliationPrevoyance::DesLEmbauche => {}
                    bareme::AffiliationPrevoyance::Le(j) => debut = Some(*j),
                    bareme::AffiliationPrevoyance::AuPlusTardLe(j) => {
                        if *j > e.contrat().debut() {
                            return Err(droit::fiche::CaseARemplir::du_salarie(&cle_salarie(p), &qui_fiche(&p.salarie, &cle_salarie(p)), droit::fiche::CasePieceSalarie::PrevoyanceBrancheDepuis).refus(
                                socle::echec::Classe::Manque,
                                socle::mots!(
                                    "{} : la prévoyance de sa convention s'ouvre après une ancienneté dans la branche, et la DSN dit quand \
elle a commencé : avec le contrat (le {}) ou plus tard, au plus tard le {}. Dire « Dans la branche depuis » sur sa fiche : s'il n'y \
travaillait pas avant, sa date d'embauche chez nous.",
                                    qui_contrat(p),
                                    e.contrat().debut().jj_mm_aaaa(),
                                    j.jj_mm_aaaa()
                                ),
                            ));
                        }
                    }
                }
            }
            if role == Some(RoleDuContrat::Sante) && !a.sante {
                continue;
            }
            // Affilie a la sante a la fin d'une dispense (Q13) : 70.014 « fin d'une dispense d'affiliation »
            // (`bloc-S21.G00.71.txt`, p. 287), le lendemain de son dernier jour, que ce mois-ci contient ou suit.
            if role == Some(RoleDuContrat::Sante) {
                let sienne = p.salarie.permanent.ouvrir(&a.au_mois);
                let depuis = sienne.sante_dispense_depuis.dite();
                // Une paie calculee avant que la dispense garde son motif hors de ses bornes ne porte que sa fin.
                if let Some(j) = sienne.sante_dispense_jusqu_au.dite().filter(|j| depuis.is_none_or(|d| d <= *j)) {
                    let lendemain = j.lendemain()?;
                    if lendemain <= fin && debut.is_none_or(|x| lendemain > x) {
                        debut = Some(lendemain);
                    }
                }
            }
        }
        let adhesion = orgs.adhesion(&reference);
        if let Some(d) = adhesion.and_then(|a| a.depuis) {
            if debut.is_none_or(|x| d > x) {
                debut = Some(d);
            }
        }
        // « Individu quittant le contrat OC, sans rupture du contrat de travail (cas de dispense [...]) : Déclaration de la
        // rubrique « Date de fin de l’affiliation S21.G00.70.015 » » (FAQ DSN des organismes complementaires, cas 5,
        // `net-entreprises-faq-dsn-oc-declarants-v4-202310.txt`) : la veille d'une dispense, dans la DSN de son mois.
        // Une dispense commencee et finie dans le mois : le bloc 70 est unique (S21.G00.70.013, CCH-12), et dit la reprise.
        let mut derniere = None;
        if let Some(a) = permanent.as_ref().filter(|_| role == Some(RoleDuContrat::Sante)) {
            if let Some(d) = p.salarie.permanent.ouvrir(&a.au_mois).dispense_de_sante().and_then(|d| d.depuis) {
                let du_mois = bareme::jours_du_contrat(&e.contrat(), e.mois)?;
                derniere = Some(d.veille()?).filter(|v| du_mois.contient(v) && e.contrat().fin() != Some(*v) && debut.is_none_or(|x| x <= *v));
            }
        }
        let (option, ayants_droit) = match adhesion {
            Some(a) => option_retenue(p, ent, a, &reference)?,
            None => (None, None),
        };
        out.push(Affiliation { reference, option, ayants_droit, debut: debut.filter(|d| *d > e.contrat().debut()), fin: derniere });
    }
    Ok(out)
}

/// L'option retenue par le salarie (70.004) et ses ayants droit (70.008, 70.011) sous l'adhesion `adhesion`, quand
/// `organismes-base.json` dit que l'organisme les demande pour ce contrat (`contrats`, `options` : la sante des
/// permanents 3090, fiche de parametrage Audiens version 139, groupes 00003 a 00008). Ils se lisent de `sante_svp`, la
/// meme fiche que la cotisation (`bareme::bareme_sante`) ; sans elle, ou d'un niveau que la table n'a pas, refus.
fn option_retenue(p: &Paie, ent: &ChampsEntreprise, adhesion: &droit::organismes::Adhesion, reference: &ReferenceDAdhesion) -> R<(Option<String>, Option<bareme::AyantsDroit>)> {
    let base = droit::organismes::base()?;
    let libelle = adhesion.libelle.as_str().trim();
    let Some(options) = base.options(ent.idcc.dite(), libelle) else {
        return Ok((None, None));
    };
    let lieu = format!(
        "{} : affilié à {} (S21.G00.70.013 = {}), dont Audiens demande l'option retenue par le salarié (S21.G00.70.004 ; \
fiche de paramétrage Audiens, groupes << PERMANENT SVP SANTE >>, `organismes-base.json`)",
        qui_contrat(p),
        libelle,
        reference
    );
    if bareme::alsace_moselle(ent, &p.salarie) {
        return Err(refus!(
            "{} : ses options sont du régime général (GE), et ce salarié relève du régime local d'Alsace-Moselle — le code \
de son option n'est dans aucune fiche de paramétrage du dépôt. Il se lit sur la fiche de paramétrage Audiens de la \
compagnie ; rien n'est déclaré.",
            lieu
        ));
    }
    // Le niveau d'un salarie au mois : un contrat qui ne l'est pas n'en dit aucun.
    let au_mois = p.engagement.nat()?.au_mois();
    let choix = au_mois.as_ref().and_then(|au| p.salarie.permanent.ouvrir(au).sante_svp.dite());
    let niveau = choix.and_then(|c| c.niveau.dite());
    let (Some(choix), Some(codes)) = (choix, niveau.and_then(|niveau| options.regime_general.get(niveau))) else {
        return Err(socle::echec::a_la_cle(
            &format!(
                "{} : elle se lit sur la fiche du salarié ({}) (son niveau, son conjoint, ses enfants), d'après son bulletin d'adhésion — la même fiche que sa cotisation. Rien n'est déclaré.",
                lieu,
                droit::page!(Salaries)
            ),
            "sante_svp",
            match niveau {
                Some(n) => format!("niveau « {} »", n),
                None => "rien".to_string(),
            },
        ));
    };
    // Les ayants droit, lus comme la cotisation les lit (`bareme::ayants_droit`).
    let ayants = bareme::ayants_droit(&p.salarie, choix)?;
    let code = if ayants.famille() { codes.famille.as_str() } else { codes.isole.as_str() };
    Ok((Some(code.to_string()), ayants.famille().then_some(ayants)))
}

/// `places_par_contrat` : combien d'identifiants d'affiliation un contrat se reserve -- la prevoyance, la sante, la
/// CASC-SVP quand la convention de la compagnie que le bareme du mois lit (`BaremeDuMois::entreprise`) est la sienne
/// (`casc_svp`), et chaque contribution de branche du bareme ; trois au moins. La CASC compte des que la convention
/// l'applique, meme un mois ou elle ne se declare pas (avant son premier mois, exemptee, regularisee) : la reservation ne
/// change pas d'un mois a l'autre.
pub fn places_par_contrat(bar: &BaremeDuMois) -> R<usize> {
    let casc = usize::from(bar.entreprise.fiche.idcc.dite() == Some(&droit::adhesions::casc_svp_base()?.idcc));
    Ok(3.max(2 + casc + bar.contributions_dsn.iter().flatten().count()))
}

/// LA PLACE D'UNE REFERENCE PARMI LES COTISATIONS `lignes` d'un bareme de l'annee `annee` : l'affectation (« 202 »,
/// « 203 ») des cotisations dont l'adhesion est la sienne (`CotisationDsn::adhesion`, `Organismes::est_de` ; `place_de`).
/// La norme ne numerote pas ces identifiants : « Cet identifiant technique est interne au message et doit être unique
/// pour chacune des affiliations du salarié concerné. [...] il permet de faire le lien avec la ou les bases assujetties
/// déclarées, via la rubrique "Identifiant technique Affiliation - S21.G00.78.005" » (cahier technique DSN 2026.1,
/// `atelier/reference/norme-dsn/texte/bloc-S21.G00.70.txt`, l. 77-80) : le moteur suit le bareme de l'annee, ou en 2025
/// INTERBRANCHE est a 202, et en 2026 Thalie Sante (TSINTERMITTENTS) a 202 et INTERBRANCHE a 203. Une reference que le
/// bareme ne place pas, une cotisation nommee sans affectation, deux affectations : un defaut du logiciel.
fn place_parmi<'a>(lignes: impl Iterator<Item = &'a CotisationDsn>, orgs: &Organismes, reference: &ReferenceDAdhesion, annee: Annee) -> R<PlaceDAffiliation> {
    let qui = format!("Adhésion {} (S21.G00.70.013)", reference);
    let defaut = |phrase: String| socle::echec::erreur(socle::echec::Classe::DefautDuLogiciel, format!(socle::du_logiciel!("{}."), phrase));
    let mut lue: Option<PlaceDAffiliation> = None;
    for c in lignes {
        let Some(adhesion) = c.adhesion.as_ref().filter(|a| orgs.est_de(reference, a)) else { continue };
        let Some(a) = &c.affectation else {
            return Err(defaut(format!("{} : le barème {} nomme son adhésion ({}) sur une cotisation {} sans affectation", qui, annee, adhesion, c.bloc78)));
        };
        let place = place_de(a).map_err(|e| e.faute(a, &qui, &format!(" d'une base {} du barème {}", c.bloc78, annee)))?;
        match lue {
            Some(deja) if deja != place => return Err(defaut(format!("{} : le barème {} lui donne deux affectations", qui, annee))),
            _ => lue = Some(place),
        }
    }
    lue.ok_or_else(|| {
        defaut(format!(
            "{} : le barème {} ne lui donne aucune affectation (aucune de ses cotisations ne la nomme), et la DSN n'invente pas \
l'identifiant de son affiliation (S21.G00.70.012)",
            qui, annee
        ))
    })
}

/// LA PLACE D'UNE REFERENCE POUR UNE PAIE, lue a ce seul endroit, la ou elle s'ecrit (70.012) : celle que `placer` a
/// comptee a une contribution du mois que la section du contrat porte ; sinon celle que la pile de bareme de la paie
/// (`bareme_de` : statut, nature, categorie, convention appliques) donne a son adhesion (`place_parmi`).
fn place_de_la_reference(p: &Paie, bar: &BaremeDuMois, orgs: &Organismes, reference: &ReferenceDAdhesion) -> R<PlaceDAffiliation> {
    let section = p.engagement.nat()?.section_des_organismes();
    if let Some(place) = bar.contributions_du_mois.iter().filter(|c| c.reference == *reference).find_map(|c| c.natures.get(&section)) {
        return Ok(*place);
    }
    let pile = bareme_de(p, bar)?;
    place_parmi(pile.cotisations_dsn.iter(), orgs, reference, pile.annee)
}

/// LES COTISATIONS QUE LE BAREME DU MOIS PEUT EMPILER SUR LA PILE D'UNE PAIE (`bareme::bareme_applique`) : son corps, ses
/// statuts, ses natures (et la cotisation de leur CPF-CDD, `bareme_cpf_cdd`), ce que ses categories ajoutent
/// (`par_categorie`, `cotisations_ajoutees`, et leurs statuts) et ce qu'ajoute le chomage hors des annexes
/// (`bareme_chomage_hors_des_annexes`). La pile du mois est celle que la compagnie lit, la couche de SA convention deja
/// fondue (`contexte::fondre_la_convention` : ses categories et leurs statuts entrent dans `par_categorie`) ; la section
/// `par_convention` garde les couches brutes de toutes les conventions, et n'est pas lue. Les autres couches n'ajoutent
/// aucune cotisation : `par_organisation_patronale` ne porte que la retraite de la tranche 1, `par_caisse_conges` ne fait
/// que retirer, ou rendre celles du corps (`du_corps`). Ce que les couches modifient d'une cotisation (`CotisationModifiee`) ne touche ni son adhesion ni son
/// affectation : la pile d'une paie ne porte une adhesion qu'avec l'affectation qu'elle a ici.
fn cotisations_du_bareme(bar: &Pile) -> impl Iterator<Item = &CotisationDsn> {
    let categories = bar.par_categorie.values().flat_map(|c| {
        c.cotisations_ajoutees.iter().flatten().chain(c.par_statut.iter().flat_map(|s| s.values()).flat_map(|s| s.cotisations_ajoutees.iter().flatten()))
    });
    bar.cotisations_dsn
        .iter()
        .chain(bar.par_statut.values().filter_map(|c| c.cotisations_dsn.as_ref()).flatten())
        .chain(bar.par_nature.values().filter_map(|c| c.cotisations_dsn.as_ref()).flatten())
        .chain(bar.par_nature.values().filter_map(|c| c.cpf_cdd.as_ref()).map(|c| &c.cotisation_dsn))
        .chain(categories)
        .chain(bar.chomage_hors_des_annexes.iter().flat_map(|c| c.cotisations_dsn_ajoutees.iter()))
}

/// Les places que les adhesions d'une section prennent pendant le mois : jusqu'a la derniere en vigueur ; une
/// contribution prend la suivante. `placer` travaille au mois, pour toutes les paies de la section : il lit la place de
/// chaque adhesion dans les cotisations que le bareme du mois peut empiler (`cotisations_du_bareme`), la meme que la pile
/// de chacune de ces paies lui donne (`place_de_la_reference`), puisqu'une adhesion n'a qu'une affectation au bareme
/// (`place_parmi` refuse sinon).
fn places_des_adhesions_du_mois(bar: &Pile, orgs: &Organismes, sec: &droit::organismes::Rattachement, mois: Mois) -> R<usize> {
    let periode = Periode::du_mois(mois);
    let mut prises = 0;
    for r in sec.references.iter().filter(|r| orgs.adhesion_en_vigueur(r, &periode)) {
        prises = prises.max(place_parmi(cotisations_du_bareme(bar), orgs, r, bar.annee)?.0 + 1);
    }
    Ok(prises)
}

/// UNE CONTRIBUTION DU MOIS A PLACER (`placer`) : ce qu'elle sera (`ContributionDuMois`), sans ses places, et ce que le
/// refus d'une place dit d'elle (« la CASC-SVP », « le FNAS »).
struct AContribuer {
    nom: String,
    reference: ReferenceDAdhesion,
    cle: droit::organismes::CleDeContrat,
    libelle: droit::organismes::ReferenceDeContrat,
    lignes: Vec<IdDeCotisation>,
}

/// LES PLACES DES CONTRIBUTIONS DU MOIS, comptees a ce seul endroit : sous chaque section qui ne porte pas deja son
/// adhesion, une contribution prend la place qui suit les adhesions de la section en vigueur pendant le mois
/// (`places_des_adhesions_du_mois`, au bareme du mois `bar`) et les contributions placees avant elle, dans l'ordre de
/// `a_placer` ; un contrat n'en a que `places` (`places_par_contrat`). Deux blocs 70 d'un contrat ne prennent ainsi
/// jamais la meme place.
fn placer(bar: &Pile, orgs: &Organismes, mois: Mois, a_placer: Vec<AContribuer>, places: usize) -> R<Vec<ContributionDuMois>> {
    let mut deja: HashMap<droit::natures::Paie, usize> = HashMap::new();
    let mut out = Vec::with_capacity(a_placer.len());
    for c in a_placer {
        let mut natures = std::collections::BTreeMap::new();
        for (n, sec) in orgs.par_nature.natures() {
            if sec.references.is_empty() || sec.references.contains(&c.reference) {
                continue;
            }
            let occupees = places_des_adhesions_du_mois(bar, orgs, sec, mois)? + *deja.entry(n).or_insert(0);
            if occupees >= places {
                return Err(refus!(
                    "Contrat '{}' : {} adhésions déjà, plus de place pour {} ({} identifiants d'affiliation par \
contrat). Rien n'est écrit.",
                    n.population(),
                    occupees,
                    c.nom,
                    places
                ));
            }
            natures.insert(n, PlaceDAffiliation::apres(occupees));
            *deja.entry(n).or_insert(0) += 1;
        }
        out.push(ContributionDuMois { reference: c.reference, cle: c.cle, libelle: c.libelle, lignes: c.lignes, natures });
    }
    Ok(out)
}

/// `casc_svp` : la CASC-SVP de ce mois, a placer (`placer`), ou `None`.
fn casc_svp(ctx: &Contexte, ent: &ChampsEntreprise, orgs: &Organismes, mois: Mois) -> R<Option<AContribuer>> {
    let base = droit::adhesions::casc_svp_base()?;
    if ent.idcc.dite() != Some(&base.idcc) || mois < base.dsn.depuis.mois_civil() {
        return Ok(None);
    }
    let (an, eff) = (mois.annee(), ctx.effectif()?);
    if bareme::casc_exemptee(ent, eff.cinquante(an)?.as_ref(), eff.cse(an)?.as_ref()) {
        return Ok(None);
    }
    if crate::casc::mois_regularises(ctx)?.contains(&mois) {
        return Ok(None);
    }
    let contrat = &base.dsn.contrat;
    let adh = match orgs.adhesion_du_contrat(contrat) {
        Some(a) => a,
        None => {
            return Err(refus!(
                "Convention 3090 : la CASC-SVP se déclare en DSN depuis janvier 2025, et les organismes lus n'ont pas \
l'adhésion {} que le logiciel compose pour une compagnie de la 3090 qui y contribue. Rien n'est écrit.",
                contrat
            ))
        }
    };
    Ok(Some(AContribuer { nom: "la CASC-SVP".to_string(), reference: adh.reference.clone(), cle: adh.cle.clone(), libelle: adh.libelle.clone(), lignes: base.dsn.lignes_bulletin.clone() }))
}


/// `contributions_dsn` : les contributions declarees sous une adhesion Audiens, la CASC-SVP d'abord, chacune a sa place
/// (`placer`).
/// La compagnie est celle que le bareme du mois lit (`BaremeDuMois::entreprise`), comme `places_par_contrat`.
fn contributions_dsn(ctx: &Contexte, orgs: &Organismes, mois: Mois, bar: &BaremeDuMois) -> R<Vec<ContributionDuMois>> {
    let ent = &bar.entreprise.fiche;
    let mut a_placer = Vec::new();
    if let Some(c) = casc_svp(ctx, ent, orgs, mois)? {
        a_placer.push(c);
    }
    // Les contributions que la compagnie doit (`bareme::contributions_dues`), comme ses contrats attendus
    // (`organismes::attendus`) : celle qu'on ne sait pas encore due se refuse, avec ce qui manque.
    let dsn = bar.contributions_dsn.iter().flatten().cloned().collect::<Vec<_>>();
    let conventionnelles = bar.contributions_conventionnelles.iter().flatten().cloned().collect::<Vec<_>>();
    let dues = droit::bareme::contributions_dues(&dsn, &conventionnelles, Ok(&bar.entreprise));
    for (spec, inconnue) in dues.into_iter().filter(|(c, _)| mois >= c.en_dsn_depuis) {
        if let Some(e) = inconnue {
            return Err(e);
        }
        let nom = spec.contribution.clone();
        let adh = match orgs.adhesion_de_la_contribution(&nom) {
            Some(a) => a,
            None => {
                return Err(refus!(
                    "Convention {} : le {} se déclare en DSN depuis {}, sous une adhésion Audiens, et les organismes \
du mois n'ont pas l'adhésion de cette contribution, que le logiciel compose depuis le barème. Rien n'est écrit.",
                    ent.idcc.exigee(&ent, droit::fiche::CaseEntreprise::Idcc)?,
                    nom,
                    spec.en_dsn_depuis
                ))
            }
        };
        a_placer.push(AContribuer { nom: format!("le {}", nom), reference: adh.reference.clone(), cle: adh.cle.clone(), libelle: adh.libelle.clone(), lignes: spec.lignes.clone() });
    }
    placer(bar, orgs, mois, a_placer, places_par_contrat(bar)?)
}

// ------------------------------------------------------------ les blocs

/// La rubrique est-elle admise pour cette nature dans le tableau des usages de la version du fichier ?
pub fn usage_admet(f: &Fichier, rubrique: RubriqueDeLaNorme, nature_dsn: NatureDeLaDeclaration) -> R<bool> {
    f.norme()?.admet(rubrique, nature_dsn)
}

/// LA LICENCE D'ENTREPRENEUR DE SPECTACLES d'un contrat (S21.G00.40.049). « La licence est obligatoire pour toute
/// structure [...] dont l'activite principale est la production ou la diffusion de spectacle ou l'exploitation de lieu de
/// spectacle, a partir de 7 representations annuelles si l'activite principale de l'entreprise n'est pas d'organiser des
/// spectacles » ; « en l'absence de licence spectacle, cette rubrique doit etre renseignee par la reference portee sur le
/// recepisse » (cahier technique 2027.1.1, `norme-dsn/texte-2027/bloc-S21.G00.40.txt` l. 1418-1426 ; la meme phrase en
/// 2026.1, `texte/bloc-S21.G00.40.txt` l. 1367-1375). Ecrite quand la compagnie en a une ; sans elle, la DSN refuse
/// QUAND ELLE EST EXIGEE (`demarrage::licence_exigee`, que « Pour demarrer » lit aussi : la convention, ou un contrat de
/// spectacle, `spectacle`, dans une convention ou la case se montre) et ne l'ecrit pas sinon : une production
/// audiovisuelle n'en a pas, ni un lieu en 1790 qui n'engage pour aucun spectacle. Une valeur vide ne s'ecrit
/// jamais : `X [1,100]`.
fn licence_du_contrat(f: &mut Fichier, nature_dsn: NatureDeLaDeclaration, ent: &ChampsEntreprise, spectacle: bool) -> R<()> {
    let licence = ent.licence_spectacle.ecrite(&ent, droit::fiche::CaseEntreprise::LicenceSpectacle)?.to_string();
    if !licence.trim().is_empty() {
        return si_admise(f, nature_dsn, droit::rubrique!("S21.G00.40.049"), Some(licence));
    }
    if crate::demarrage::licence_exigee(ent, spectacle)? && usage_admet(f, droit::rubrique!("S21.G00.40.049"), nature_dsn)? {
        return Err(droit::fiche::CaseARemplir::de_l_entreprise(droit::fiche::CaseEntreprise::LicenceSpectacle).refus(
            socle::echec::Classe::CaseExigee,
            socle::mots!("Il manque la licence d'entrepreneur de spectacles (le numéro attribué par la DRAC, ou la référence du récépissé de déclaration). L'entrepreneur de spectacles vivants la déclare dans chaque contrat (S21.G00.40.049). Rien n'est écrit."),
        ));
    }
    Ok(())
}

fn si_admise(f: &mut Fichier, nature_dsn: NatureDeLaDeclaration, rubrique: RubriqueDeLaNorme, valeur: Option<String>) -> R<()> {
    if usage_admet(f, rubrique, nature_dsn)? {
        f.add_opt(rubrique, valeur)?;
    }
    Ok(())
}

fn motif_recours(p: &Paie, nat: &Nature) -> R<droit::natures::MotifDeRecours> {
    let e = &p.engagement;
    match e.motif_recours {
        Some(m) => Ok(m),
        None => Err(refus!(
            "Dites pourquoi ce CDD est conclu (« Motif du CDD », sur la carte de l'engagement) : {} ({}) n'en dit pas le motif.\n\
C'est le motif qui rend le contrat licite (remplacement d'un salarié, accroissement \
temporaire d'activité, emploi saisonnier…), et la DSN le déclare.",
            engagement::numeros::le_contrat(e.numero.as_ref(), &e.salarie),
            nat.libelle
        ).selon(&droit::avis::textes()?.motif_d_un_cdd)),
    }
}

fn motif_rupture(p: &Paie, nat: &Nature) -> R<MotifDeRupture> {
    let e = &p.engagement;
    if let Some(m) = e.motif_rupture {
        // CCH-11 de S21.G00.62.002 : un motif que la nature n'admet pas ne s'ecrit pas.
        if let Some(refus) = nat.motif_rupture_refuse(m, e.en_apprentissage()?, e.numero_declare()?)? {
            return Err(refus);
        }
        return Ok(m);
    }
    if let Some(d) = nat.motif_rupture_par_defaut() {
        return Ok(d);
    }
    let connus: Vec<String> = nat
        .motifs_rupture(e.en_apprentissage()?)
        .iter()
        .map(|m| format!("{} ({})", m.code, m.libelle))
        .collect();
    Err(socle::echec::cle(socle::mots!(
        "Contrat {} ({}) : il se termine le {}, et le motif de la rupture (S21.G00.62.002) n'est pas dit. Un {} ne \
finit pas tout seul, et le motif commande les droits du salarié à l'assurance chômage : il se saisit. Motifs : {}.",
        e.numero_declare()?,
        nat.libelle,
        e.contrat().fin().iter().map(|f| f.jjmmaaaa()).collect::<String>(),
        nat.libelle,
        connus.join(", ")
    ), "motif_rupture"))
}


/// La quotite ecrite dans la DSN (`norme::quantite`), dans son unite.
fn quotite_ecrite(q: droit::natures::QuotiteDuContrat) -> String {
    use droit::natures::QuotiteDuContrat as Q;
    match q {
        Q::Heures(h) => norme::quantite(h),
        Q::Jours(j) => norme::quantite(j),
    }
}

/// « Prenom NOM » d'une fiche, a defaut sa cle : qui une phrase de refus designe.
fn qui_fiche(s: &droit::fiche::ChampsSalarie, cle: &IdSalarie) -> String {
    match (s.prenom.portee(), s.nom.portee()) {
        (Some(prenom), Some(nom)) => format!("{} {}", prenom, nom),
        (Some(un), None) | (None, Some(un)) => un.to_string(),
        (None, None) => cle.to_string(),
    }
}

/// « Prenom NOM, contrat <numero> » : qui une phrase de refus du bloc 40 designe.
fn qui_contrat(p: &Paie) -> String {
    let nom = qui_fiche(&p.salarie, &cle_salarie(p));
    match &p.engagement.numero {
        Some(n) => format!("{}, contrat {}", nom, n),
        None => format!("{}, contrat sans numéro", nom),
    }
}

/// `S21.G00.86.003` d'une DSN mensuelle : l'anciennete dans l'entreprise (type 07, en jours), « connue a la fin de la
/// periode mensuelle declaree », jamais zero (cahier technique 2026.1, p. 322, `norme-dsn/texte/bloc-S21.G00.86.txt`,
/// l. 104-115). Elle part de `date_anciennete` de la fiche, l'embauche : le premier jour du premier contrat du salarie (la
/// paie la lit ainsi, `calcul::fiche_de_l_engagement` ; l'import la pose au premier contrat lu), et que les gens peuvent
/// changer. Une fiche qui ne la porte pas ne dit pas ce jour : elle refuse. Une date apres la fin du mois donnerait zero
/// ou moins, que la CCH-12 interdit : elle refuse aussi.
pub fn anciennete_du_mois(s: &droit::fiche::ChampsSalarie, cle: &IdSalarie, fin_m: &Jour) -> R<Duree<EnJours>> {
    let case = || droit::fiche::CaseARemplir::du_salarie(cle, &qui_fiche(s, cle), droit::fiche::CaseSalarie::DateAnciennete);
    let Some(depuis) = s.date_anciennete.dite().copied() else {
        return Err(case().manque());
    };
    let jours = Anciennete::en_jours(&depuis, fin_m);
    if jours.nulle() {
        return Err(case().refus(socle::echec::Classe::Manque, socle::mots!(
            "{} : sa fiche dit « Dans la compagnie depuis » le {}, après la fin du mois déclaré ({}). La corriger : le jour où la \
personne est entrée dans la compagnie.",
            qui_fiche(s, cle),
            depuis.jj_mm_aaaa(),
            fin_m.jj_mm_aaaa()
        )));
    }
    Ok(jours)
}

/// `S21.G00.40.002` (statut conventionnel) et `S21.G00.40.003` (statut categoriel retraite complementaire) d'un
/// contrat. Cahier technique DSN 2026.1, p. 182-183 (`atelier/reference/norme-dsn/texte/bloc-S21.G00.40.txt`, l. 133-198).
///
/// Ils se LISENT, jamais ne se devinent (regle 1) : d'abord la fiche telle que l'engagement l'a faite (`emploi_de` :
/// le metier choisi sur la ligne les a resolus, sinon la fiche les porte) ; a defaut, le metier de la fiche s'il est
/// au CATALOGUE (`emplois-base.json`), par la meme regle que `emplois::resoudre`. Un metier hors catalogue (la
/// nomenclature France Travail seule) ne dit rien du classement : 05 et 04 ne se posent pas par
/// defaut, ce serait faux pour un ouvrier (07), un employe (06), un cadre (04 / 01).
///
/// Un metier cadre au catalogue, sur une fiche qui ne dit pas cadre ou non cadre, refuse aussi : la paie s'est
/// calculee non cadre (`bareme::est_cadre` ne lit que la fiche), le catalogue dit cadre, et ni 01 ni 04 ne se lit.
///
/// La CCH-11 (p. 182, l. 156-160 : 40.003 = 01 => 40.002 dans 03, 04 ou 08) est un controle bloquant : verifiee ici,
/// avant de produire.
///
/// `idcc` : la convention du contrat (S21.G00.40.017) ; le metier s'y lit au niveau que l'engagement dit (sa carte).
pub fn statuts_du_contrat(p: &Paie, idcc: Option<&droit::fiche::Idcc>) -> R<(droit::fiche::StatutConventionnel, droit::fiche::StatutCategorielRc)> {
    use droit::fiche::{StatutCategorielRc as Rc, StatutConventionnel as Sc};
    let s = &p.salarie;
    let niveau = p.engagement.niveau.as_ref();
    let code = s.code_emploi_ft.dite();
    // Le metier de la paie (`SalarieDuContrat::metier_de_la_paie`), au catalogue.
    let m = s.metier_de_la_paie()?.filter(|m| m.au_catalogue().is_some());
    // Ce qui manque quand le catalogue ne dit rien du metier.
    let metier_dit = || match code {
        Some(c) => format!("son métier ({}) n'est pas au catalogue des métiers", c),
        None => "la fiche n'a pas de métier (code emploi)".to_string(),
    };
    // Un stagiaire n'a pas de retraite complementaire (40.003 = 99, ecrit par sa nature) : un metier cadre au catalogue ne lui
    // demande pas « Cadre ou non cadre », il le classe en 40.002.
    let stage = p.engagement.nat()?.stage();
    // Ce qui manque se remplit la ou le refus se lit.
    let cle = cle_salarie(p);
    let case_de = |case: droit::fiche::CaseSalarie| droit::fiche::CaseARemplir::du_salarie(&cle, &qui_fiche(s, &cle), case);
    let (rc_vide, sc_vide) = (|| case_de(droit::fiche::CaseSalarie::StatutCategorielRc), || case_de(droit::fiche::CaseSalarie::StatutConventionnel));
    const MANQUE: socle::echec::Classe = socle::echec::Classe::Manque;
    let rc = match (droit::emplois::cadre_du_contrat(&s.champs, m.as_ref(), idcc, niveau)?, &m) {
        (Some(rc), _) => rc,
        (None, Some(_)) if stage => Rc::Cadre,
        (None, Some(m)) => {
            return Err(rc_vide().refus(MANQUE, socle::mots!(
                "{} : le métier {} est cadre au catalogue, et sa paie s'est calculée non cadre. Dire « Cadre ou non cadre » sur sa \
fiche ; cadre, refaire sa paie.",
                qui_contrat(p),
                m.libelle()
            )))
        }
        (None, None) => {
            let (cases, aussi) = if s.statut_conventionnel.dite().is_none() {
                (rc_vide().et(sc_vide()), " et « Classement conventionnel (DSN) »")
            } else {
                (rc_vide(), "")
            };
            return Err(cases.refus(MANQUE, socle::mots!(
                "{} : {}. Le choisir dans la liste des métiers, ou dire « Cadre ou non cadre »{} sur sa fiche.",
                qui_contrat(p),
                metier_dit(),
                aussi
            )));
        }
    };
    let sc = match s.statut_conventionnel.dite().copied() {
        Some(sc) => Some(sc),
        None => match (m.as_ref(), rc) {
            (Some(_), Rc::Cadre) => Some(Sc::Cadre04),
            (Some(m), Rc::NonCadre) => m.statut_non_cadre(idcc, niveau)?,
            _ => None,
        },
    };
    let Some(sc) = sc else {
        let raison = match &m {
            Some(m) => format!("le métier {} ne le dit pas pour le statut {}", m.code, rc),
            None => metier_dit(),
        };
        return Err(sc_vide().refus(MANQUE, socle::mots!(
            "{} : dire « Classement conventionnel (DSN) » sur sa fiche ({}).",
            qui_contrat(p),
            raison
        )));
    };
    // 08 n'est pas un classement que la fiche porte (`StatutConventionnel`) : un cadre n'y a que 03 ou 04.
    if rc == Rc::Cadre && !stage && !matches!(sc, Sc::Cadre03 | Sc::Cadre04) {
        return Err(sc_vide().et(rc_vide()).refus(MANQUE, socle::mots!(
            "{} : sa fiche le dit cadre, et son classement « {} » n'est pas celui d'un cadre : la DSN serait rejetée. Corriger \
« Classement conventionnel (DSN) » (03 ou 04) ou « Cadre ou non cadre » sur sa fiche.",
            qui_contrat(p),
            sc
        )));
    }
    Ok((sc, rc))
}

/// CE QUE LE BLOC D'UN CONTRAT LIT DE LA COMPAGNIE : sa fiche (l'Alsace-Moselle du salarie, ses affiliations), les
/// contributions du mois que son bloc 70 rattache (`affiliations`), et le bareme du mois (`bar_du`) la ou la declaration
/// ecrit ce qu'il porte : le taux AT/MP (40.040, 40.043) et la place d'une affiliation (70.012). Le bareme et les
/// contributions du mois sont un seul fait (`BaremeDeLaDeclaration`) : les contributions sont celles du bareme du mois
/// du contrat, et l'amorcage, qui ne lit pas de bareme, n'en rattache aucune.
pub struct CompagnieDuContrat<'a> {
    pub fiche: &'a ChampsEntreprise,
    effectifs: &'a droit::contexte::EffectifsParAnnee,
    bareme: BaremeDeLaDeclaration<'a>,
}

/// LE BAREME QUE LA DECLARATION DONNE AU BLOC D'UN CONTRAT (`CompagnieDuContrat`) : celui du mois (`DuMois`), ou aucun
/// dans un amorcage (`Amorcage`, nature 08 : ni 40.043 ni 70.012 n'y sont admis, `usages-dsn-base.json`). Un amorcage
/// ne rattache aucune contribution du mois : elles se rattachent aux paies d'un mois qu'il ne declare pas
/// (`amorcage::generer`).
enum BaremeDeLaDeclaration<'a> {
    DuMois(BaremeDuContrat<'a>),
    Amorcage,
}

/// LE BAREME QUE LIT LE BLOC D'UN CONTRAT (`CompagnieDuContrat`) : celui du mois du contrat (`bar_du`), et les `places`
/// d'affiliation qu'un contrat se reserve sous l'individu (`places_par_contrat`). Les places sont celles du mois declare,
/// les memes pour tous les contrats de l'individu, payes ce mois ou ajoutes par une regularisation : l'identifiant d'une
/// affiliation (70.012) est « unique pour chacune des affiliations du salarié » (`texte/bloc-S21.G00.70.txt`, l. 77-80),
/// et deux contrats lus a deux nombres de places se chevaucheraient.
pub struct BaremeDuContrat<'a> {
    pub du_mois: &'a BaremeDuMois,
    pub places: usize,
}

impl<'a> CompagnieDuContrat<'a> {
    /// La compagnie telle que le bareme du mois `bar` du contrat la lit, ce bareme, ses contributions du mois, et les
    /// `places` du mois declare (`places_par_contrat` de son bareme).
    pub fn du_mois(bar: &'a BaremeDuMois, places: usize) -> CompagnieDuContrat<'a> {
        CompagnieDuContrat { fiche: &bar.entreprise.fiche, effectifs: &bar.entreprise.effectifs, bareme: BaremeDeLaDeclaration::DuMois(BaremeDuContrat { du_mois: bar, places }) }
    }

    /// La compagnie telle qu'un amorcage la lit : sa fiche et ses effectifs, sans bareme ni contribution du mois.
    pub fn amorcage(fiche: &'a ChampsEntreprise, effectifs: &'a droit::contexte::EffectifsParAnnee) -> CompagnieDuContrat<'a> {
        CompagnieDuContrat { fiche, effectifs, bareme: BaremeDeLaDeclaration::Amorcage }
    }

    /// Les contributions du mois que le bloc 70 du contrat rattache (`affiliations`) : celles du bareme du mois ; aucune
    /// dans un amorcage.
    pub fn contributions(&self) -> &'a [ContributionDuMois] {
        match &self.bareme {
            BaremeDeLaDeclaration::DuMois(b) => &b.du_mois.contributions_du_mois,
            BaremeDeLaDeclaration::Amorcage => &[],
        }
    }

    /// Le bareme, que la rubrique `rubrique` admise dans cette declaration lit : sans lui, un defaut du logiciel.
    fn bareme_pour(&self, rubrique: RubriqueDeLaNorme) -> R<&BaremeDuContrat<'a>> {
        match &self.bareme {
            BaremeDeLaDeclaration::DuMois(b) => Ok(b),
            BaremeDeLaDeclaration::Amorcage => Err(socle::echec::erreur(
                socle::echec::Classe::DefautDuLogiciel,
                format!(socle::du_logiciel!("La déclaration admet {} et son contrat s'écrit sans le barème du mois."), rubrique),
            )),
        }
    }
}

/// CE QUE LES BLOCS D'UN CONTRAT DISENT DE SA FIN (S21.G00.62) : rien, ou la fin d'un contrat qui finit dans son mois, et si
/// l'affiliation du salarie continue apres elle (`affiliation_continue`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FinDeclaree {
    Tue,
    Dite { affiliation_continue: bool },
}

impl FinDeclaree {
    /// Celle du contrat de `p`, dite.
    pub(crate) fn dite(compagnie: &VariablesDeLaCompagnie, p: &Paie) -> R<FinDeclaree> {
        Ok(FinDeclaree::Dite { affiliation_continue: affiliation_continue(compagnie, p)? })
    }
}

/// UN SALARIE DONT LE CONTRAT FINIT AVEC LE MOIS ET QUI EN COMMENCE UN AUTRE LE LENDEMAIN reste affilie au contrat collectif
/// de la compagnie : sans cette information, l'organisme « procèdera à tort à une radiation de l'assuré » (foire aux
/// questions des organismes complementaires, cas 1 et 2,
/// `faq-dsn-organismes-complementaires/net-entreprises-faq-dsn-oc-declarants-v4-202310.txt`, l. 1107-1121). Les deux
/// contrats l'affilient aux organismes des permanents (`caisse_conges::affilie_comme_permanent`) : un contrat d'usage l'affilie a ceux
/// de sa branche.
fn affiliation_continue(compagnie: &VariablesDeLaCompagnie, p: &Paie) -> R<bool> {
    let e = &p.engagement;
    let Some(fin) = e.contrat().fin().filter(|f| *f == f.mois_civil().dernier_jour()) else { return Ok(false) };
    if !droit::caisse_conges::affilie_comme_permanent(&*e.nat()?) {
        return Ok(false);
    }
    compagnie.une_affiliation_de_permanent_commence(&p.salarie.id, fin.lendemain()?)
}

/// Les blocs 40 a 71 d'un contrat. `emplois` : le code emplois multiples (`40.036`) du contrat,
/// que `emplois_multiples` tire des autres contrats de la periode.
pub fn bloc_contrat(
    f: &mut Fichier, p: &Paie, ent: &ChampsEntreprise, orgs: &Organismes, rang: RangDuContrat, compagnie: &CompagnieDuContrat, fin_de_contrat: FinDeclaree,
    arrets: &[&Arret], nature_dsn: NatureDeLaDeclaration, emplois: &str,
) -> R<()> {
    blocs_du_contrat(f, p, ent, orgs, rang, compagnie, fin_de_contrat, arrets, nature_dsn, None, emplois, &p.engagement.suspensions)
}

/// Les blocs d'un contrat avec `fin_fctu` : la fin du contrat d'un signalement de
/// fin de contrat (blocs 62 et 63, `fctu::bloc_62_63`) a la place de celle
/// d'une mensuelle.
pub fn bloc_contrat_fctu(
    f: &mut Fichier, p: &Paie, ent: &ChampsEntreprise, orgs: &Organismes, rang: RangDuContrat, compagnie: &CompagnieDuContrat, fin_de_contrat: FinDeclaree,
    arrets: &[&Arret], nature_dsn: NatureDeLaDeclaration, fin_fctu: Option<&crate::fctu::FinDeContrat>, emplois: &str,
) -> R<()> {
    blocs_du_contrat(f, p, ent, orgs, rang, compagnie, fin_de_contrat, arrets, nature_dsn, fin_fctu, emplois, &p.engagement.suspensions)
}

/// Les blocs 40 a 71 d'un contrat, avec ses blocs 65 `suspensions` : ceux de son engagement, et dans la mensuelle ceux
/// qu'elle reporte (`suspensions_declarees`).
#[allow(clippy::too_many_arguments)]
fn blocs_du_contrat(
    f: &mut Fichier, p: &Paie, ent: &ChampsEntreprise, orgs: &Organismes, rang: RangDuContrat, compagnie: &CompagnieDuContrat, fin_de_contrat: FinDeclaree,
    arrets: &[&Arret], nature_dsn: NatureDeLaDeclaration, fin_fctu: Option<&crate::fctu::FinDeContrat>, emplois: &str,
    suspensions: &[engagement::imprevus::Suspension],
) -> R<()> {
    let e = &p.engagement;
    let s = &p.salarie;
    let nat = e.nat()?;
    let ecrit_atmp = usage_admet(f, droit::rubrique!("S21.G00.40.043"), nature_dsn)?;
    let bar_atmp = if ecrit_atmp { Some(compagnie.bareme_pour(droit::rubrique!("S21.G00.40.043"))?.du_mois) } else { None };
    let atmp = bar_atmp.and_then(|b| b.taux_atmp.as_ref());
    // SIG-11 : sous le code risque 999ZZ (pas encore de notification), le taux (40.043) est interdit ; sous tout autre
    // code, il est obligatoire (`norme-dsn/texte/bloc-S21.G00.40.txt`, l. 1309-1313).
    let code_risque = atmp.and_then(|a| a.code_risque.clone());
    let valeur_atmp = atmp.and_then(|a| a.valeur).filter(|v| !v.est_nul());
    let sans_notification = code_risque.as_ref() == Some(&bareme::SANS_NOTIFICATION);
    // Le code risque (40.040) et le taux (40.043, sauf sans notification) que le contrat declare.
    let atmp_ecrit: Option<(String, Option<Taux>)> = match (bar_atmp, code_risque, valeur_atmp) {
        (None, _, _) => None,
        (Some(_), Some(c), _) if sans_notification => Some((c.to_string(), None)),
        (Some(_), Some(c), Some(v)) => Some((c.to_string(), Some(v))),
        (Some(bar), _, _) => {
            return Err(socle::echec::cle(socle::mots!(
                "Barème {} : le taux AT/MP manque (sa valeur et son code risque). C'est le taux AT/MP notifié à l'établissement, \
déclaré en S21.G00.40.043 ; il ne se devine pas.",
                bar.annee
            ), "taux_atmp"))
        }
    };
    // Les statuts se lisent, ou refusent (`statuts_du_contrat`), avant qu'une ligne du contrat soit ecrite.
    let metier_de_la_paie = p.salarie.metier_de_la_paie()?;
    let idcc_du_contrat = ent.idcc.dite().map(|i| engagement::minima::idcc_du_contrat(i, p.spectacle.as_ref(), &p.salarie, metier_de_la_paie.as_ref())).transpose()?;
    let (statut_conventionnel, statut_categoriel_rc) = statuts_du_contrat(p, idcc_du_contrat.as_ref())?;
    f.add(droit::rubrique!("S21.G00.40.001"), e.contrat().debut().jjmmaaaa());
    f.add(droit::rubrique!("S21.G00.40.002"), statut_conventionnel.as_str());
    // Une nature sans retraite complementaire (un stage, « 99 - pas de retraite complémentaire ») le dit pour tous.
    match nat.code(droit::rubrique!("S21.G00.40.003")) {
        Some(fixe) => f.add(droit::rubrique!("S21.G00.40.003"), fixe),
        None => f.add(droit::rubrique!("S21.G00.40.003"), statut_categoriel_rc.as_str()),
    }
    f.add_case(droit::rubrique!("S21.G00.40.004"), &s.pcs_ese, &s, droit::fiche::CaseSalarie::PcsEse)?;
    // Le complement PCS-ESE : « 999SPT pour les emplois permanents du spectacle » (CCH-18, p. 185) quand la nature le
    // fixe (`contrats-base.json` : cdi, cdd) ; le contrat d'un intermittent (`droit::caisse_conges::intermittent` : un
    // CDDU, le CDD d'un artiste ou d'un technicien de la liste de l'annexe 8) declare le code de son metier dans la
    // nomenclature des emplois du spectacle, que France Travail Spectacle lit.
    let intermittent = droit::caisse_conges::intermittent(&nat, &p.salarie, &p.engagement.contrat().debut())?;
    let complement = match nat.code(droit::rubrique!("S21.G00.40.005")).filter(|c| !c.is_empty() && !intermittent) {
        Some(c) => droit::fiche::CodeEmploiFt::lire(&c)?,
        None => match &s.code_emploi_ft {
            Some(c) => c.clone(),
            None => return Err(p.salarie.a_remplir(droit::fiche::CaseSalarie::CodeEmploiFt).manque()),
        },
    };
    droit::emplois::CodeEmploi::declarable_le(&complement, e.contrat().debut())?;
    // Une PCS a qui la norme impose son complement (CCH-14, la 643a : `CodePcsEse::complements_de_la_norme`) ne prend
    // que lui, et le « 999SPT » d'un emploi permanent y est interdit : le metier de la paie dit lequel
    // (`FicheDuCatalogue::complement_pcs_ese`). Dans l'autre sens, ces complements sont interdits a toute autre PCS
    // (`CodeEmploiFt::reserve_par_la_norme`).
    let complement = match s.pcs_ese.as_ref().and_then(|pcs| pcs.complements_de_la_norme().map(|permis| (pcs, permis))) {
        None if complement.reserve_par_la_norme() => {
            return Err(refus!(
                "Contrat {} : le complément PCS-ESE {} ne se déclare qu'avec la PCS-ESE 643a, et la fiche du salarié ({}) dit {}. Corrigez le code emploi déclaré ou cette PCS-ESE.",
                e.numero_declare()?,
                complement.as_str(),
                droit::page!(Salaries),
                match s.pcs_ese.as_ref() {
                    Some(p) => p.to_string(),
                    None => "aucune PCS-ESE".to_string(),
                }
            ).selon(&droit::avis::textes()?.chauffeurs_et_coursiers))
        }
        None => complement,
        Some((_, permis)) if permis.contains(&complement) => complement,
        Some((pcs, permis)) => match metier_de_la_paie.as_ref().and_then(|m| m.au_catalogue()).and_then(|m| m.complement_pcs_ese.as_ref()).filter(|c| permis.contains(c)) {
            Some(c) => c.clone(),
            None => {
                return Err(refus!(
                    "Contrat {} : la PCS-ESE {} se déclare avec le complément {}, pas {}, et le métier de l'engagement ne dit pas lequel. Choisissez ce métier dans le catalogue (Chauffeur-coursier, Distributeur tracteur, afficheur), ou corrigez la PCS-ESE de la fiche du salarié ({}).",
                    e.numero_declare()?,
                    pcs,
                    permis.iter().map(|c| c.as_str()).collect::<Vec<_>>().join(" ou "),
                    complement.as_str(),
                    droit::page!(Salaries)
                ).selon(&droit::avis::textes()?.chauffeurs_et_coursiers))
            }
        },
    };
    f.add(droit::rubrique!("S21.G00.40.005"), complement.as_str());
    f.add_case(droit::rubrique!("S21.G00.40.006"), &s.emploi, &s, droit::fiche::CaseSalarie::Emploi)?;
    f.add_opt(droit::rubrique!("S21.G00.40.007"), nat.code(droit::rubrique!("S21.G00.40.007")))?;
    match e.alternance_en_cours()? {
        Some(a) => f.ecrire_code(a.dispositif(compagnie.effectifs.doit_la_taxe_d_un_apprenti(e.contrat().debut().annee())?))?,
        None => f.add_opt(droit::rubrique!("S21.G00.40.008"), nat.code(droit::rubrique!("S21.G00.40.008")))?,
    }
    f.add_opt(droit::rubrique!("S21.G00.40.009"), e.numero.clone())?;
    if !nat.duree_indeterminee || e.contrat().fin().is_some() {
        f.add_opt(droit::rubrique!("S21.G00.40.010"), e.contrat().fin().map(|j| j.jjmmaaaa()))?;
    }
    f.add(droit::rubrique!("S21.G00.40.011"), nat.unite_quotite());
    // La quotite dans l'unite que 40.011 vient d'ecrire, avec le plafond de la nature (`contrats-base.json`,
    // `unite_quotite.plafond`), qui vaut pour 40.012 comme pour 40.013 : CCH-12 du bloc 40 (journee, 31.00), CCH-13
    // (heure, 250.00) ; cahier technique 2026.1, p. 189.
    let quotite = e.quotite_plafonnee()?.au_centieme_au_pair();
    let depasse = |quoi: &str, q: droit::natures::QuotitePlafonnee| -> R<()> {
        // Ce que la DSN ecrit : la quotite a deux decimales, comparee au plafond de la nature, dans son unite.
        if !q.depasse() {
            return Ok(());
        }
        Err(refus!(
            "Contrat {} {} : {} de {}, et la DSN n'admet pas plus de {} en unité « {} ». À trancher avant de le déclarer.",
            e.numero_declare()?,
            match e.contrat().fin() {
                Some(j) => format!("du {} au {}", e.contrat().debut().jjmmaaaa(), j.jjmmaaaa()),
                None => format!("commence le {}, sans terme", e.contrat().debut().jjmmaaaa()),
            },
            quoi,
            quotite_ecrite(q.quotite()),
            quotite_ecrite(q.plafond()),
            nat.unite_quotite()
        )
        .selon(&droit::avis::textes()?.quotite_plafonnee))
    };
    depasse("quotité", quotite)?;
    match e.reference_plafonnee()? {
        Some(reference) => {
            let r = reference.au_centieme_au_pair();
            depasse("quotité de référence", r)?;
            f.add(droit::rubrique!("S21.G00.40.012"), quotite_ecrite(reference_declaree(f.norme()?, &nat, r.quotite())?))
        }
        None => return Err(socle::refus!("S21.G00.40.012 : la quotité de référence manque.")),
    }
    f.add(droit::rubrique!("S21.G00.40.013"), quotite_ecrite(quotite.quotite()));
    // La modalite que la nature fixe, sinon celle de l'engagement (`Engagement::modalite_temps_travail`).
    f.ecrire_code(e.modalite_temps_travail()?)?;
    if bareme::alsace_moselle(compagnie.fiche, &p.salarie) {
        f.add(droit::rubrique!("S21.G00.40.016"), "01");
    } else {
        f.add_opt(droit::rubrique!("S21.G00.40.016"), nat.code(droit::rubrique!("S21.G00.40.016")))?;
    }
    f.add(droit::rubrique!("S21.G00.40.017"), engagement::minima::idcc_du_contrat(ent.idcc.exigee(&ent, droit::fiche::CaseEntreprise::Idcc)?, p.spectacle.as_ref(), &p.salarie, metier_de_la_paie.as_ref())?.to_string());
    f.add_opt(droit::rubrique!("S21.G00.40.018"), nat.code(droit::rubrique!("S21.G00.40.018")))?;
    f.add_case(droit::rubrique!("S21.G00.40.019"), &ent.siret, &ent, droit::fiche::CaseEntreprise::Siret)?;
    f.add_opt(droit::rubrique!("S21.G00.40.020"), nat.code(droit::rubrique!("S21.G00.40.020")))?;
    if nat.ecrit(droit::natures::MotifDeRecours::RUBRIQUE) {
        let m = match nat.motif_recours_fixe() {
            Some(m) => m,
            None => motif_recours(p, &nat)?,
        };
        f.ecrire_code(m)?;
    }
    // « dans le cas ou les indemnites ne sont pas versees par l'employeur » (p. 195) : un contrat declare a la caisse
    // des Conges Spectacles (`caisse_conges::affilie`), et aucun autre -- ni un CDI, ni un contrat de douze mois ou plus.
    let caisse_conges = nat.ecrit(droit::rubrique!("S21.G00.40.022")) && p.declaree_a_la_caisse_des_conges()?;
    if caisse_conges {
        f.add(droit::rubrique!("S21.G00.40.022"), documents::conges_spectacles::code_dsn(ent)?);
    }
    // La deduction forfaitaire specifique que la fiche exerce (`calcul::deduction_forfaitaire`) : « Taux de deduction
    // forfaitaire specifique pour frais professionnels - S21.G00.40.023 », « Abattement pour frais professionnels applique
    // a la part de remuneration afferente a l'activite ouvrant droit a la deduction » (cahier technique 2026.1, p. 195,
    // `atelier/reference/norme-dsn/texte/bloc-S21.G00.40.txt` lignes 936-943 ; N [4,6], deux decimales).
    if let Some(d) = &p.deduction_forfaitaire {
        si_admise(f, nature_dsn, droit::rubrique!("S21.G00.40.023"), Some(norme::taux(d.taux, 2)))?;
    }
    for r in [droit::rubrique!("S21.G00.40.024"), droit::rubrique!("S21.G00.40.026")] {
        f.add_opt(r, nat.code(r))?;
    }
    // LES EMPLOIS MULTIPLES ne sont plus une constante de la nature : 02 quand le salarie tient plusieurs emplois
    // dans la periode de paie (p. 199, `emplois_multiples`).
    f.add(droit::rubrique!("S21.G00.40.036"), emplois);
    f.add_opt(droit::rubrique!("S21.G00.40.037"), nat.code(droit::rubrique!("S21.G00.40.037")))?;
    si_admise(f, nature_dsn, droit::rubrique!("S21.G00.40.039"), nat.code(droit::rubrique!("S21.G00.40.039")))?;
    if let Some((code, valeur)) = atmp_ecrit {
        si_admise(f, nature_dsn, droit::rubrique!("S21.G00.40.040"), Some(code))?;
        if let Some(v) = valeur {
            // Le taux s'ecrit dans la forme de la norme : sa porte.
            si_admise(f, nature_dsn, droit::rubrique!("S21.G00.40.043"), Some(norme::taux(v, 2)))?;
        }
    }
    // S21.G00.62.016 : seulement pour un contrat qui rattache le salarie a un contrat collectif (ses blocs 70).
    let maintien = match fin_de_contrat {
        FinDeclaree::Dite { affiliation_continue: true } if !affiliations_du_contrat(p, orgs, compagnie)?.is_empty() => Some("01"),
        FinDeclaree::Dite { .. } | FinDeclaree::Tue => None,
    };
    licence_du_contrat(f, nature_dsn, ent, nat.ecrit(droit::rubrique!("S21.G00.40.050")))?;
    // Le numero d'objet du spectacle : rubrique conditionnelle (usage « C », `norme-dsn/texte/tableaux-des-usages.txt`
    // l. 270), seulement AUTORISEE pour les natures 02 et 10 (CCH-11, `texte/bloc-S21.G00.40.txt` l. 1379-1388) ; une
    // rubrique conditionnelle qu'on n'a pas s'omet, elle ne s'ecrit pas a blanc (`texte/chapitre-3-structuration.txt`
    // l. 257-259). Utile, jamais exige : « Pour demarrer » le propose (`sinon` de `champs-base.json`).
    let objet = p.spectacle.as_ref().and_then(|s| s.numero_objet.dite()).map(|o| o.trim()).filter(|o| !o.is_empty());
    if let Some(objet) = objet.filter(|_| nat.ecrit(droit::rubrique!("S21.G00.40.050"))) {
        if usage_admet(f, droit::rubrique!("S21.G00.40.050"), nature_dsn)? {
            f.add(droit::rubrique!("S21.G00.40.050"), objet);
        }
    }
    si_admise(f, nature_dsn, droit::rubrique!("S21.G00.40.051"), nat.code(droit::rubrique!("S21.G00.40.051")))?;
    if let Some(b) = s.statut_boeth.dite() {
        si_admise(f, nature_dsn, droit::rubrique!("S21.G00.40.072"), Some(b.as_str().to_string()))?;
    }
    proratisation_du_plafond(f, p, nature_dsn)?;
    // S21.G00.40.086 (« Adhesion a une caisse de conges payes a titre obligatoire ») ne s'ecrit pas : « A ne pas
    // renseigner pour la version de norme P27V01 » (journal de maintenance 2027.1.2, evolution 17,
    // `atelier/reference/norme-dsn/dsn-journal-maintenance-2027.1.2-20260615.txt` l. 368-381), absente de P26V01. Le lot
    // V4b l'ecrivait sur le cahier 2027.1.1 ; `norme::verifier_les_valeurs` la refuse (`a_ne_pas_renseigner`).
    for a in arrets {
        bloc_60(f, a, nature_dsn, ent.banque.dite())?;
    }
    if let Some(fin) = fin_fctu {
        crate::fctu::bloc_62_63(f, fin, e, maintien)?;
    } else if fin_de_contrat != FinDeclaree::Tue
        // Un contrat fini avant le mois (un versement de rappels, `rappel::contrat_fini_au_mois`, qui garde sa fin, son
        // motif et son preavis) redeclare sa fin : « outre sa déclaration mensuelle pour laquelle le bloc « Fin du
        // contrat - S21.00.62 » afférent est déclaré » (fiche net-entreprises 3381, exemple 4,
        // `net-entreprises-base-connaissances/net-entreprises-fiche3381-indemnites-fin-de-contrat-20260603.txt` l. 915).
        && (e.fini_avant_son_mois() || matches!(e.place_du_mois()?, engagement::PlaceDuMois::Seul | engagement::PlaceDuMois::Dernier))
    {
        let fin = e.contrat().fin().ok_or_else(|| socle::refus!("S21.G00.62.001 : le contrat n'a pas de fin."))?;
        f.add(droit::rubrique!("S21.G00.62.001"), fin.jjmmaaaa());
        let motif = motif_rupture(p, &nat)?;
        f.ecrire_code(motif)?;
        // Le meme jour que le FCTU du contrat (`fctu::dernier_jour_paye`, cahier technique DSN p. 275 et § 2.5.2 p. 68).
        f.add(droit::rubrique!("S21.G00.62.006"), crate::fctu::dernier_jour_paye(e)?.jjmmaaaa());
        if let Some(m) = maintien {
            f.add(droit::rubrique!("S21.G00.62.016"), m);
        }
        // 62.017 d'un CDDU : 01 (circuit derogatoire) pour le 031 d'un contrat infra DSN mensuelle, 02 sinon -- un contrat
        // qu'une DSN precedente a declare suit le droit commun (CCH-12, `Nature::codes_fin`). Il se decide au calendrier
        // (`ConnuDeLaDsn::du_contrat`, sur le debut du contrat et le mois de l'engagement) : la correction d'une fin deja
        // declaree redit donc ce que la DSN de son mois avait ecrit, le choix « précédemment transmis » (fiche 1902,
        // `net-entreprises-base-connaissances/net-entreprises-fiche1902-circuit-derogatoire-cddu-d-20250512.txt`).
        for (rub, val) in nat.codes_fin(Some(motif), droit::natures::ConnuDeLaDsn::du_contrat(e.contrat().debut(), e.mois)) {
            f.add(rub, val);
        }
    }
    for s in suspensions {
        if !suspension_se_declare(f.norme()?, p, s)? {
            continue;
        }
        f.add(droit::rubrique!("S21.G00.65.001"), s.motif.clone());
        f.add(droit::rubrique!("S21.G00.65.002"), s.debut.jjmmaaaa());
        f.add(droit::rubrique!("S21.G00.65.003"), s.fin.jjmmaaaa());
    }
    bloc_70(f, p, orgs, rang, compagnie, nature_dsn)?;
    si_admise(f, nature_dsn, droit::rubrique!("S21.G00.71.002"), nat.code(droit::rubrique!("S21.G00.71.002")))?;
    Ok(())
}

/// LES AFFILIATIONS DU CONTRAT DE `p` (blocs S21.G00.70), celles de ses rattachements (`rattachements`), le seul endroit
/// ou elles s'ecrivent : la mensuelle, les signalements et ce qu'une DSN a declare (`versement_ecrit`) passent par lui, et
/// les bases 31 citent ce qu'il a ecrit (`affiliations_ecrites`). 70.012 n'est admis qu'en mensuelle et en fin de contrat
/// (natures 01 et 07 ; interdit dans l'amorcage, 08 : `usages-dsn-base.json`) : la place d'une affiliation ne se lit au
/// bareme que la ou elle s'ecrit.
fn bloc_70(f: &mut Fichier, p: &Paie, orgs: &Organismes, rang: RangDuContrat, compagnie: &CompagnieDuContrat, nature_dsn: NatureDeLaDeclaration) -> R<()> {
    let bar = if usage_admet(f, droit::rubrique!("S21.G00.70.012"), nature_dsn)? {
        Some(compagnie.bareme_pour(droit::rubrique!("S21.G00.70.012"))?)
    } else {
        None
    };
    for a in affiliations_du_contrat(p, orgs, compagnie)? {
        let id = match bar {
            Some(b) => Some(identifiant_d_affiliation(rang, place_de_la_reference(p, b.du_mois, orgs, &a.reference)?, b.places)?),
            None => None,
        };
        ecrire_affiliation(f, a, id, nature_dsn)?;
    }
    Ok(())
}

/// Les affiliations que le contrat de `p` declare : un bloc S21.G00.70 chacune.
fn affiliations_du_contrat(p: &Paie, orgs: &Organismes, compagnie: &CompagnieDuContrat) -> R<Vec<Affiliation>> {
    let e = &p.engagement;
    let refs = affiliations(orgs, &*e.nat()?, compagnie.contributions(), &e.periode_payee()?)?;
    rattachements(p, orgs, compagnie.fiche, refs)
}

/// Un bloc S21.G00.70 : l'affiliation `a`, et son identifiant `id` la ou 70.012 s'ecrit.
fn ecrire_affiliation(f: &mut Fichier, a: Affiliation, id: Option<IdentifiantDAffiliation>, nature_dsn: NatureDeLaDeclaration) -> R<()> {
    if let Some(o) = a.option {
        si_admise(f, nature_dsn, droit::rubrique!("S21.G00.70.004"), Some(o))?;
    }
    if let Some(bareme::AyantsDroit { conjoint, enfants }) = a.ayants_droit {
        si_admise(f, nature_dsn, droit::rubrique!("S21.G00.70.008"), Some(usize::from(conjoint).to_string()))?;
        si_admise(f, nature_dsn, droit::rubrique!("S21.G00.70.011"), Some(enfants.to_string()))?;
    }
    if let Some(id) = id {
        f.add(droit::rubrique!("S21.G00.70.012"), id);
    }
    f.add(droit::rubrique!("S21.G00.70.013"), a.reference);
    if let Some(d) = a.debut {
        si_admise(f, nature_dsn, droit::rubrique!("S21.G00.70.014"), Some(d.jjmmaaaa()))?;
    }
    if let Some(d) = a.fin {
        si_admise(f, nature_dsn, droit::rubrique!("S21.G00.70.015"), Some(d.jjmmaaaa()))?;
    }
    Ok(())
}

/// Les affiliations de chaque mois que les regularisations `regs` d'un contrat corrigent : ses rattachements a ce mois-la,
/// au bareme de ce mois (`bar_de`), ceux que la DSN de ce mois a ecrits ; leurs adhesions sont au bloc 15 (`generer`).
fn affiliations_des_mois_regularises(
    regs: &[&Regularisation], orgs: &Organismes, bar_de: &mut impl FnMut(Mois) -> R<std::sync::Arc<BaremeDuMois>>,
) -> R<Vec<Affiliation>> {
    let mut out = Vec::new();
    for r in regs {
        let b = bar_de(r.mois)?;
        let e = &r.apres.engagement;
        let refs = affiliations(orgs, &*e.nat()?, &b.contributions_du_mois, &e.periode_payee()?)?;
        out.extend(rattachements(&r.apres, orgs, &b.entreprise.fiche, refs)?);
        // Ses rappels de salaire, que la correction redeclare (`bloc_regularisation`), citent celles de leur mois.
        out.extend(affiliations_des_mois_rappeles(&r.apres, &|_| true, orgs, bar_de)?);
    }
    Ok(out)
}

/// LES AFFILIATIONS DES MOIS QU'UNE REGULARISATION CORRIGE, que le bloc 70 du contrat `numero` (de rang `rang`) n'a pas
/// ecrites au mois declare : l'adhesion d'un mois regularise n'est plus forcement rattachee au contrat le mois declare (la
/// CASC-SVP d'un mois qui ne la declare plus, l'adhesion d'une annee d'avant). Les bases de la regularisation citent une
/// affiliation du contrat « existant en S21.G00.70.012 [...] du même Versement » (CCH-12 de 78.005, cahier technique
/// 2026.1, `atelier/reference/norme-dsn/texte/bloc-S21.G00.78.txt`, l. 419-422) : chacune s'ajoute aux blocs 70 du
/// contrat, a la suite de ceux du mois declare, avant le bloc 71. L'identifiant (70.012) doit etre « unique pour chacune
/// des affiliations du salarié » (`texte/bloc-S21.G00.70.txt`, l. 77-80) : elle prend la premiere place que le contrat
/// n'a pas ecrite parmi les `places` qu'il se reserve au mois declare (`places_par_contrat`), comme une contribution du
/// mois prend la place qui suit les adhesions (`placer`) ; la place que lui donnait le bareme du mois regularise peut
/// etre celle d'une autre adhesion le mois declare (en 2025, INTERBRANCHE est a 202 et la CASC a 203 ; en 2026,
/// INTERBRANCHE est a 203). `des_mois` : les affiliations de chaque mois regularise du contrat, ses rattachements a ce
/// mois-la (`rattachements`, au bareme de ce mois). Plus de place : une limite du logiciel (`DefautDuLogiciel`). A appeler juste apres le bloc du contrat.
fn affilier_aux_mois_regularises(
    f: &mut Fichier, numero: &NumeroContrat, rang: RangDuContrat, places: usize, des_mois: Vec<Affiliation>,
) -> R<()> {
    let ecrites = affiliations_ecrites(f, numero)?;
    let mut references: Vec<ReferenceDAdhesion> = ecrites.iter().map(|(r, _)| r.clone()).collect();
    let mut prises: Vec<IdentifiantDAffiliation> = ecrites.into_iter().map(|(_, i)| i).collect();
    let a_ajouter: Vec<Affiliation> = des_mois
        .into_iter()
        .filter(|a| {
            let nouvelle = !references.contains(&a.reference);
            references.push(a.reference.clone());
            nouvelle
        })
        .collect();
    if a_ajouter.is_empty() {
        return Ok(());
    }
    // Le bloc 71 ferme le contrat : les affiliations ajoutees se posent avant lui.
    let bloc_71 = match f.lignes.last() {
        Some((k, _)) if *k == droit::rubrique!("S21.G00.71.002") => f.lignes.pop(),
        _ => None,
    };
    for a in a_ajouter {
        let mut libre = None;
        for k in 0..places {
            let id = identifiant_d_affiliation(rang, PlaceDAffiliation::apres(k), places)?;
            if !prises.contains(&id) {
                libre = Some(id);
                break;
            }
        }
        let Some(id) = libre else {
            return Err(socle::echec::erreur(
                socle::echec::Classe::DefautDuLogiciel,
                format!(
                    socle::du_logiciel!("Contrat {} : la régularisation d'un mois passé le rattache à l'adhésion {} (S21.G00.70.013), et le contrat a déjà ses {} identifiants d'affiliation ce mois-ci."),
                    numero, a.reference, places
                ),
            ));
        };
        prises.push(id.clone());
        ecrire_affiliation(f, a, Some(id), NatureDeLaDeclaration::Mensuelle)?;
    }
    if let Some(l) = bloc_71 {
        f.lignes.push(l);
    }
    Ok(())
}

/// UNE SUSPENSION SE DECLARE-T-ELLE (bloc S21.G00.65) dans la version `norme` ? La norme 2027 n'y met que « l'absence a
/// temps plein du salarie sans maintien de sa remuneration normale par son employeur » (la regle
/// `suspension_sans_maintien_de_remuneration` de la version, `norme-dsn-base.json`) : un motif que `permanents-base.json` dit
/// remunere (637, conge pour evenement familial : C. trav. L. 3142-2) ne s'y ecrit plus, il est dans la remuneration du
/// mois. La DSN part sans lui, et le dit (`suspensions_non_declarees`).
fn suspension_se_declare(norme: &crate::norme::Norme, p: &Paie, s: &engagement::imprevus::Suspension) -> R<bool> {
    Ok(!norme.applique(|v| &v.suspension_sans_maintien_de_remuneration)? || !engagement::imprevus::proprietes_du_motif(s.motif, &qui_contrat(p))?.remunere)
}

/// Les suspensions payees de `p`, celles de son mois et les `reportees` (`suspensions_declarees`), que la DSN de `mois` ne
/// declare pas (`suspension_se_declare`), dites.
pub fn suspensions_non_declarees(p: &Paie, mois: Mois, reportees: &[engagement::imprevus::SuspensionSaisie]) -> R<Vec<droit::avis::Avis>> {
    let norme = crate::norme::de_la_mensuelle(mois)?;
    let texte = &droit::avis::textes()?.conge_paye_non_declare;
    let mut dits = Vec::new();
    for s in suspensions_declarees(p, reportees)? {
        if suspension_se_declare(&norme, p, &s)? {
            continue;
        }
        let motif = engagement::imprevus::proprietes_du_motif(s.motif, &qui_contrat(p))?.libelle;
        dits.push(droit::avis::Avis::info(
            droit::dit!("{} du {} au {} : rien à déclarer, la paie le contient.", motif.as_str(), s.debut.jj_mm_aaaa(), s.fin.jj_mm_aaaa()),
            texte,
        ));
    }
    Ok(dits)
}

/// S21.G00.40.012 en norme 2027 : la quotite de reference « ne doit pas inclure les heures supplementaires
/// structurelles » (la regle de la version, `Norme::applique`, texte dans `norme-dsn-base.json`). En heures, au-dela de la
/// duree legale (35 heures par semaine, C. trav. L. 3121-27 : 151,67 h par mois, `quotite_reference_defaut` de la
/// nature), une heure est une heure supplementaire (L. 3121-28) : une compagnie a 39 h declare la duree legale. Une
/// duree collective plus courte (32 h) se declare telle quelle. Un contrat d'usage (en jours) n'est pas concerne.
fn reference_declaree(norme: &crate::norme::Norme, nat: &droit::natures::Nature, reference: droit::natures::QuotiteDuContrat) -> R<droit::natures::QuotiteDuContrat> {
    if !norme.applique(|v| &v.reference_sans_heures_supplementaires)? {
        return Ok(reference);
    }
    Ok(match (nat.quotite_reference_defaut().filter(|_| nat.mensuelle()), reference) {
        (Some(legale), droit::natures::QuotiteDuContrat::Heures(h)) if h > legale => droit::natures::QuotiteDuContrat::Heures(legale),
        _ => reference,
    })
}

/// La reference qu'une DSN partie a declaree (`avant`), telle que la norme de ce fichier-ci l'ecrit : une compagnie a 39 h
/// a declare 169 h sous la norme 2026 et declare 151,67 h sous la norme 2027, sans que son contrat change :
/// le bloc « Changements Contrat » n'a rien a dire, ses rubriques « sont à renseigner en cas de modification d'une
/// caractéristique du contrat » (`norme-dsn/texte/bloc-S21.G00.41.txt`, l. 36).
pub(crate) fn reference_deja_declaree(norme: &crate::norme::Norme, p: &Paie, avant: &str) -> R<String> {
    let nat = p.engagement.nat()?;
    Ok(match droit::natures::QuotiteDuContrat::de_la_dsn(Some(nat.unite_quotite()), avant)? {
        Some(q) => quotite_ecrite(reference_declaree(norme, &nat, q)?),
        None => avant.to_string(),
    })
}

/// S21.G00.40.084, « Application de la proratisation du Plafond de Securite Sociale a hauteur de la quotite de
/// travail ». Norme 2027.1.2 (note differentielle CT 2026.1.2 -> 2027.1.2, § 4.5,
/// `atelier/reference/norme-dsn/dsn-note-differentielle-ct-2026.1.2-vers-2027.1.2-20251224.txt` l. 1737-1790) : « Pour un
/// salarie a temps partiel, cette rubrique doit etre renseignee avec le choix de l'employeur de proratiser le plafond
/// [...]. Pour un salarie en forfait jour reduit, [...] avec le choix du salarie » ; le journal de maintenance 2027.1.2
/// (`dsn-journal-maintenance-2027.1.2-20260615.txt`) la rend CONDITIONNELLE en DSN mensuelle (evolution 21, l. 433-452 :
/// O -> C) et retire sa CCH-12 (evolution 16, l. 347-366) : elle ne s'ecrit plus pour un temps plein ni pour un contrat
/// d'usage. Interdite en FCTU (I), conditionnelle en amorcage (C),
/// absente de la table P26V01 : la table de la version du fichier decide. Elle dit ce que le calcul a fait, tel que la
/// paie le porte (`Contenu::plafond_temps_partiel`) :
/// - temps partiel, plafond proratise (la regle, fiche net-entreprises 3369) : 01 ;
/// - temps partiel, l'etablissement renonce (fiche Employeur, `plafond_temps_partiel` = « entier ») : 02 (fiche 3369) ;
/// - temps partiel d'un artiste, exclu de la proratisation (L. 242-10, 1° ; BOSS § 1090 : « Sont notamment visés les
///   artistes du spectacle ») : 02 (« Non »), le plafond entier, puisque la rubrique dit si le plafond est proratise ;
/// - temps plein, contrat d'usage : rien.
/// Le forfait jour reduit (40.011 = 20) n'existe pas dans le moteur (aucune nature ne l'a) : un cas a porter.
fn proratisation_du_plafond(f: &mut Fichier, p: &Paie, nature_dsn: NatureDeLaDeclaration) -> R<()> {
    use engagement::calcul::PlafondTempsPartiel as P;
    let r = droit::rubrique!("S21.G00.40.084");
    if !usage_admet(f, r, nature_dsn)? {
        return Ok(());
    }
    let valeur = match p.plafond_temps_partiel {
        P::Proratise => Some("01"),
        P::Entier | P::Exclu => Some("02"),
        P::NonConcerne => None,
    };
    if let Some(v) = valeur {
        f.add(r, v);
    }
    Ok(())
}

/// Le bloc S21.G00.86 : l'anciennete dans l'entreprise, en jours.
pub fn bloc_anciennete(f: &mut Fichier, p: &Paie, jours: Duree<EnJours>) -> R<()> {
    let nat = p.engagement.nat()?;
    f.add_opt(droit::rubrique!("S21.G00.86.001"), nat.code(droit::rubrique!("S21.G00.86.001")))?;
    f.add_opt(droit::rubrique!("S21.G00.86.002"), nat.code(droit::rubrique!("S21.G00.86.002")))?;
    f.add(droit::rubrique!("S21.G00.86.003"), jours.jours_a_ecrire());
    f.add_opt(droit::rubrique!("S21.G00.86.005"), p.engagement.numero.clone())
}

/// Le prelevement d'UN versement (taux, type, identifiant, montant soumis, prelevement). L'abattement contrats courts
/// n'a pas de rubrique : il se lit dans l'ecart entre 50.002 et 50.013 (norme 2026.1, p. 245). S21.G00.50.012 est
/// reservee aux abattements des assistants maternels et familiaux, que seuls PAJEmploi et les departements declarent :
/// le moteur ne l'ecrit pas.
fn pas_du_versement(taux_pas: Option<&TauxRecu>, bar: &Pile, montant: Montant, le: Jour, court: bool) -> R<pas::Versement> {
    Ok(pas::du_versement(taux_pas, bar, montant, le, court, ZoneDuPas::Metropole)?)
}

pub fn court(p: &Paie, le: Jour) -> R<bool> {
    let e = &p.engagement;
    contrat_court(&*e.nat()?, &e.contrat(), le)
}

/// Les quatre blocs 51 d'une paie, et les activites 53 sous le 002.
pub fn remunerations(f: &mut Fichier, p: &Paie, periode: &Periode, signe: Signe) -> R<()> {
    // La norme ecrit la periode en deux zones, son debut et sa fin.
    let (debut, fin) = (periode.debut(), periode.fin());
    let e = &p.engagement;
    let nat = e.nat()?;
    for &r in nat.types_remuneration() {
        let montant = match r {
            RemunerationDeChaquePaie::Brute => brut_du_51(p)?,
            RemunerationDeChaquePaie::AssietteChomage => p.assiette_chomage,
            RemunerationDeChaquePaie::SalaireRetabli => p.salaire_retabli,
            RemunerationDeChaquePaie::SalaireDeBase => p.salaire_de_base,
        };
        let t = r.type_de_remuneration();
        f.add(droit::rubrique!("S21.G00.51.001"), debut.jjmmaaaa());
        f.add(droit::rubrique!("S21.G00.51.002"), fin.jjmmaaaa());
        f.add_opt(droit::rubrique!("S21.G00.51.010"), e.numero.clone())?;
        f.add(droit::rubrique!("S21.G00.51.011"), t.code());
        f.add(droit::rubrique!("S21.G00.51.013"), ms(montant, signe));
        if t == TypeDeRemuneration::AssietteChomage {
            activites(f, p, signe)?;
        }
    }
    // LES HEURES EN PLUS d'un salarie paye au mois (`engagement::heures_en_plus`) : « 017 - Heures supplémentaires ou
    // complémentaires aléatoires », leurs heures en 51.012 (SIG-11 : obligatoire pour ce type) et leur remuneration en
    // 51.013, datees de la periode d'emploi (fiche net-entreprises 2066, `atelier/reference/sources/
    // net-entreprises-base-connaissances/net-entreprises-fiche2066-heures-supplementaires-exonerees-20251021.txt`).
    // UN MOIS D'ABSENCE : les deux termes du rapport qui corrige le SMIC de la reduction generale (CSS D. 241-7, IV ;
    // `engagement::calcul::smic_d_une_absence`), « 028 - Rémunération perçue hors éléments non affectés par l'absence »
    // et « 029 - Rémunération habituelle mois complet hors éléments non affectés par l'absence », « à déclarer en cas
    // d'absence » (fiche net-entreprises 2681, `atelier/reference/sources/net-entreprises-base-connaissances/
    // net-entreprises-fiche2681-reduction-generale-absence-proratisation-smic-types-028-029-20260609.txt`).
    if let (Some(percue), Some(habituelle)) =
        (base_de_la_paie(p, Assiette::RemunerationPercueHorsEna)?, base_de_la_paie(p, Assiette::RemunerationHabituelleHorsEna)?)
    {
        for (t, montant) in [(TypeDeRemuneration::PercueHorsEna, percue), (TypeDeRemuneration::HabituelleHorsEna, habituelle)] {
            f.add(droit::rubrique!("S21.G00.51.001"), debut.jjmmaaaa());
            f.add(droit::rubrique!("S21.G00.51.002"), fin.jjmmaaaa());
            f.add_opt(droit::rubrique!("S21.G00.51.010"), e.numero.clone())?;
            f.add(droit::rubrique!("S21.G00.51.011"), t.code());
            f.add(droit::rubrique!("S21.G00.51.013"), ms(montant, signe));
        }
    }
    let montant = base_de_la_paie(p, Assiette::HeuresEnPlus)?.filter(|m| !m.est_nul());
    let heures = p
        .bases
        .get(&Assiette::HeuresEnPlusHeures)
        .map(|b| b.en_heures(Assiette::HeuresEnPlusHeures))
        .transpose()?
        .filter(|h| !h.est_nul());
    if let (Some(montant), Some(heures)) = (montant, heures) {
        f.add(droit::rubrique!("S21.G00.51.001"), debut.jjmmaaaa());
        f.add(droit::rubrique!("S21.G00.51.002"), fin.jjmmaaaa());
        f.add_opt(droit::rubrique!("S21.G00.51.010"), e.numero.clone())?;
        f.add(droit::rubrique!("S21.G00.51.011"), TypeDeRemuneration::HeuresAleatoires.code());
        f.add(droit::rubrique!("S21.G00.51.012"), norme::quantite(signe.de(heures)));
        f.add(droit::rubrique!("S21.G00.51.013"), ms(montant, signe));
    }
    // L'ACTIVITE PARTIELLE : « 019 », ses heures et l'indemnite versee (fiche net-entreprises 2309,
    // `atelier/reference/sources/activite-partielle/net-entreprises-fiche2309-activite-partielle-20250627.txt`).
    let chomees = |l: &&engagement::calcul::LigneBrut| engagement::activite_partielle::INDEMNITE.nomme(&l.code);
    let heures: Heures = p.remuneration.iter().filter(chomees).filter_map(|l| match l.paiement { engagement::ligne::PaiementDeLigne::Heures(q, _) => Some(q), _ => None }).sum();
    if !heures.est_nul() {
        f.add(droit::rubrique!("S21.G00.51.001"), debut.jjmmaaaa());
        f.add(droit::rubrique!("S21.G00.51.002"), fin.jjmmaaaa());
        f.add_opt(droit::rubrique!("S21.G00.51.010"), e.numero.clone())?;
        f.add(droit::rubrique!("S21.G00.51.011"), TypeDeRemuneration::ActivitePartielle.code());
        f.add(droit::rubrique!("S21.G00.51.012"), norme::quantite(signe.de(heures)));
        f.add(droit::rubrique!("S21.G00.51.013"), ms(p.remuneration.iter().filter(chomees).map(|l| l.montant).sum(), signe));
    }
    Ok(())
}

/// LA MESURE D'UNE ACTIVITE (S21.G00.53.002, dans l'unite que dit 53.003) : des jours, des cachets, des heures, ou des
/// unites (la pige, la vacation, la tache), chacun sa grandeur (`droit::natures::Mesure` dit laquelle une paie declare ;
/// `lue`, celle de chaque unite de la norme).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MesureDActivite {
    Jours(Jours),
    Cachets(Cachets),
    Heures(Heures),
    Unites(Unites),
}

impl MesureDActivite {
    /// LA MESURE QU'UNE DSN LUE ECRIT EN 53.002 (`t`), dans la grandeur que son unite (53.003) dit : la porte de sa
    /// lecture, et le seul endroit qui range chaque unite. Le bloc 53 de la norme
    /// (`atelier/reference/norme-dsn/texte/bloc-S21.G00.53.txt`) borne ensemble « 10 - heure » et « 21 - forfait heure »
    /// (CCH-13), « 12 - journee » et « 20 - forfait jour » (CCH-14) : des heures (l'heure des intermittents, l'heure du
    /// dimanche en ESAT comprises), des jours (le jour CRPNPAC et les jours calendaires du plafond compris), des cachets
    /// (isoles ou groupes), et des unites pour la pige, la vacation et la tache. Le nombre `n` est lu une fois, avant son
    /// unite (`socle::forme::Nombre::de_la_norme`). Des cachets a virgule ne se lisent pas : l'erreur dit ce que 53.002
    /// attend dans cette unite (« un nombre entier de cachets »), et la lecture de la DSN en fait sa faute.
    pub fn lue(unite: UniteDeMesure, n: socle::forme::Nombre) -> Result<MesureDActivite, &'static str> {
        use UniteDeMesure as U;
        match unite {
            U::Heure | U::ForfaitHeure | U::HeuresIntermittents | U::HeureDimancheEsat => Ok(MesureDActivite::Heures(n.grandeur())),
            U::Journee | U::ForfaitJour | U::JourCrpnpac | U::JoursCalendairesDuPlafond => Ok(MesureDActivite::Jours(n.grandeur())),
            U::CachetsGroupes | U::CachetsIsoles | U::Cachet => match n.cachets() {
                Ok(c) => Ok(MesureDActivite::Cachets(c)),
                Err(_) => Err("un nombre entier de cachets"),
            },
            U::ALaPige | U::ALaVacation | U::ALaTache => Ok(MesureDActivite::Unites(n.grandeur())),
        }
    }

    /// Est-elle nulle ?
    pub fn est_nul(self) -> bool {
        match self {
            MesureDActivite::Jours(j) => j.est_nul(),
            MesureDActivite::Cachets(c) => c.est_nul(),
            MesureDActivite::Heures(h) => h.est_nul(),
            MesureDActivite::Unites(u) => u.est_nul(),
        }
    }

    /// Telle que la norme l'ecrit en 53.002, sous son signe (`norme::quantite`).
    fn ecrite(self, signe: Signe) -> String {
        match self {
            MesureDActivite::Jours(j) => norme::quantite(signe.de(j)),
            MesureDActivite::Cachets(c) => norme::quantite(signe.de(c)),
            MesureDActivite::Heures(h) => norme::quantite(signe.de(h)),
            MesureDActivite::Unites(u) => norme::quantite(signe.de(u)),
        }
    }
}

/// Les mesures d'activite (bloc 53) d'une paie, dans l'ordre ou elles s'ecrivent : (53.001, 53.002, 53.003).
pub fn mesures_d_activite(p: &Paie) -> R<Vec<(TypeDActivite, MesureDActivite, UniteDeMesure)>> {
    let e = &p.engagement;
    let nat = e.nat()?;
    let mut out = Vec::new();
    for u in nat.unites_activite() {
        let valeur = match u.mesure {
            Mesure::Jours => MesureDActivite::Jours(e.jours),
            Mesure::Cachets => MesureDActivite::Cachets(e.cachets),
            // Les heures sont la somme de celles des lignes (ARCHITECTURE, « Heures, cachets et jours ») : sans ligne en
            // heures, aucune.
            Mesure::Heures => MesureDActivite::Heures(e.heures.iter().copied().filter(|h| !h.est_nul()).sum()),
        };
        if u.si_non_nul == Some(true) && valeur.est_nul() {
            continue;
        }
        // Une unite que seule la caisse des Conges Spectacles demande (`contrats-base.json`, `si_caisse_conges`).
        if u.si_caisse_conges == Some(true) && !p.declaree_a_la_caisse_des_conges()? {
            continue;
        }
        out.push((u.type_activite, valeur, u.code));
    }
    if let Some(a) = nat.unite_absence() {
        if !p.heures_absence.est_nul() {
            out.push((a.type_activite, MesureDActivite::Heures(p.heures_absence), a.code));
        }
    }
    Ok(out)
}

fn activites(f: &mut Fichier, p: &Paie, signe: Signe) -> R<()> {
    for (t, valeur, code) in mesures_d_activite(p)? {
        f.add(droit::rubrique!("S21.G00.53.001"), t);
        f.add(droit::rubrique!("S21.G00.53.002"), valeur.ecrite(signe));
        f.add(droit::rubrique!("S21.G00.53.003"), code);
    }
    Ok(())
}

/// Ce que chaque bloc 52 de la paie declare : son type, son montant, et le libelle de sa ligne. Une ligne, un bloc, sauf ce
/// qu'une indemnite de rupture verse au-dela du du (`RubriqueDuMois::au_dela_du_du`) : ses lignes font un seul 022
/// (CCH-11 : un code de 001 a 025 « ne peut être présent qu'une seule fois »), et sa part exoneree d'impot se redit en 055
/// (`regles::IndemniteAuDelaDuDu`).
fn types_de_prime(p: &Paie) -> R<Vec<(droit::type_de_prime::TypeDePrime, Montant, &str)>> {
    use droit::catalogue::RubriqueDuMois;
    use droit::type_de_prime::TypeDePrime;
    let (mut au_dela, mut types): (Vec<_>, Vec<(TypeDePrime, Montant, &str)>) = (Vec::new(), Vec::new());
    for l in &p.remuneration {
        match RubriqueDuMois::au_dela_du_du(&l.code)? {
            true => au_dela.push(l),
            false => types.extend(l.dsn_bloc52.map(|t| (t, l.montant, l.libelle.as_str()))),
        }
    }
    let exoneree: Montant = au_dela.iter().filter(|l| !l.imposable).map(|l| l.montant).sum();
    if let Some(l) = au_dela.first() {
        let regles = droit::regles::regles()?;
        let declaree = &regles.indemnite_au_dela_du_du;
        types.push((declaree.tout, au_dela.iter().map(|l| l.montant).sum(), l.libelle.as_str()));
        if !exoneree.est_nul() {
            types.push((declaree.exoneree, exoneree, l.libelle.as_str()));
        }
    }
    // Un code de 001 a 025 ne se dit qu'une fois : les lignes qui l'ont en commun s'y somment.
    let mut sommes: Vec<(TypeDePrime, Montant, &str)> = Vec::new();
    for (code, montant, libelle) in types {
        match sommes.iter_mut().find(|(c, _, _)| *c == code && code.une_fois_par_contrat()) {
            Some(s) => s.1 += montant,
            None => sommes.push((code, montant, libelle)),
        }
    }
    Ok(sommes)
}

/// Le bloc 52 : les primes et indemnites qui ont leur code.
pub fn primes_et_indemnites(f: &mut Fichier, p: &Paie, periode: &Periode, signe: Signe) -> R<()> {
    // La norme ecrit la periode en deux zones, son debut et sa fin.
    let (debut, fin) = (periode.debut(), periode.fin());
    for (code, montant, libelle) in types_de_prime(p)? {
        if let Some(m) = p.engagement.motif_rupture {
            if let Some(pourquoi) = droit::permanents::code_52_permis(Some(code), Some(m))? {
                return Err(refus!(
                    "Contrat {}, ligne « {} » : {}",
                    p.engagement.numero_declare()?,
                    libelle,
                    pourquoi.dit()
                )
                .selon(pourquoi.selon().clone()));
            }
        }
        f.add(droit::rubrique!("S21.G00.52.001"), code);
        f.add(droit::rubrique!("S21.G00.52.002"), ms(montant, signe));
        f.add(droit::rubrique!("S21.G00.52.003"), debut.jjmmaaaa());
        f.add(droit::rubrique!("S21.G00.52.004"), fin.jjmmaaaa());
        f.add_opt(droit::rubrique!("S21.G00.52.006"), p.engagement.numero.clone())?;
    }
    Ok(())
}

/// Les blocs 54 : les lignes qui portent `dsn_autres_bruts`, puis 92 et 93.
pub fn autre_revenu(f: &mut Fichier, p: &Paie, bar: &BaremeDuMois, periode: &Periode, signe: Signe) -> R<()> {
    // La norme ecrit la periode en deux zones, son debut et sa fin.
    let (debut, fin) = (periode.debut(), periode.fin());
    let e = &p.engagement;
    for l in &p.remuneration {
        let Some(code) = l.dsn_autres_bruts else { continue };
        if l.montant.est_nul() {
            continue;
        }
        f.ecrire_code(code)?;
        f.add(droit::rubrique!("S21.G00.54.002"), ms(l.montant, signe));
        f.add(droit::rubrique!("S21.G00.54.003"), debut.jjmmaaaa());
        f.add(droit::rubrique!("S21.G00.54.004"), fin.jjmmaaaa());
        f.add_opt(droit::rubrique!("S21.G00.54.005"), e.numero.clone())?;
    }
    // « 10 - Deduction forfaitaire specifique » (bloc 54, p. 257, `bloc-S21.G00.54.txt` ligne 56) : le bloc 54 « vehicule
    // [...] frais professionnels (y compris le montant de la Deduction Forfaitaire Specifique si applicable) » (chapitre
    // 2, p. 27, lignes 461-463), par contrat (CCH-16 de 50.001, p. 243, `bloc-S21.G00.50.txt` lignes 82-86). Le montant
    // est ce que la deduction retire du brut soumis, que la paie porte (`calcul::DeductionForfaitaire::montant`).
    if let Some(d) = &p.deduction_forfaitaire {
        let deduction = d.montant;
        if !deduction.est_nul() {
            f.ecrire_code(AutreElementDeRevenuBrut::DeductionForfaitaireSpecifique)?;
            f.add(droit::rubrique!("S21.G00.54.002"), ms(deduction, signe));
            f.add(droit::rubrique!("S21.G00.54.003"), debut.jjmmaaaa());
            f.add(droit::rubrique!("S21.G00.54.004"), fin.jjmmaaaa());
            f.add_opt(droit::rubrique!("S21.G00.54.005"), e.numero.clone())?;
        }
        // « 35 - Parts des frais professionnels reintegrees dans l'assiette de contribution du fait de l'application
        // d'une DFS » (`atelier/reference/norme-dsn/texte/bloc-S21.G00.54.txt`, l. 39-43 : « aux seuls frais exoneres mais reintegres a l'assiette avant
        // abattement en vertu de la regle de non cumul ») : ceux que la paie a reintegres
        // (`calcul::DeductionForfaitaire::frais_reintegres`), par contrat comme le type 10. Le guide Urssaf du 04/06/2026
        // (`editeur-dsn/guide-urssaf-regularisation.txt`, l. 1440-1459) recompose le brut par « 51 de type 001 + 54 de
        // type 10 − 54 de type 35 ».
        if let Some(reintegres) = d.frais_reintegres {
            f.ecrire_code(AutreElementDeRevenuBrut::FraisReintegresDfs)?;
            f.add(droit::rubrique!("S21.G00.54.002"), ms(reintegres, signe));
            f.add(droit::rubrique!("S21.G00.54.003"), debut.jjmmaaaa());
            f.add(droit::rubrique!("S21.G00.54.004"), fin.jjmmaaaa());
            f.add_opt(droit::rubrique!("S21.G00.54.005"), e.numero.clone())?;
        }
    }
    let bp = bareme_de(p, bar)?;
    for (type_54, supp) in [
        (AutreElementDeRevenuBrut::CotisationPatronaleSante, &bp.cotisation_sante_patronale),
        (AutreElementDeRevenuBrut::CotisationPrevoyanceRetraiteSupplementaire, &bp.cotisation_prevoyance_retraite_supp),
    ] {
        let Some(supp) = supp else { continue };
        let montant = match supp {
            CotisationSupplementaire::DesLignes(l) => somme_lignes(p, &l.lignes_patronales, true),
            // Le taux couvre la prevoyance du statut ; une garantie qu'une couche range avec elle (la tranche B d'un
            // cadre technicien de la CCNEAC, XII.2.2.2) est aussi « incluse dans la base CSG » : sa part patronale s'ajoute.
            CotisationSupplementaire::SurUneBase(t) => {
                let sur_la_base = t.taux_sur_la_base.montant(base(&bases(p)?, t.base)?);
                if type_54 == AutreElementDeRevenuBrut::CotisationPrevoyanceRetraiteSupplementaire {
                    let ajoutees: Vec<IdDeCotisation> = bp.garanties_de_prevoyance().into_iter().filter(|g| *g != PREVOYANCE).collect();
                    sur_la_base + somme_lignes(p, &ajoutees, true)
                } else {
                    sur_la_base
                }
            }
        };
        let montant = droit::regles::declare(montant)?;
        if montant.est_nul() {
            continue;
        }
        f.ecrire_code(type_54)?;
        f.add(droit::rubrique!("S21.G00.54.002"), ms(montant, signe));
        f.add(droit::rubrique!("S21.G00.54.003"), debut.jjmmaaaa());
        f.add(droit::rubrique!("S21.G00.54.004"), fin.jjmmaaaa());
        f.add_opt(droit::rubrique!("S21.G00.54.005"), e.numero.clone())?;
    }
    Ok(())
}

/// Les dates (58.001, 58.002) d'un element de revenu calcule en net rattache a la periode [debut, fin] et verse le
/// `versement`, quand elles s'ecrivent : celles d'une correction (le 58 d'un mois anterieur, ou le rappel d'une
/// correction, `blocs_58_de_la_correction`). Norme 2026.1 (p. 265) : « en periode de versement », la periode. Norme
/// 2027 (cahier 2027.1.1, p. 267-268, la regle `net_social_en_date_de_versement` de la version) : « en date de
/// versement », la date du versement deux fois (CCH-14 : l'une ne va pas sans l'autre ; la fiche net-entreprises 2983
/// admet aussi le mois du versement). Le cas nominal de 2027 ne les ecrit pas : `dates_du_58_du_mois`.
fn dates_du_58(f: &Fichier, periode: &Periode, versement: &Jour) -> R<Periode> {
    Ok(if f.norme()?.applique(|v| &v.net_social_en_date_de_versement)? { Periode::du_jour(*versement) } else { *periode })
}

/// Les dates (58.001, 58.002) du 58 d'un versement du mois (la paie, ou le mois sans paie), ou `None` quand elles ne
/// s'ecrivent pas. Norme 2026.1 (p. 265) : la periode de versement, ecrite. Norme 2027 : la fiche net-entreprises 2983
/// (modifiee le 09/10/2026, `atelier/reference/sources/net-entreprises-base-connaissances/
/// net-entreprises-fiche2983-montant-net-social-20261009.txt`, l. 23-25 et l. 69-77) : « Le bloc S21.G00.58 heritant de la
/// datation du bloc Versement individu - S21.G00.50 (parent par defaut), les rubriques de datation [58.001 et 58.002]
/// ne sont pas obligatoires » ; elles servent « en cas d'erreur ou d'ecart sur un mois precedent » ; l'exemple du cas
/// nominal les laisse « Non renseignee ». Le cahier 2027.1.1 (p. 267) : « a renseigner des lors que sa datation est
/// differente de celle du Versement individu ». Le type 13 suit (« La meme regle de datation s'applique aux revenus
/// declares pour les types 10, 13, 14 et 15 », p. 268).
fn dates_du_58_du_mois(f: &Fichier, periode: &Periode) -> R<Option<Periode>> {
    Ok(if f.norme()?.applique(|v| &v.net_social_en_date_de_versement)? { None } else { Some(*periode) })
}

fn dater_le_58(f: &mut Fichier, dates: Option<Periode>) {
    if let Some(p) = dates {
        f.add(droit::rubrique!("S21.G00.58.001"), p.debut().jjmmaaaa());
        f.add(droit::rubrique!("S21.G00.58.002"), p.fin().jjmmaaaa());
    }
}

/// Norme 2027.1.1, S21.G00.58.003 type « 13 - Part exoneree de cotisations sociales des indemnites de rupture »
/// (p. 268 ; la regle `part_exoneree_des_indemnites_de_rupture` de la version) : la somme des indemnites que la paie
/// declare en bloc 52 (indemnites de rupture : 52.001 = 001, 003, 004, 007, 021...) et que le catalogue met hors de
/// l'assiette des cotisations (`soumis` faux, `logiciel/donnees/rubriques-base.json`). Une ligne cotise ou ne cotise pas,
/// tout entiere (le solde en ecrit deux quand l'indemnite se partage) : la part exoneree est le montant de la ligne.
/// `None` quand la version n'a pas le type ou que la paie n'a pas d'indemnite exoneree.
fn part_exoneree_des_indemnites_de_rupture(f: &Fichier, p: &Paie) -> R<Option<Montant>> {
    if !f.norme()?.applique(|v| &v.part_exoneree_des_indemnites_de_rupture)? {
        return Ok(None);
    }
    let part: Montant = p.remuneration.iter().filter(|l| !l.soumis && l.dsn_bloc52.is_some()).map(|l| l.montant).sum();
    Ok(if part.est_nul() { None } else { Some(part) })
}

/// LES ELEMENTS DE REVENU CALCULES EN NET D'UNE PAIE (S21.G00.58), chacun son type (58.003) et son montant (58.004), dans
/// l'ordre ecrit : ce que la mensuelle declare (`net_social`), et ce qu'une correction compare
/// (`blocs_58_de_la_correction`) ; ceux que la norme de `f` a.
fn elements_en_net(f: &Fichier, p: &Paie) -> R<Vec<(&'static str, Montant)>> {
    let mut out = Vec::new();
    // Le montant net des heures en plus exonere d'impot (CGI 81 quater), hors de la remuneration nette fiscale : « 01 -
    // Heure(s) complémentaire(s) ou supplémentaire(s) exonérée(s) fiscalement », date comme le versement (fiche
    // net-entreprises 2066 ; `Assiette::HeuresEnPlusExonere`).
    if let Some(exonere) = base_de_la_paie(p, Assiette::HeuresEnPlusExonere)?.filter(|m| !m.est_nul()) {
        out.push(("01", exonere));
    }
    // Les rappels de salaire verses avec la paie y comptent : leur net social se declare au mois du versement
    // (`engagement::rappel::RappelCotise`).
    out.push((NET_SOCIAL, p.net_social + engagement::rappel::RappelCotise::net_social_de(&p.rappels)));
    // Les indemnites journalieres que la compagnie subrogee reverse, comptees dans le montant net social : « 10 - IJSS
    // subrogees prises en compte dans le calcul du MNS » (S21.G00.58.003, `norme-dsn/texte/bloc-S21.G00.60.txt`, p. 265).
    if let Some(ij) = base_de_la_paie(p, Assiette::IjSubrogeesNettes)?.filter(|m| !m.est_nul()) {
        out.push(("10", ij));
    }
    if let Some(part) = part_exoneree_des_indemnites_de_rupture(f, p)? {
        out.push(("13", part));
    }
    Ok(out)
}

/// « 03 - Montant net social » (S21.G00.58.003).
const NET_SOCIAL: &str = "03";

/// LES ELEMENTS EN NET DE LA PAIE `p` DE `mois`, HORS DU MONTANT NET SOCIAL (`elements_en_net`), tels que la mensuelle de ce
/// mois les declare (sa norme), montant par type.
pub(crate) fn autres_elements_en_net(p: &Paie, mois: Mois) -> R<BTreeMap<&'static str, Montant>> {
    let f = Fichier::en_norme(crate::norme::de_la_mensuelle(mois)?);
    Ok(elements_en_net(&f, p)?.into_iter().filter(|(t, _)| *t != NET_SOCIAL).collect())
}

/// Un bloc 58 : ses dates, si elles s'ecrivent, son type et son montant.
fn bloc_58(f: &mut Fichier, dates: Option<Periode>, type_58: &str, montant: Montant, signe: Signe) {
    dater_le_58(f, dates);
    f.add(droit::rubrique!("S21.G00.58.003"), type_58);
    f.add(droit::rubrique!("S21.G00.58.004"), ms(montant, signe));
}

/// Les blocs 58 de la paie (`elements_en_net`), dates par `dates_du_58_du_mois` (en 2027 : pas de dates, le 58 herite du
/// versement).
pub fn net_social(f: &mut Fichier, p: &Paie, periode: &Periode, signe: Signe) -> R<()> {
    let dates = dates_du_58_du_mois(f, periode)?;
    for (type_58, montant) in elements_en_net(f, p)? {
        bloc_58(f, dates, type_58, montant, signe);
    }
    Ok(())
}

/// LES AFFILIATIONS QUE LE BLOC 70 DU CONTRAT DE `p` A ECRITES dans ce fichier (`affiliations_ecrites`) : ce que ses
/// bases 31 citent (78.005). Elles se lisent au premier besoin, une base qui cite une affiliation (`affiliation_de_la_base`) :
/// un versement qui n'en cite aucune ne lit pas le numero du contrat.
fn ecrites_du_contrat(f: &Fichier, p: &Paie) -> R<Vec<(ReferenceDAdhesion, IdentifiantDAffiliation)>> {
    let numero = p.engagement.numero.clone().ok_or_else(|| absente(droit::rubrique!("S21.G00.40.009")))?;
    affiliations_ecrites(f, &numero)
}

/// Ce qu'une base 31 de `p` lit pour citer son affiliation, une fois au premier besoin (`affiliation_de_la_base`) : les
/// affiliations ecrites du contrat (`ecrites_du_contrat`) et les references d'adhesion en vigueur pour la periode de la
/// paie, au bareme de son mois (`affiliations`, les memes que son bloc 70 ou `affiliations_des_mois_regularises`).
struct AffiliationsLues {
    ecrites: Vec<(ReferenceDAdhesion, IdentifiantDAffiliation)>,
    du_mois: Vec<ReferenceDAdhesion>,
}

/// L'affiliation qu'une base 31 de `p` (au bareme `bar` de son mois) sous `adhesion` cite (`affiliation_citee`), parmi
/// les affiliations ecrites du contrat, lues une fois au premier besoin dans `lues`.
fn affiliation_de_la_base(
    lues: &mut Option<AffiliationsLues>, f: &Fichier, bar: &BaremeDuMois, orgs: &Organismes, adhesion: &AdhesionDeLaCotisation, p: &Paie,
) -> R<(ReferenceDAdhesion, IdentifiantDAffiliation)> {
    let l = match lues.take() {
        Some(l) => l,
        None => {
            let e = &p.engagement;
            AffiliationsLues {
                ecrites: ecrites_du_contrat(f, p)?,
                du_mois: affiliations(orgs, &*e.nat()?, &bar.contributions_du_mois, &e.periode_payee()?)?,
            }
        }
    };
    let citee = affiliation_citee(&l.ecrites, &l.du_mois, orgs, adhesion, p);
    *lues = Some(l);
    citee
}

/// L'AFFILIATION QU'UNE BASE 31 DE `p` CITE (S21.G00.78.005), et sa reference : celle que le bloc 70 du contrat a ecrite
/// dans cette declaration (`ecrites`) pour l'adhesion de sa cotisation (`Organismes::est_de`). « [La rubrique] doit
/// contenir un identifiant existant en S21.G00.70.012 pour un contrat de travail dont le "Numéro de contrat –
/// S21.G00.40.009" est présent [...] du même Versement » (CCH-12, cahier technique 2026.1,
/// `atelier/reference/norme-dsn/texte/bloc-S21.G00.78.txt`, l. 419-422) : une regularisation d'un mois d'une autre annee
/// cite ainsi l'affiliation de la meme adhesion, quelle que soit sa place cette annee-la. Le bloc 70 du contrat porte
/// les adhesions du mois declare et celles des mois regularises (`affilier_aux_mois_regularises`) : un meme contrat
/// d'organisme peut donc y porter deux references, l'une datee de l'annee d'un mois regularise, l'autre du mois declare.
/// La base cite d'abord une reference en vigueur pour sa periode (`du_mois`, `affiliations`), puis celle de son adhesion :
/// aucune, ou deux, est un defaut du logiciel.
fn affiliation_citee(
    ecrites: &[(ReferenceDAdhesion, IdentifiantDAffiliation)], du_mois: &[ReferenceDAdhesion], orgs: &Organismes, adhesion: &AdhesionDeLaCotisation,
    p: &Paie,
) -> R<(ReferenceDAdhesion, IdentifiantDAffiliation)> {
    let mut siennes = ecrites.iter().filter(|(r, _)| du_mois.contains(r) && orgs.est_de(r, adhesion));
    match (siennes.next(), siennes.next()) {
        (Some(une), None) => Ok(une.clone()),
        (None, _) => Err(socle::echec::erreur(
            socle::echec::Classe::DefautDuLogiciel,
            format!(
                socle::du_logiciel!("{} : une base 31 se déclare sous l'adhésion {}, et aucun bloc 70 du contrat ne la porte (S21.G00.70.013)."),
                qui_contrat(p),
                adhesion
            ),
        )),
        (Some(_), Some(_)) => Err(socle::echec::erreur(
            socle::echec::Classe::DefautDuLogiciel,
            format!(socle::du_logiciel!("{} : deux affiliations du contrat sont de l'adhésion {} (S21.G00.70.013)."), qui_contrat(p), adhesion),
        )),
    }
}

/// Les blocs 78, 79 et 81 d'une paie `p` (une periode elementaire de la paie `contrat`, ou la paie entiere). Ses bases 31
/// citent les affiliations que le bloc 70 du contrat a ecrites dans la declaration (`affiliation_de_la_base`), en vigueur
/// sur la periode de la paie entiere `contrat`, celle que son bloc 70 lit : une adhesion en vigueur pour le mois mais pas
/// pour la periode elementaire reste celle que la base cite.
///
/// `retenue` : la retenue a la source d'un salarie domicilie hors de France que le versement porte (`bloc_versement`,
/// `droit::pas::Versement::retenue_non_resident`), une fois, sous sa premiere base 03 sans affiliation : la cotisation 077,
/// que la DGFiP recoit sans organisme ni assiette (81.002 et 81.003 « non concerné », 81.004 son montant : norme,
/// `norme-dsn/texte/bloc-S21.G00.81.txt` ; fiche net-entreprises 2981, l. 180-192). Aucune ligne sans retenue.
#[allow(clippy::too_many_arguments)]
pub fn bases_et_cotisations(
    f: &mut Fichier, contrat: &Paie, p: &Paie, bar: &BaremeDuMois, orgs: &Organismes, periode: &Periode, signe: Signe, nature_dsn: NatureDeLaDeclaration,
    bases_exclues: &[BaseAssujettie], retenue: Option<Montant>,
) -> R<()> {
    let mut retenue = retenue.filter(|r| !r.est_nul());
    let base_03 = |courant: &Option<(BaseAssujettie, Option<IdentifiantDAffiliation>, Montant)>| {
        matches!(courant, Some((BaseAssujettie::BruteDeplafonnee, None, _)))
    };
    let mut lues = None;
    // La norme ecrit la periode en deux zones, son debut et sa fin.
    let (debut, fin) = (periode.debut(), periode.fin());
    let e = &p.engagement;
    let mut courant: Option<(BaseAssujettie, Option<IdentifiantDAffiliation>, Montant)> = None;
    let composants = usage_admet(f, droit::rubrique!("S21.G00.79.001"), nature_dsn)?;
    // La taxe sur les salaires au taux normal : « déclarées mensuellement au niveau de chaque salarié »
    // (`documents::taxe_sur_les_salaires::base_au_taux_normal`), sous sa base 03, une fois par paie ; une compagnie qui ne
    // la doit pas n'ecrit rien, une fiche qui ne le dit pas refuse.
    let part_taxee = if nature_dsn == NatureDeLaDeclaration::Mensuelle && composants {
        documents::taxe_sur_les_salaires::taxe_sur_les_salaires_de_la_fiche(&bar.entreprise.fiche).map_err(|m| {
            m.reformuler(|m| format!("DSN, base de taxe sur les salaires de {} (S21.G00.79 de type 91) : {} Rien n'est écrit.", qui_contrat(p), m))
        })?
    } else {
        None
    };
    let mut base_91_ecrite = false;
    let mut base_04_ecrite = false;
    for c in cotisations(p, bar)? {
        if bases_exclues.contains(&c.bloc78) {
            continue;
        }
        let citee = match &c.adhesion {
            Some(adhesion) => Some(affiliation_de_la_base(&mut lues, f, bar, orgs, adhesion, contrat)?),
            None => None,
        };
        let cle = (c.bloc78, citee.as_ref().map(|(_, id)| id.clone()), c.base78);
        if courant.as_ref() != Some(&cle) {
            if base_03(&courant) {
                if let Some(r) = retenue.take() {
                    retenue_non_resident(f, r, signe)?;
                }
            }
            courant = Some(cle);
            f.ecrire_code(c.bloc78)?;
            f.add(droit::rubrique!("S21.G00.78.002"), debut.jjmmaaaa());
            f.add(droit::rubrique!("S21.G00.78.003"), fin.jjmmaaaa());
            f.add(droit::rubrique!("S21.G00.78.004"), ms(c.base78, signe));
            if let Some((reference, id)) = citee {
                if usage_admet(f, droit::rubrique!("S21.G00.78.005"), nature_dsn)? {
                    f.citer(e.numero.clone(), id, reference);
                }
            }
            if !f.contrat_unique {
                si_admise(f, nature_dsn, droit::rubrique!("S21.G00.78.006"), e.numero.clone().map(String::from))?;
            }
            if !composants {
            } else if c.bloc78 == BaseAssujettie::BruteDeplafonnee {
                // Un stage n'ouvre pas la reduction generale : aucun SMIC n'y est retenu, et la fiche 1265 rattache le 022 a
                // une base 03 sans ce composant.
                if !p.engagement.nat()?.stage() {
                    f.add(droit::rubrique!("S21.G00.79.001"), "01");
                    // Le SMIC de reference de la reduction generale, sinon le plafond de la periode.
                    let v = match p.reduction_generale.as_ref() {
                        Some(rg) => rg.smic_reference,
                        None => p.plafond,
                    };
                    f.add(droit::rubrique!("S21.G00.79.004"), ms(v, signe));
                }
                // La base 03 de la DGFiP n'a pas d'affiliation (78.005 : organismes complementaires seulement).
                if let Some(part) = part_taxee.filter(|_| c.adhesion.is_none() && !base_91_ecrite) {
                    base_91_ecrite = true;
                    f.add(droit::rubrique!("S21.G00.79.001"), TypeDeComposant::TaxeSurLesSalairesAuTauxNormal);
                    f.add(droit::rubrique!("S21.G00.79.004"), ms(documents::taxe_sur_les_salaires::base_au_taux_normal(p, bar, part), signe));
                }
                // La prevoyance reintegree (`calcul::Contenu::prevoyance_reintegree`) : un composant « ne donnant pas lieu
                // à versement au salarié » de la base (`atelier/reference/norme-dsn/texte/bloc-S21.G00.79.txt` l. 35-38),
                // de type 04, « Contributions patronales destinées au financement des prestations de prévoyance
                // complémentaire » (l. 155), sous la base 03 de l'Urssaf, une fois par paie (fiche net-entreprises 1265,
                // le tableau des composants par base : « 03 - Assiette brute déplafonnée ; 04 - Contributions patronales »,
                // `atelier/reference/sources/net-entreprises-base-connaissances/net-entreprises-fiche1265-combinaisons-78-79-81-
                // p26v01-20250716.txt` l. 93).
                if c.adhesion.is_none() && !base_04_ecrite && !p.prevoyance_reintegree.est_nul() {
                    base_04_ecrite = true;
                    f.add(droit::rubrique!("S21.G00.79.001"), TypeDeComposant::PrevoyanceComplementairePatronale);
                    f.add(droit::rubrique!("S21.G00.79.004"), ms(p.prevoyance_reintegree, signe));
                }
            } else if c.bloc78 == BaseAssujettie::PrevoyanceSanteRetraite {
                // Les composants de la cotisation, un par assiette (`composants_79`, `CotisationDsn::composant_79`).
                for (type_79, montant) in composants_de_la_base_31(&c)? {
                    f.add(droit::rubrique!("S21.G00.79.001"), *type_79);
                    f.add(droit::rubrique!("S21.G00.79.004"), ms(*montant, signe));
                }
            }
        }
        let exoneration = c.code81.is_some_and(CodeCotisation81::exoneration_sans_montant);
        if c.montant.is_none() && !exoneration {
            continue;
        }
        let org = c.org.clone();
        // La CET patronale : « 146 » en P26V01 (guide Urssaf du 04/06/2026, p. 38) ; « 148 » en P27V01, le 146 y etant
        // « hors CET » (fiche net-entreprises 2556, l. 21 et 83-87). La version en decide (`cotisation_cet_patronale`).
        let code81 = if c.cet { f.norme()?.cotisation_cet_patronale()? } else { code_declare(&c)? };
        f.ecrire_code(code81)?;
        if let Some(o) = &org {
            f.add(droit::rubrique!("S21.G00.81.002"), f.identifiant(o)?);
        }
        if org.is_some() || c.cle_total.is_some() {
            f.add(droit::rubrique!("S21.G00.81.003"), ms(c.base81.ok_or_else(|| socle::fichiers::absent("base81"))?, signe));
        }
        // Sans montant, seule une exoneration passe (`CodeCotisation81::exoneration_sans_montant`) : le nominatif n'en declare que l'assiette.
        if let Some(m) = c.montant {
            f.add(droit::rubrique!("S21.G00.81.004"), ms(m, signe));
        }
        if let Some(insee) = c.code_insee.as_deref() {
            f.add(droit::rubrique!("S21.G00.81.005"), insee);
        }
        if let (Some(_), Some(t)) = (&org, c.taux) {
            // Le taux s'ecrit dans la forme de la norme : sa porte.
            f.add(droit::rubrique!("S21.G00.81.007"), norme::taux(t, 3));
        }
    }
    if base_03(&courant) {
        if let Some(r) = retenue.take() {
            retenue_non_resident(f, r, signe)?;
        }
    }
    if retenue.is_some() {
        return Err(socle::echec::cle(
            format!(
                socle::du_logiciel!("La paie de {} ne déclare aucune base 03 sans affiliation : sa retenue à la source (S21.G00.81 de type 077) \
n'a pas où s'écrire. Rien n'est écrit."),
                qui_contrat(p)
            ),
            "S21.G00.81.001",
        )
        .reclasser(socle::echec::Classe::DefautDuLogiciel));
    }
    if part_taxee.is_some() && !base_91_ecrite {
        return Err(socle::echec::cle(
            format!(
                socle::du_logiciel!("La paie de {} ne déclare aucune base 03 sans affiliation : sa base de taxe sur les salaires au taux normal \
(S21.G00.79 de type 91) n'a pas où s'écrire. Rien n'est écrit."),
                qui_contrat(p)
            ),
            "S21.G00.79.001",
        )
        .reclasser(socle::echec::Classe::DefautDuLogiciel));
    }
    Ok(())
}

/// La cotisation 077 d'un salarie domicilie hors de France : son code et son montant (`bases_et_cotisations`).
fn retenue_non_resident(f: &mut Fichier, retenue: Montant, signe: Signe) -> R<()> {
    f.ecrire_code(droit::code_cotisation::CodeCotisation81::RetenueALaSourceNonResidents)?;
    f.add(droit::rubrique!("S21.G00.81.004"), ms(retenue, signe));
    Ok(())
}

/// S21.G00.50.003, le numero de versement : « Numéro valorisé par le débiteur permettant de distinguer deux versements au
/// même salarié » ; CCH-11 : « Pour un même bloc "Individu - S21.G00.30", il est interdit de déclarer plusieurs blocs
/// « Versement individu - S21.G00.50 » avec un même "Numéro de versement" » ; N [2,2], CSL 00 `[0]*[1-9][0-9]*` (norme
/// DSN 2026.1, bloc 50, p. 243-244 : `atelier/reference/norme-dsn/texte/bloc-S21.G00.50.txt`, lignes 111-126). La norme ne
/// dit rien de l'ordre : le numero est le rang du versement sous l'individu dans ce fichier, les versements du mois
/// d'abord, puis ses regularisations (`generer`). Ce n'est pas le rang du contrat, qui numerote les affiliations (70.012,
/// 78.005) : une regularisation d'un contrat aussi paye ce mois a le rang de ce contrat, et un numero de versement a elle.
/// Il ne se fait que par le premier et le suivant ; il s'ecrit sur deux chiffres par son affichage.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NumeroDeVersement(u8);

impl NumeroDeVersement {
    pub const PREMIER: NumeroDeVersement = NumeroDeVersement(1);
    const DERNIER: u8 = 99;

    /// Le numero qui suit ; au-dela de 99, refus.
    pub fn suivant(self) -> R<NumeroDeVersement> {
        if self.0 >= Self::DERNIER {
            return Err(refus!(
                "Un individu porte un {}e versement dans cette DSN : un numéro de versement s'écrit sur deux \
chiffres, de 01 à 99, et ne sert qu'une fois. Portez une partie des corrections sur une DSN suivante. Rien n'est écrit.",
                u16::from(self.0) + 1
            ).selon(&droit::avis::textes()?.versements_d_un_salarie));
        }
        Ok(NumeroDeVersement(self.0 + 1))
    }
}

impl Display for NumeroDeVersement {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:02}", self.0)
    }
}

/// Le versement de `p` ; ses bases 31 citent les affiliations que le bloc 70 du contrat a ecrites dans la declaration
/// (`affiliation_de_la_base`) ; `numero` : celui du versement (50.003). `bar_de` : le bareme de chaque mois que ses
/// rappels de salaire corrigent (`rappels_du_versement`).
fn bloc_versement(
    f: &mut Fichier, p: &Paie, bar: &BaremeDuMois, bar_de: &mut dyn FnMut(Mois) -> R<std::sync::Arc<BaremeDuMois>>, orgs: &Organismes,
    numero: NumeroDeVersement, taux_pas: Option<&TauxRecu>,
) -> R<()> {
    let e = &p.engagement;
    let periode = e.periode_payee()?;
    // La norme ecrit la periode en deux zones, son debut et sa fin.
    let (debut, fin) = (periode.debut(), periode.fin());
    // « Date à laquelle le débiteur effectue le versement » (`bloc-S21.G00.50.txt`, l. 50-55 ; CCH-13, l. 61-62 : au plus
    // tard le dernier jour du mois suivant) : le jour ou se fait la retenue, celui du taux de PAS de la paie.
    f.add(droit::rubrique!("S21.G00.50.001"), e.date_du_versement()?.jjmmaaaa());
    // Les rappels de salaire verses avec la paie sont de ce versement (BOI-IR-PAS-30-10-50, § 1 : `engagement::rappel`).
    let rappels = &p.rappels;
    f.add(droit::rubrique!("S21.G00.50.002"), norme::montant(remuneration_nette_fiscale(p.net_imposable_verse(), p.non_imposable_verse())));
    f.add(droit::rubrique!("S21.G00.50.003"), numero);
    f.add(droit::rubrique!("S21.G00.50.004"), norme::montant(p.net_verse()? + rappels.iter().map(engagement::rappel::RappelCotise::net_verse).sum::<Montant>()));
    // Le prelevement d'une paie validee est celui qu'elle a ecrit (`Paie::pas`) : la DSN ne le recalcule pas. Un mois
    // sans paie n'en a pas : son versement nul porte le taux qui vaut pour le salarie.
    let v = match &p.pas {
        Some(v) => v.clone(),
        None if p.sans_paie() => pas_du_versement(taux_pas, bar, p.net_imposable, fin, court(p, fin)?)?,
        None => {
            return Err(socle::echec::cle(socle::mots!(
                "La paie de {} pour {} ne porte pas de prélèvement à la source. Revalider l'engagement.",
                p.salarie.id.to_string(),
                e.mois
            ), "pas"))
        }
    };
    f.add(droit::rubrique!("S21.G00.50.006"), v.taux.to_string());
    let type_taux = v.type_taux.ok_or_else(|| absente(droit::rubrique!("S21.G00.50.007")))?;
    f.ecrire_code(type_taux)?;
    if type_taux.transmis() {
        f.add_opt(droit::rubrique!("S21.G00.50.008"), v.identifiant.as_ref())?;
    }
    f.add(droit::rubrique!("S21.G00.50.009"), norme::montant(v.prelevement));
    // La part non imposable du salaire d'un apprenti, et rien d'autre (`bloc-S21.G00.50.txt`, 50.011).
    if !p.non_imposable_verse().est_nul() {
        f.add(droit::rubrique!("S21.G00.50.011"), norme::montant(p.non_imposable_verse()));
    }
    f.add(droit::rubrique!("S21.G00.50.013"), norme::montant(v.montant_soumis));

    // Un mois decoupe : les remunerations de chaque periode elementaire, datees de ses bornes (« La periode a
    // declarer dans le bloc Remuneration est cette periode elementaire de paie, lorsque le logiciel de paie produit
    // effectivement un decoupage », norme 2026.1, § 2.1.3.2, p. 28 ; les mesures d'activite aussi, § 2.1.3.5, p. 29).
    // Un contrat fini avant le mois (un versement de rappels) n'a pas de periode dans ce mois : ses elements « sont à
    // dater de la dernière période de présence dans l'entreprise du salarié, donc à la dernière période d'emploi »
    // (fiche net-entreprises 3381, exemple 4 : un seul bloc 51, aux dates du contrat fini,
    // `net-entreprises-base-connaissances/net-entreprises-fiche3381-indemnites-fin-de-contrat-20260603.txt` l. 915-1060).
    let fini = e.fini_avant_son_mois();
    if !fini {
        for q in p.elementaires() {
            remunerations(f, q, &q.engagement.periode_payee()?, Signe::Plus)?;
        }
    }
    primes_et_indemnites(f, p, &periode, Signe::Plus)?;
    if e.sans_paie() {
        let dates = dates_du_58_du_mois(f, &periode)?;
        dater_le_58(f, dates);
        f.add(droit::rubrique!("S21.G00.58.003"), "03");
        // Un mois sans cachet qui verse un rappel de salaire : son net social (`rappels_du_versement`).
        f.add(droit::rubrique!("S21.G00.58.004"), norme::montant(engagement::rappel::RappelCotise::net_social_de(&p.rappels)));
        if fini {
            return rappels_du_versement(f, p, bar_de, orgs);
        }
        let mut vues: Vec<Option<AdhesionDeLaCotisation>> = Vec::new();
        let mut lues = None;
        for c in cotisations(p, bar)? {
            if c.bloc78 != BaseAssujettie::PrevoyanceSanteRetraite || vues.contains(&c.adhesion) {
                continue;
            }
            vues.push(c.adhesion.clone());
            f.ecrire_code(c.bloc78)?;
            f.add(droit::rubrique!("S21.G00.78.002"), debut.jjmmaaaa());
            f.add(droit::rubrique!("S21.G00.78.003"), fin.jjmmaaaa());
            f.add(droit::rubrique!("S21.G00.78.004"), "0.00");
            if let Some(adhesion) = &c.adhesion {
                let (reference, id) = affiliation_de_la_base(&mut lues, f, bar, orgs, adhesion, p)?;
                f.citer(e.numero.clone(), id, reference);
            }
            if !f.contrat_unique {
                f.add_opt(droit::rubrique!("S21.G00.78.006"), e.numero.clone())?;
            }
            for (type_79, _) in composants_de_la_base_31(&c)? {
                f.add(droit::rubrique!("S21.G00.79.001"), *type_79);
                f.add(droit::rubrique!("S21.G00.79.004"), "0.00");
            }
            f.ecrire_code(code_declare(&c)?)?;
            f.add(droit::rubrique!("S21.G00.81.004"), "0.00");
        }
        return rappels_du_versement(f, p, bar_de, orgs);
    }
    autre_revenu(f, p, bar, &periode, Signe::Plus)?;
    // Le net social de la periode (le versement est date par 50.001 ci-dessus).
    net_social(f, p, &periode, Signe::Plus)?;
    // Les bases d'un mois decoupe, periode elementaire par periode elementaire, datees de ses bornes (78.002, 78.003) :
    // « Pour tout changement intervenant en cours de mois, il convient de ventiler les bases assujetties par periodes »
    // (fiche net-entreprises 1265, l. 52) ; FAQ Agirc-Arrco « Changement de situation en cours de mois ».
    // La retenue d'un salarie domicilie hors de France, une fois pour le versement, sous la premiere periode.
    let mut retenue = v.retenue_non_resident;
    for q in p.elementaires() {
        bases_et_cotisations(f, p, q, bar, orgs, &q.engagement.periode_payee()?, Signe::Plus, NatureDeLaDeclaration::Mensuelle, &[], retenue.take())?;
    }
    rappels_du_versement(f, p, bar_de, orgs)
}

/// LES RAPPELS DE SALAIRE VERSES AVEC LA PAIE `p` (`engagement::rappel::RappelCotise`), sous son versement : pour chacun,
/// ses remunerations (51) et ses bases et cotisations (78, 79, 81), en difference, aux dates du mois qu'il corrige.
/// « Si un employeur verse en juillet un élément de rémunération due au titre du mois d'avril, alors cet élément de
/// rémunération est rattaché au mois d'avril. Il est donc appliqué les taux et plafonds du mois d'avril », et « Si
/// l'erreur porte sur une assiette, la régularisation s'opère en différentiel » (guide Urssaf des regularisations v5.2,
/// § 3.1, `atelier/reference/sources/editeur-dsn/guide-urssaf-regularisation-v5.2-20261019.txt` l. 651-654 et 714). Son
/// net imposable, son prelevement et son net social sont ceux du versement (`bloc_versement`, `net_social`). Une
/// remuneration nulle ne s'ecrit pas. Les codes de cotisation et les affiliations se lisent au bareme du mois rappele
/// (`bar_de`), comme l'agrege (`lignes_regularisees`) : nominatif et agrege concordent base par base. Ses affiliations
/// sont posees sous le contrat (`affiliations_des_mois_rappeles`) ; un code de ce bareme que la norme du mois declare
/// n'admet pas se refuse en le nommant (`Fichier::ecrire_code`).
fn rappels_du_versement(f: &mut Fichier, p: &Paie, bar_de: &mut dyn FnMut(Mois) -> R<std::sync::Arc<BaremeDuMois>>, orgs: &Organismes) -> R<()> {
    let e = &p.engagement;
    for r in &p.rappels {
        let (debut, fin) = (r.periode.debut(), r.periode.fin());
        for &t in e.nat()?.types_remuneration() {
            let montant = match t {
                RemunerationDeChaquePaie::Brute => r.brut,
                RemunerationDeChaquePaie::AssietteChomage => r.assiette_chomage,
                RemunerationDeChaquePaie::SalaireRetabli => r.salaire_retabli,
                RemunerationDeChaquePaie::SalaireDeBase => Montant::ZERO,
            };
            if montant.est_nul() {
                continue;
            }
            f.add(droit::rubrique!("S21.G00.51.001"), debut.jjmmaaaa());
            f.add(droit::rubrique!("S21.G00.51.002"), fin.jjmmaaaa());
            // Le contrat qu'il corrige : celui qu'il nomme (un contrat fini du salarie), sinon celui de la paie qui le porte.
            f.add_opt(droit::rubrique!("S21.G00.51.010"), r.contrat.clone().or_else(|| e.numero.clone()))?;
            f.add(droit::rubrique!("S21.G00.51.011"), t.type_de_remuneration().code());
            f.add(droit::rubrique!("S21.G00.51.013"), ms(montant, Signe::Plus));
        }
        // Sa paie porte le numero du contrat qu'il corrige (`RappelCotise::en_paie`) : ses bases s'y rattachent (78.006) et
        // citent ses affiliations.
        let q = r.en_paie(p);
        let bar = bar_de(r.mois_rappele)?;
        let contrat = if r.contrat.is_some() { &q } else { p };
        bases_et_cotisations(f, contrat, &q, &bar, orgs, &r.periode, Signe::Plus, NatureDeLaDeclaration::Mensuelle, &[], None)?;
    }
    Ok(())
}

/// LES AFFILIATIONS DES MOIS QUE LES RAPPELS DE SALAIRE DE `p` CORRIGENT (`engagement::rappel::RappelCotise`) : ses
/// rattachements a chacun, au bareme de ce mois (`bar_de`), que ses bases citent (`rappels_du_versement`), comme celles
/// d'une regularisation (`affiliations_des_mois_regularises`). `garder` : ceux de ces rappels dont on veut les
/// affiliations (dans la mensuelle, ceux d'un seul contrat, sous son bloc 40).
fn affiliations_des_mois_rappeles(
    p: &Paie, garder: &dyn Fn(&engagement::rappel::RappelCotise) -> bool, orgs: &Organismes, bar_de: &mut dyn FnMut(Mois) -> R<std::sync::Arc<BaremeDuMois>>,
) -> R<Vec<Affiliation>> {
    let mut out = Vec::new();
    for r in p.rappels.iter().filter(|r| garder(r)) {
        let b = bar_de(r.mois_rappele)?;
        // La nature du contrat du mois rappele (`RappelCotise::nature`), que sa paie porte.
        let q = r.en_paie(p);
        let refs = affiliations(orgs, &*q.engagement.nat()?, &b.contributions_du_mois, &r.periode)?;
        out.extend(rattachements(&q, orgs, &b.entreprise.fiche, refs)?);
    }
    Ok(out)
}

/// Un versement tel que la mensuelle l'ecrit pour un contrat : les affiliations du contrat (S21.G00.70.012, 70.013) et
/// les rubriques de son versement (blocs 50 a 81), dans l'ordre ou elles s'ecrivent.
pub struct VersementEcrit {
    pub affiliations: Vec<(IdentifiantDAffiliation, ReferenceDAdhesion)>,
    pub rubriques: Vec<(RubriqueDeLaNorme, String)>,
}

/// CE QU'UNE DSN A DECLARE POUR UN CONTRAT, ecrit depuis la paie qu'elle a declaree (`engagement::etats::paies_declarees`)
/// par les fonctions qui ecrivent la mensuelle de `mois` : ses affiliations (`bloc_70`, le contrat seul sous l'individu,
/// au premier rang) et son versement (`bloc_versement`, dont les bases citent ces affiliations ecrites), qu'une
/// regularisation annule (`versement_declare::de_la_paie`). Un contrat sans numero n'a rien declare : sans lui, aucune
/// affiliation ne s'ecrit, et une base qui en citerait une refuse.
pub fn versement_ecrit(ctx: &Contexte, p: &Paie, mois: Mois) -> R<VersementEcrit> {
    let ctx = &ctx.du_mois(mois)?;
    let ent = &ctx.entreprise;
    let nic = bareme::etablissement_de(ent, &p.salarie)?;
    let orgs = mur::organismes(ctx)?;
    let exoneres = engagement::taxe_apprentissage::MoisExoneresDeTaxe::nouveau(ctx);
    let declare = |m: Mois| -> R<BaremeDuMois> { Ok(BaremeDuMois { deja_declaree: true, ..bar_du(ctx, &orgs, &nic, m, &exoneres)? }) };
    let bar = declare(mois)?;
    let mut bar_de = |m: Mois| -> R<std::sync::Arc<BaremeDuMois>> { Ok(std::sync::Arc::new(declare(m)?)) };
    let urssaf = droit::urssaf::identifiant(ent, &bareme::fiche_de_l_etablissement(ent, &nic)?)?;
    let mut f = Fichier::en_norme(crate::norme::de_la_mensuelle(mois)?).d_un_etablissement(urssaf);
    if let Some(numero) = &p.engagement.numero {
        f.add(droit::rubrique!("S21.G00.40.009"), numero);
        let places = places_par_contrat(&bar)?;
        bloc_70(&mut f, p, &orgs, RangDuContrat::PREMIER, &CompagnieDuContrat::du_mois(&bar, places), NatureDeLaDeclaration::Mensuelle)?;
        let des_mois = affiliations_des_mois_rappeles(p, &|_| true, &orgs, &mut bar_de)?;
        affilier_aux_mois_regularises(&mut f, numero, RangDuContrat::PREMIER, places, des_mois)?;
    }
    let debut_versement = f.lignes.len();
    bloc_versement(&mut f, p, &bar, &mut bar_de, &orgs, NumeroDeVersement::PREMIER, None)?;
    let affiliations = match &p.engagement.numero {
        Some(numero) => affiliations_ecrites(&f, numero)?.into_iter().map(|(reference, id)| (id, reference)).collect(),
        None => Vec::new(),
    };
    Ok(VersementEcrit { affiliations, rubriques: f.lignes.split_off(debut_versement) })
}

/// Les affiliations que CE fichier a deja ecrites pour le contrat `numero` de l'individu en cours :
/// (S21.G00.70.013, S21.G00.70.012).
fn affiliations_ecrites(f: &Fichier, numero: &engagement::numeros::NumeroContrat) -> R<Vec<(ReferenceDAdhesion, IdentifiantDAffiliation)>> {
    const DEBUT_CONTRAT: RubriqueDeLaNorme = droit::rubrique!("S21.G00.40.001");
    const NUMERO_CONTRAT: RubriqueDeLaNorme = droit::rubrique!("S21.G00.40.009");
    const VERSEMENT: RubriqueDeLaNorme = droit::rubrique!("S21.G00.50.001");
    const AFFILIATION: RubriqueDeLaNorme = droit::rubrique!("S21.G00.70.012");
    const REFERENCE: RubriqueDeLaNorme = droit::rubrique!("S21.G00.70.013");
    let rubriques = &f.lignes;
    // L'individu en cours commence a son nom (S21.G00.30.002), que tout individu ecrit (le NIR, S21.G00.30.001, manque
    // a un salarie qui n'en a pas : `ntt::poser_nir`) ; un fichier sans individu (le versement seul) se lit entier.
    let lignes = match rubriques.iter().rposition(|(k, _)| *k == Fichier::NOM) {
        Some(depart) => &rubriques[depart..],
        None => &rubriques[..],
    };
    let mut out = Vec::new();
    let (mut du_contrat, mut id) = (false, None::<IdentifiantDAffiliation>);
    for (k, v) in lignes {
        match *k {
            DEBUT_CONTRAT | VERSEMENT => du_contrat = false,
            NUMERO_CONTRAT => du_contrat = engagement::numeros::NumeroContrat::lire(v)? == *numero,
            AFFILIATION if du_contrat => id = Some(IdentifiantDAffiliation::lire(v)?),
            REFERENCE if du_contrat => {
                if let Some(i) = id.take() {
                    out.push((ReferenceDAdhesion::lire(v)?, i));
                }
            }
            _ => {}
        }
    }
    Ok(out)
}

/// L'annulation de ce qui a ete DECLARE : les lignes des `blocs` du versement declare, montants
/// changes de signe, le reste tel quel. 78.005 cite une affiliation (70.012) du versement declare : elle se lit en sa
/// reference, le 70.013 que le depot ecrivait sous ce 70.012 (`VersementDeclare::affiliations`), puis cite
/// l'affiliation que le bloc 70 du contrat a ecrite dans ce fichier sous la meme reference (`affiliations_ecrites`) ;
/// son numero n'y est pas forcement le meme (le rang du contrat, l'annee). La ligne annulee porte la reference meme du
/// depot, pas l'adhesion d'une cotisation : elle ne passe pas par `affiliation_citee`. LA CET PATRONALE S'ANNULE SOUS LE
/// CODE DE LA VERSION DE CE FICHIER (`cet_declaree_en_146`) : la paie corrigee la redeclare sous lui. `bar_o` : le bareme
/// du mois d'origine, d'ou se lit son taux.
fn annuler_le_declare(f: &mut Fichier, r: &Regularisation, bar_o: &BaremeDuMois, blocs: &[&str]) -> R<()> {
    let d = &r.declare;
    let numero = r.apres.engagement.numero.clone().ok_or_else(|| absente(droit::rubrique!("S21.G00.40.009")))?;
    let ecrites = affiliations_ecrites(f, &numero)?;
    let lignes: Vec<(RubriqueDeLaNorme, String)> = d.blocs(blocs).cloned().collect();
    let cet = cet_declaree_en_146(&lignes, r, bar_o)?;
    for (i, (k, v)) in lignes.into_iter().enumerate() {
        if cet.contains(&i) {
            let code = f.norme()?.cotisation_cet_patronale()?;
            f.ecrire_code(code)?;
        } else if k == droit::rubrique!("S21.G00.78.005") {
            let citee = IdentifiantDAffiliation::lire(&v)?;
            let reference = d.affiliations.iter().find(|(id, _)| *id == citee).map(|(_, rf)| rf.clone()).ok_or_else(|| {
                refus!(
                    "Correction de {} (contrat {}) : {} cite l'affiliation {} en S21.G00.78.005 sans la \
déclarer dans les blocs 70 du contrat. L'annulation ne sait pas à quoi la rattacher. Rien n'est écrit.",
                    r.mois, numero, d.dit(), citee
                )
            })?;
            let id = ecrites.iter().find(|(rf, _)| *rf == reference).map(|(_, i)| i.clone()).ok_or_else(|| {
                refus!(
                    "Correction de {} (contrat {}) : {} rattachait une base à l'adhésion {} \
(S21.G00.70.013), que le contrat ne déclare plus dans cette DSN. L'annulation ne sait pas à quelle affiliation la \
rattacher. Rien n'est écrit.",
                    r.mois, numero, d.dit(), reference
                )
            })?;
            f.citer(Some(numero.clone()), id, reference);
        } else if crate::versement_declare::est_un_montant(k) == Some(true) {
            let m: Montant = socle::grandeurs::lu::norme(&v).ok_or_else(|| crate::versement_declare::illisible(k, &v, &d.dit()))?;
            f.add(k, ms(m, Signe::Moins));
        } else {
            f.add(k, v);
        }
    }
    Ok(())
}

/// Les rangs, dans `lignes` (les blocs qu'une DSN a declares), des S21.G00.81.001 de code 146 qui portent la CET patronale : une
/// DSN de 2026 la declare sous 146, dans un bloc a elle (`cotisations`), a son propre taux (81.007) ; a partir de 2027 le
/// 146 est « hors CET » et le 148 est le sien, regularisations comprises : « Une correction du code 148 est attendue si la
/// régularisation impacte la CET » (fiche net-entreprises 2556, que cite `droit::norme_dsn::CodeDeLaCet`). Une CET de 2026
/// partie sous 146 s'annule donc sous 148 dans une DSN de 2027.
fn cet_declaree_en_146(lignes: &[(RubriqueDeLaNorme, String)], r: &Regularisation, bar_o: &BaremeDuMois) -> R<Vec<usize>> {
    use droit::natures::ListeDeLaNorme as _;
    let code = droit::rubrique!("S21.G00.81.001");
    let en_146: Vec<usize> = lignes.iter().enumerate().filter(|(_, (k, v))| *k == code && v == AGIRC_ARRCO_PATRONALE_T2.code_de_la_norme()).map(|(i, _)| i).collect();
    if en_146.is_empty() {
        return Ok(en_146);
    }
    let pile = bareme_de(&r.avant, bar_o)?;
    // Sa propre ligne (un permanent, un non-cadre), ou fondue dans les tranches d'un cadre intermittent (`sans_la_cet`).
    let la_sienne = pile.rubrique(&droit::forme_bareme::CET).and_then(|x| x.taux_pat.as_ref()).map(|t| t.taux());
    let fondues = LIGNES_AGIRC_ARRCO.into_iter().filter_map(|id| pile.rubrique(&id)?.cet_si_depasse.as_ref().map(|c| c.pat.taux()));
    let taux: Vec<Taux> = la_sienne.into_iter().chain(fondues).collect();
    let mut cet = Vec::new();
    for i in en_146 {
        let suite = lignes[i + 1..].iter().take_while(|(k, _)| *k != code);
        for (k, v) in suite.filter(|(k, _)| *k == droit::rubrique!("S21.G00.81.007")) {
            let t: Taux = socle::grandeurs::lu::norme(v).ok_or_else(|| crate::versement_declare::illisible(*k, v, &r.declare.dit()))?;
            if taux.contains(&t) {
                cet.push(i);
            }
        }
    }
    Ok(cet)
}

/// Les blocs 58 du versement d'une correction : le type 03 (montant net social), et les autres, qui le suivent. Norme DSN 2026.1, S21.G00.58.003
/// (`atelier/reference/norme-dsn/texte/bloc-S21.G00.60.txt`, l. 14-18, p. 265) : pour le montant net social, « la date de
/// debut (S21.G00.58.001) et la date de fin (S21.G00.58.002) de periode de rattachement sont a renseigner en periode
/// de versement ». BOSS, montant net social, Q 35 et Q 41 (`atelier/reference/sources/montant-net-social/
/// boss-montant-net-social-20261001.txt`, l. 476-492 et 552-571) : un rappel ou une reprise se prend dans le montant net
/// social « du mois lors duquel ce rappel ou ce versement est effectue » ; si seul le montant net social declare etait
/// faux, la correction se rattache a la periode d'emploi concernee, « en precisant quel etait le montant net social
/// effectivement verse au titre de cette periode ». D'ou deux parts :
///
/// - **ce qui a ete verse ne change pas** (`apres.net_a_payer` = le net deja verse, lu sur le bulletin) : seul le
///   declare peut etre faux ; l'annulation du 58 depose et le 58 recalcule, aux dates de la periode d'origine (la
///   periode de son versement d'origine) ;
/// - **la correction verse ou reprend** (net a payer different) : le montant net social de ce qui a ete paye est le
///   net deja verse moins ce que la paie d'origine payait hors du montant net social (remboursements de frais,
///   acompte : `avant.net_a_payer - avant.net_social`, qui ne dependent que des lignes saisies). S'il differe du
///   declare (un depot qui portait le net a payer), le 58 depose s'annule et ce montant se declare,
///   aux dates d'origine ; la difference avec le montant net social corrige se declare aux dates du mois du versement,
///   du premier au dernier jour du mois de la correction (montant net social, Q 35 : un rappel se
///   rattache a la periode de son versement ; ici le mois de `S21.G00.50.001`, `fin_mois`).
///
/// Une correction deja portee a pu declarer un rappel aux dates de son propre mois (`declare.rappels_net_social`) :
/// le montant net social d'origine est ce qui a ete paye moins ces rappels.
fn blocs_58_de_la_correction(f: &mut Fichier, r: &Regularisation, periode: &Periode, fin_mois: Jour) -> R<()> {
    let (avant, apres) = (&r.avant, &r.apres);
    // Ce que des corrections deja portees ont declare aux dates du mois de leur versement : le montant net social de la
    // periode d'origine ne le reprend pas.
    let rappels = r.declare.rappels_net_social;
    // LES AUTRES ELEMENTS EN NET (les heures en plus exonerees d'impot, les indemnites journalieres subrogees, la part
    // exoneree d'une indemnite de rupture) suivent le montant net social, dates comme lui (« datées en période de
    // versement », fiche net-entreprises 2066) : ce qui a ete verse ne change pas, le declare s'annule et le juste se
    // declare, a la periode d'origine ; la correction verse ou reprend, la difference se declare au mois du versement
    // (meme fiche, cas d'exemple n° 1b : 373,28 declares en fevrier pour 466,59 dus, la difference part avec mars). Un
    // contrat ajoute n'avait rien declare.
    let des_rappels = |t: &str| r.declare.rappels_en_net.get(t).copied().into_iter().sum::<Montant>();
    let declares = if r.ajoute() { BTreeMap::new() } else { autres_elements_en_net(avant, r.mois)? };
    let justes = autres_elements_en_net(apres, r.mois)?;
    let types: std::collections::BTreeSet<&'static str> = declares.keys().chain(justes.keys()).chain(r.declare.rappels_en_net.keys()).copied().collect();
    let montant_de = |de: &BTreeMap<&'static str, Montant>, t: &str| de.get(t).copied().into_iter().sum::<Montant>();
    // Le 58 de la paie d'origine se date de son versement (sa fin de periode, 50.001 de la DSN d'origine) en norme 2027.
    let d_origine = dates_du_58(f, periode, &periode.fin())?;
    let origine = |f: &mut Fichier, montant: Montant, autres: &BTreeMap<&'static str, Montant>| {
        let dates = dates_du_58_declare(r, d_origine);
        for t in &types {
            let declare = montant_de(&declares, t) - des_rappels(t);
            if !declare.est_nul() {
                ecrire_le_58_annule(f, &dates, t, declare);
            }
        }
        ecrire_le_58_annule(f, &dates, NET_SOCIAL, r.declare.net_social);
        for t in &types {
            let juste = montant_de(autres, t) - des_rappels(t);
            if !juste.est_nul() {
                bloc_58(f, Some(d_origine), t, juste, Signe::Plus);
            }
        }
        bloc_58(f, Some(d_origine), NET_SOCIAL, montant, Signe::Plus);
    };
    // UN CONTRAT AJOUTE (rien de declare, rien de verse : `produire_regularisations::ajout`) : pas de 58 d'origine a
    // annuler ni a redeclarer ; tout son montant net social est verse par la correction, aux dates du mois du versement
    // (BOSS, montant net social, Q 35 : « du mois lors duquel ce rappel ou ce versement est effectue »).
    let ajoute = r.declare.lignes.is_empty() && r.declare.declaree.is_none() && r.net_deja_verse.est_nul();
    // Les rappels de salaire que la paie verse sont de son versement : ses nets les comptent (`Paie::net_social_verse`).
    if !ajoute && apres.net_a_payer_verse() == r.net_deja_verse {
        origine(f, apres.net_social_verse() - rappels, &justes);
        return Ok(());
    }
    let paye = if ajoute { Montant::ZERO } else { r.net_deja_verse - (avant.net_a_payer_verse() - avant.net_social_verse()) };
    if !ajoute && paye - rappels != r.declare.net_social {
        origine(f, paye - rappels, &declares);
    }
    let d_versement = dates_du_58(f, &Periode::du_au(fin_mois.mois_civil().premier_jour(), fin_mois)?, &fin_mois)?;
    for t in &types {
        let difference = montant_de(&justes, t) - montant_de(&declares, t);
        if !difference.est_nul() {
            bloc_58(f, Some(d_versement), t, difference, Signe::Plus);
        }
    }
    bloc_58(f, Some(d_versement), NET_SOCIAL, apres.net_social_verse() - paye, Signe::Plus);
    Ok(())
}

/// Les dates (58.001, 58.002) d'un 58 du versement d'origine, telles qu'il les a declarees. Un 58 d'origine sans dates (le
/// cas nominal de 2027, `dates_du_58_du_mois`) heritait de la date de SON versement : annule tel quel, il heriterait de
/// celle de la correction. Il recoit donc les dates du versement d'origine (`origine`), comme le complement qui le suit
/// (fiche net-entreprises 2983 : la correction d'un MNS se rattache « a la date du mois du versement auquel ce MNS etait
/// associe »).
fn dates_du_58_declare(r: &Regularisation, origine: Periode) -> Vec<(RubriqueDeLaNorme, String)> {
    let ecrites: Vec<_> = r.declare.blocs(&["58"]).take_while(|(k, _)| *k != droit::rubrique!("S21.G00.58.003")).cloned().collect();
    if ecrites.is_empty() {
        return vec![(droit::rubrique!("S21.G00.58.001"), origine.debut().jjmmaaaa()), (droit::rubrique!("S21.G00.58.002"), origine.fin().jjmmaaaa())];
    }
    ecrites
}

/// L'annulation du 58 de type `type_58` declare `montant`, aux dates `dates` (`dates_du_58_declare`).
fn ecrire_le_58_annule(f: &mut Fichier, dates: &[(RubriqueDeLaNorme, String)], type_58: &str, montant: Montant) {
    for (k, v) in dates {
        f.add(*k, v.clone());
    }
    bloc_58(f, None, type_58, montant, Signe::Moins);
}

/// `bar_o` : le bareme du mois d'origine, d'ou se recalculent ses bases ; elles citent (78.005) les affiliations que le
/// bloc 70 du contrat a ecrites dans cette declaration, pour la meme adhesion (`affiliation_citee`). `numero` : celui du
/// versement (50.003), qui n'est jamais celui d'un autre versement de l'individu (`NumeroDeVersement`). `bar_de` : le
/// bareme de chaque mois que les rappels de salaire de la paie corrigee corrigent (`rappels_du_versement`).
fn bloc_regularisation(
    f: &mut Fichier, r: &Regularisation, bar_o: &BaremeDuMois, bar_de: &mut dyn FnMut(Mois) -> R<std::sync::Arc<BaremeDuMois>>,
    orgs: &Organismes, numero: NumeroDeVersement, pas_c: &PrelevementDeLaCorrection, fin_mois: Jour,
) -> R<()> {
    // `avant` ne donne ici que l'engagement declare (ses bornes, s'il est sans paie) : les montants annules sont ceux
    // du versement declare (`r.declare`), pas ceux d'un recalcul.
    let (avant, apres) = (&r.avant, &r.apres);
    let periode = avant.engagement.periode_payee()?;
    // La paie corrigee se rattache a la periode du contrat corrige : ses dates ont pu changer (fiche
    // net-entreprises 1952 ; cahier technique DSN 2026.1, §2.1.3.6). L'annulation recopie le declare, a ses dates.
    let corrigee = apres.engagement.periode_payee()?;
    // Le prelevement du versement de la correction est celui que l'engagement rend (`prelevement_de_la_correction`) :
    // la DSN ne le calcule pas.
    let d_ni = remuneration_nette_fiscale(apres.net_imposable_verse(), apres.non_imposable_verse())
        - remuneration_nette_fiscale(r.declare.net_imposable, r.declare.non_imposable);
    let d_net = apres.net_verse_avec_les_rappels()? - r.declare.net_verse;
    f.add(droit::rubrique!("S21.G00.50.001"), fin_mois.jjmmaaaa());
    f.add(droit::rubrique!("S21.G00.50.002"), norme::montant(d_ni));
    f.add(droit::rubrique!("S21.G00.50.003"), numero);
    f.add(droit::rubrique!("S21.G00.50.004"), norme::montant(d_net));
    let v = &pas_c.versement;
    f.add(droit::rubrique!("S21.G00.50.006"), v.taux.to_string());
    let type_taux = v.type_taux.ok_or_else(|| absente(droit::rubrique!("S21.G00.50.007")))?;
    f.ecrire_code(type_taux)?;
    if type_taux.transmis() {
        f.add_opt(droit::rubrique!("S21.G00.50.008"), v.identifiant.as_ref())?;
    }
    let indu = pas_c.indu();
    f.add(droit::rubrique!("S21.G00.50.009"), if indu { "0.00".into() } else { norme::montant(v.prelevement) });
    let d_non_imposable = apres.non_imposable_verse() - r.declare.non_imposable;
    if !d_non_imposable.est_nul() {
        f.add(droit::rubrique!("S21.G00.50.011"), norme::montant(d_non_imposable));
    }
    f.add(droit::rubrique!("S21.G00.50.013"), if indu { "0.00".into() } else { norme::montant(v.montant_soumis) });

    annuler_le_declare(f, r, bar_o, &["51", "53"])?;
    // Une paie d'apres `sans_paie` ecrit ses blocs 51 et 53 a 0.00 : la norme prevoit un montant 51.013 egal a « 0.00 »
    // (CCH-11 et CCH-13 de S21.G00.51.001-002 ne s'appliquent qu'a un montant « différent de 0.00 ») et le format de
    // 53.002 l'admet (`-?[0]*(0|[1-9][0-9]*)\.[0-9]{2}`) ; seul 51.012 refuse le zero (CCH-12), et il ne s'ecrit pas
    // (cahier technique 2027.1, `atelier/reference/norme-dsn/texte-2027/bloc-S21.G00.51.txt` et `bloc-S21.G00.53.txt`).
    // Un mois decoupe redeclare chacune de ses periodes a ses dates, comme sa DSN l'aurait fait (`bloc_versement`).
    for q in apres.elementaires() {
        let sienne = if apres.periodes.is_empty() { corrigee } else { q.engagement.periode_payee()? };
        remunerations(f, q, &sienne, Signe::Plus)?;
    }
    if !avant.sans_paie() {
        annuler_le_declare(f, r, bar_o, &["54"])?;
    }
    if !apres.engagement.sans_paie() {
        autre_revenu(f, apres, bar_o, &corrigee, Signe::Plus)?;
    }
    if indu {
        let (taux_o, preleve) = match pas_c.prelevement {
            Some(p) => p,
            None => {
                return Err(refus_avec(
                    engagement::etats::phrase_sans_taux_d_origine(r.mois, &documents::tableaux_export::qui_souple(&apres.salarie)),
                    Lieu { chemin: Some(format!("{}/{}", documents::DossierDuMois::Sorties.chemin(r.mois), r.declare.dit())), ..Lieu::default() },
                ))
            }
        };
        f.add(droit::rubrique!("S21.G00.56.001"), format!("{:02}{:04}", r.mois.numero(), r.mois.annee()));
        f.add(droit::rubrique!("S21.G00.56.002"), "03");
        f.add(droit::rubrique!("S21.G00.56.003"), norme::montant(d_ni));
        f.add(droit::rubrique!("S21.G00.56.006"), taux_o);
        f.add(droit::rubrique!("S21.G00.56.007"), norme::montant(preleve));
        f.add(droit::rubrique!("S21.G00.56.010"), norme::montant(d_ni));
    }
    blocs_58_de_la_correction(f, r, &periode, fin_mois)?;
    // Ce qui a ete declare s'annule, rappels de salaire compris ; la paie corrigee redeclare ses propres bases, puis ses
    // rappels (`rappels_du_versement`) : une correction ne retire jamais un rappel verse.
    if !avant.sans_paie() {
        annuler_le_declare(f, r, bar_o, &["78", "79", "81"])?;
    }
    if !apres.engagement.sans_paie() {
        for q in apres.elementaires() {
            let sienne = if apres.periodes.is_empty() { corrigee } else { q.engagement.periode_payee()? };
            bases_et_cotisations(f, apres, q, bar_o, orgs, &sienne, Signe::Plus, NatureDeLaDeclaration::Mensuelle, &[], None)?;
        }
    }
    rappels_du_versement(f, apres, bar_de, orgs)
}

// ------------------------------------------- l'agrege de ce qui a ete declare
//
// Le bordereau Urssaf du mois d'origine (`lignes_regularisees`), les versements 20 (`cumuler_le_declare`) et le bloc 55
// d'une regularisation portent la MEME difference que le nominatif : « corrige moins declare »
// Le declare se recompose depuis les lignes 78 et 81 deposees du contrat (`r.declare`), lues
// par ce que la pile de bareme du contrat dit de chacune : quelle base porte un bloc 78 (78.004) ou une cotisation
// (81.003), a quelle cle de totalisation va une cotisation. Ce qui ne s'y retrouve pas sans ambiguite REFUSE (regle 1),
// en nommant le CTP ou la cotisation : on ne retombe pas sur la paie d'avant refaite.

/// Ce que le bareme dit d'une ligne 81, reconnue a son code (81.001) et a son organisme (81.002, vide sans lui).
#[derive(Clone, Debug, PartialEq)]
enum Role81 {
    /// Une cotisation : sa cle de totalisation, et la base que porte son 81.003 quand elle l'ecrit.
    Cotisation { cle: CleDeTotalisation, base: Option<Assiette> },
    /// Une part de la reduction generale (« urssaf », « chomage », « retraite ») et sa cle de totalisation.
    Reduction { part: &'static str, cle: CleDeTotalisation },
}

impl Role81 {
    fn cle(&self) -> CleDeTotalisation {
        match self {
            Role81::Cotisation { cle, .. } | Role81::Reduction { cle, .. } => *cle,
        }
    }
}

/// La lecture que la pile de bareme d'un contrat donne de ses lignes deposees : (code, organisme, role) des lignes 81,
/// (bloc 78, base78) des blocs 78. Le meme bareme que `cotisations` : `bareme_de`, plus les contributions du mois et
/// les trois parts de la reduction generale.
struct Lecture {
    /// Le code 81.001, l'organisme 81.002 (`None` : la ligne n'en porte pas), et ce que la ligne porte.
    roles: Vec<(CodeCotisation81, Option<OrganismeDeLaDsn>, Role81)>,
    blocs: Vec<(BaseAssujettie, Assiette)>,
}

fn lecture(p: &Paie, bar: &BaremeDuMois) -> R<Lecture> {
    let contribs = bar.contributions_du_mois.clone();
    let pile = bareme_de(p, bar)?;
    let mut l = Lecture { roles: Vec::new(), blocs: Vec::new() };
    for c in &pile.cotisations_dsn {
        l.blocs.push((c.bloc78, c.base78));
        let Some(code) = c.code81 else { continue };
        let org = c.org.clone();
        let cle_total = c.cle_total;
        // 81.003 s'ecrit avec un organisme ou une cle de totalisation (`bases_et_cotisations`) ; il porte la base du
        // taux, pas celle d'une cotisation faite de lignes du bulletin.
        let base = if (org.is_some() || cle_total.is_some()) && c.lignes.as_ref().is_none_or(Vec::is_empty) && c.taux.is_some() {
            Some(c.base.ok_or_else(|| socle::fichiers::absent("base"))?)
        } else {
            None
        };
        // La cle de totalisation, sinon le code (`totaux_bordereau`).
        let cle = match cle_total {
            Some(cle) => cle,
            None => code.into(),
        };
        l.roles.push((code, org, Role81::Cotisation { cle, base }));
    }
    let nat = p.engagement.nat()?;
    let nature = nat.section_des_organismes();
    for contrib in &contribs {
        if !nat.stage() && contrib.natures.contains_key(&nature) {
            l.blocs.push((BaseAssujettie::PrevoyanceSanteRetraite, Assiette::Zero));
            let code = CodeCotisation81::PrevoyanceAssuranceMutuelle;
            l.roles.push((code, None, Role81::Cotisation { cle: code.into(), base: None }));
        }
    }
    let org = |code: CodeCotisation81, pour: &str| -> R<Option<OrganismeDeLaDsn>> { Ok(Some(org_de(&pile, code, pour)?)) };
    l.blocs.push((BaseAssujettie::BruteDeplafonnee, Assiette::Brut));
    // Les trois parts de la reduction generale, pour une paie qui en a une (`cotisations` ne les ecrit qu'alors).
    if p.reduction_generale.as_ref().is_some_and(|r| !r.montant.est_nul()) {
        let dsn = pile.dsn_de_la_reduction()?;
        for (code, org, part, cle) in [
            (dsn.code81_urssaf, org(CodeCotisation81::AssuranceMaladie, PART_URSSAF)?, "urssaf", dsn.cle_total_urssaf),
            (dsn.code81_chomage, org(CodeCotisation81::AssuranceChomage, PART_CHOMAGE)?, "chomage", dsn.cle_total_chomage),
            (dsn.code81_retraite, None, "retraite", dsn.code81_retraite.into()),
        ] {
            l.roles.push((code, org, Role81::Reduction { part, cle }));
        }
    }
    // Les heures en plus : la reduction salariale et la deduction patronale, a l'Urssaf (`cotisations`).
    for code in [CODE81_REDUCTION_HEURES, CODE81_DEDUCTION_HEURES] {
        l.roles.push((code, org(CodeCotisation81::AssuranceMaladie, HEURES_EN_PLUS)?, Role81::Cotisation { cle: code.into(), base: None }));
    }
    Ok(l)
}

/// LES VERSEMENTS DE MOBILITE D'UN BORDEREAU : une ligne par sorte, population, commune et taux, celui d'un artiste reduit
/// (`droit::regles::Regles::au_tarif_d_un_artiste`), sur l'assiette de la paie (abattue sous deduction forfaitaire,
/// `cle_abattue`). Le code INSEE de la commune est exige sur chacune (norme DSN, S21.G00.23.006, CCH-11 : « 820 », « 822 »,
/// « 900 », « 901 », « 921 », « 927 »).
#[derive(Default)]
struct Mobilites(Vec<(CodeCtp, droit::fiche::CodeInsee, Taux, Montant)>);

impl Mobilites {
    fn porter(&mut self, ctp: CodeCtp, commune: droit::fiche::CodeInsee, taux: Taux, assiette: Montant) {
        match self.0.iter_mut().find(|(k, co, t, _)| *k == ctp && *co == commune && *t == taux) {
            Some((_, _, _, somme)) => *somme += assiette,
            None => self.0.push((ctp, commune, taux, assiette)),
        }
    }

    /// Ceux que la paie `p` doit : sa pile de bareme les nomme (`bareme::bareme_vm`, ses lignes sous la base 57).
    fn dus(&mut self, p: &Paie, bar: &BaremeDuMois) -> R<()> {
        let pile = bareme_de(p, bar)?;
        let de_l_artiste = PopulationDuBordereau::de(p)? == PopulationDuBordereau::Artiste;
        let bases_de_p = bases(p)?;
        for c in pile.cotisations_dsn.iter().filter(|c| c.bloc78 == BaseAssujettie::VersementMobilite && !mobilite_non_calculee(p, c)) {
            let sorte = c.code81.and_then(bareme::SorteDeMobilite::du_code81).ok_or_else(|| socle::fichiers::absent("cotisations_dsn[57].code81"))?;
            let commune = c.code_insee.clone().ok_or_else(|| socle::fichiers::absent("cotisations_dsn[57].code_insee"))?;
            let taux = c.taux.as_ref().ok_or_else(|| socle::fichiers::absent("cotisations_dsn[57].taux"))?.taux();
            let a = base(&bases_de_p, cle_abattue(p, BaseAssujettie::VersementMobilite, c.base.ok_or_else(|| socle::fichiers::absent("cotisations_dsn[57].base"))?)?)?;
            self.porter(sorte.ctp(de_l_artiste)?, commune, taux, a);
        }
        Ok(())
    }

    /// Ceux que la DSN deposee `d` a declares pour la part `part`, retires : l'assiette, la commune et le taux de
    /// ses lignes 81 (S21.G00.81.003, 005 et 007). La paie ne garde pas la commune : c'est celle de la fiche d'aujourd'hui.
    fn retirer_les_declares(&mut self, d: &crate::versement_declare::VersementDeclare, part: &PartDeclaree) -> R<()> {
        let de_l_artiste = PopulationDuBordereau::de(&part.situation)? == PopulationDuBordereau::Artiste;
        for l in lignes_declarees(d, part)?.1 {
            let Some(sorte) = bareme::SorteDeMobilite::du_code81(l.code) else { continue };
            let manque = |k: RubriqueDeLaNorme| refus!("La DSN déposée {} déclare un versement mobilité ({}) sans {}.", d.dit(), l.code, k);
            let assiette = l.base.ok_or_else(|| manque(droit::rubrique!("S21.G00.81.003")))?;
            let commune = l.commune.clone().ok_or_else(|| manque(droit::rubrique!("S21.G00.81.005")))?;
            let taux = l.taux.ok_or_else(|| manque(droit::rubrique!("S21.G00.81.007")))?;
            self.porter(sorte.ctp(de_l_artiste)?, commune, taux, -assiette);
        }
        Ok(())
    }

    fn lignes(self) -> R<Vec<LigneBordereau>> {
        let mut lignes = Vec::new();
        for (ctp, commune, taux, assiette) in self.0 {
            let v = droit::regles::declare(assiette)?;
            if !v.est_nul() {
                lignes.push(ligne(ctp, QualifiantDAssiette::AutreAssiette, Some(TauxDeLaLigne::Mobilite(taux)), Some(v), None, Some(commune)));
            }
        }
        Ok(lignes)
    }
}

/// Une ligne 81 deposee, avec le bloc 78 qui la porte.
struct Ligne81 {
    code: CodeCotisation81,
    /// 81.002, `None` : la ligne n'en porte pas.
    org: Option<OrganismeDeLaDsn>,
    base: Option<Montant>,
    montant: Option<Montant>,
    /// 81.005 et 81.007, que lisent les versements de mobilite declares (`Mobilites::retirer_les_declares`).
    commune: Option<droit::fiche::CodeInsee>,
    taux: Option<Taux>,
    /// Le bloc 78 en cours cite une affiliation (78.005) : la ligne est d'une adhesion.
    affiliee: bool,
}

/// UNE PART DE CE QU'UNE DSN A DECLARE POUR LE CONTRAT D'UNE REGULARISATION (`Regularisation::declare`), au mois auquel
/// elle se rattache : celle du mois corrige (une par periode elementaire d'un mois decoupe, que la mensuelle a declaree a
/// ses dates, sous sa propre situation : `bloc_versement`), ou celle des rappels de salaire que la paie declaree versait pour un mois
/// d'avant, que `rappels_du_versement` a ecrits aux dates de ce mois (51.001, 78.002). L'agrege retranche chacune sous
/// son mois, comme le nominatif l'annule a ses dates (`annuler_le_declare`) : « Si l'erreur porte sur une assiette, la
/// régularisation s'opère en différentiel » (guide Urssaf des regularisations v5.2, § 3.1,
/// `atelier/reference/sources/editeur-dsn/guide-urssaf-regularisation-v5.2-20261019.txt` l. 714).
struct PartDeclaree {
    /// Le mois auquel elle se rattache.
    mois: Mois,
    /// La paie dont elle lit la situation (nature, statut, pile de bareme) : la paie declaree, ou son rappel de ce mois
    /// en paie (`RappelCotise::en_paie`).
    situation: Paie,
    /// Le premier jour, tel qu'il s'ecrit, de chaque rappel de la paie declaree, et le mois qu'il corrige ; un bloc
    /// d'un autre jour est du mois corrige (`corrige`).
    rappels: Vec<(String, Mois)>,
    corrige: Mois,
    /// D'un mois decoupe, le premier jour de sa periode, tel qu'il s'ecrit : ses blocs sont ceux de ce jour.
    periode: Option<String>,
}

impl PartDeclaree {
    /// Les parts de ce que la DSN a declare pour le contrat de `r` : celle du mois corrige, puis une par mois que les
    /// rappels de la paie declaree corrigent (`r.avant.rappels`), lue a la situation du premier d'entre eux.
    fn de(r: &Regularisation) -> R<Vec<PartDeclaree>> {
        let rappels: Vec<(String, Mois)> = r.avant.rappels.iter().map(|x| (x.periode.debut().jjmmaaaa(), x.mois_rappele)).collect();
        let mut out = Vec::new();
        for q in r.avant.elementaires() {
            let periode = match r.avant.periodes.is_empty() {
                true => None,
                false => Some(q.engagement.periode_payee()?.debut().jjmmaaaa()),
            };
            out.push(PartDeclaree { mois: r.mois, situation: q.clone(), rappels: rappels.clone(), corrige: r.mois, periode });
        }
        for x in &r.avant.rappels {
            if out.iter().any(|p| p.mois == x.mois_rappele) {
                continue;
            }
            out.push(PartDeclaree { mois: x.mois_rappele, situation: x.en_paie(&r.avant), rappels: rappels.clone(), corrige: r.mois, periode: None });
        }
        Ok(out)
    }

    /// Le bloc qui commence le jour `debut` (51.001, 78.002, tel qu'il s'ecrit) est-il de cette part ?
    fn porte(&self, debut: &str) -> bool {
        let mois = match self.rappels.iter().find(|(d, _)| d == debut) {
            Some((_, m)) => *m,
            None => self.corrige,
        };
        mois == self.mois && self.periode.as_ref().is_none_or(|p| p == debut)
    }
}

/// Le brut de la part `part` du versement declare : ses S21.G00.51.013 de type 001 (51.011) dont le premier jour
/// (51.001) est de la part ; aucun : elle n'a declare aucun brut.
fn brut_declare(d: &crate::versement_declare::VersementDeclare, part: &PartDeclaree) -> R<Montant> {
    const DEBUT_51: RubriqueDeLaNorme = droit::rubrique!("S21.G00.51.001");
    const TYPE_51: RubriqueDeLaNorme = droit::rubrique!("S21.G00.51.011");
    const MONTANT_51: RubriqueDeLaNorme = droit::rubrique!("S21.G00.51.013");
    let (mut de_la_part, mut brute) = (false, false);
    let mut brut = Montant::ZERO;
    for (k, v) in d.blocs(&["51"]) {
        match *k {
            DEBUT_51 => de_la_part = part.porte(v),
            TYPE_51 => brute = v == TypeDeRemuneration::Brute.code(),
            MONTANT_51 if de_la_part && brute => {
                brut += socle::grandeurs::lu::norme::<Montant>(v).ok_or_else(|| crate::versement_declare::illisible(*k, v, &d.dit()))?;
            }
            _ => {}
        }
    }
    Ok(brut)
}

/// La prevoyance reintegree que la part `part` du versement declare a declaree : le composant 04 (79.001, 79.004) de ses
/// bases 03 (78.001) dont le premier jour (78.002) est de la part ; elle s'ecrit une fois par periode, sous la base 03 de
/// l'Urssaf.
fn prevoyance_declaree(d: &crate::versement_declare::VersementDeclare, part: &PartDeclaree) -> R<Montant> {
    const CODE_78: RubriqueDeLaNorme = droit::rubrique!("S21.G00.78.001");
    const DEBUT_78: RubriqueDeLaNorme = droit::rubrique!("S21.G00.78.002");
    const TYPE_79: RubriqueDeLaNorme = droit::rubrique!("S21.G00.79.001");
    const MONTANT_79: RubriqueDeLaNorme = droit::rubrique!("S21.G00.79.004");
    let (mut base_03, mut de_la_part, mut prevoyance) = (false, false, false);
    let mut somme = Montant::ZERO;
    for (k, v) in d.blocs(&["78", "79"]) {
        match *k {
            CODE_78 => base_03 = v == BaseAssujettie::BruteDeplafonnee.code(),
            DEBUT_78 => de_la_part = part.porte(v),
            TYPE_79 => prevoyance = v == TypeDeComposant::PrevoyanceComplementairePatronale.code(),
            MONTANT_79 if base_03 && de_la_part && prevoyance => {
                somme += socle::grandeurs::lu::norme::<Montant>(v).ok_or_else(|| crate::versement_declare::illisible(*k, v, &d.dit()))?;
            }
            _ => {}
        }
    }
    Ok(somme)
}

/// Les blocs 78 (78.001, 78.004) et les lignes 81 du versement declare, de ceux de ses blocs 78 dont le premier jour
/// (78.002, tel qu'il est ecrit) est de la part `part` (`PartDeclaree`).
fn lignes_declarees(d: &crate::versement_declare::VersementDeclare, part: &PartDeclaree) -> R<(Vec<(BaseAssujettie, Montant)>, Vec<Ligne81>)> {
    const CODE_78: RubriqueDeLaNorme = droit::rubrique!("S21.G00.78.001");
    const DEBUT_78: RubriqueDeLaNorme = droit::rubrique!("S21.G00.78.002");
    const MONTANT_78: RubriqueDeLaNorme = droit::rubrique!("S21.G00.78.004");
    const AFFILIATION_78: RubriqueDeLaNorme = droit::rubrique!("S21.G00.78.005");
    const CODE_81: RubriqueDeLaNorme = droit::rubrique!("S21.G00.81.001");
    const ORGANISME_81: RubriqueDeLaNorme = droit::rubrique!("S21.G00.81.002");
    const BASE_81: RubriqueDeLaNorme = droit::rubrique!("S21.G00.81.003");
    const MONTANT_81: RubriqueDeLaNorme = droit::rubrique!("S21.G00.81.004");
    const COMMUNE_81: RubriqueDeLaNorme = droit::rubrique!("S21.G00.81.005");
    const TAUX_81: RubriqueDeLaNorme = droit::rubrique!("S21.G00.81.007");
    let lu = |k: RubriqueDeLaNorme, v: &str| -> R<Montant> { socle::grandeurs::lu::norme(v).ok_or_else(|| crate::versement_declare::illisible(k, v, &d.dit())) };
    let (mut b78, mut l81): (Vec<(BaseAssujettie, Montant)>, Vec<Ligne81>) = (Vec::new(), Vec::new());
    let (mut bloc, mut affiliation) = (None::<BaseAssujettie>, None::<IdentifiantDAffiliation>);
    // Le bloc 78 en cours est-il de la part ? `None` : son premier jour n'est pas encore lu.
    let mut de_la_part: Option<bool> = None;
    for (k, v) in d.blocs(&["78", "81"]) {
        let k = *k;
        if k == CODE_78 {
            de_la_part = None;
        } else if k == DEBUT_78 {
            de_la_part = Some(part.porte(v));
        } else if !de_la_part.ok_or_else(|| refus!("{} avant S21.G00.78.002 dans {}", k, d.dit()))? {
            continue;
        }
        match k {
            CODE_78 => {
                bloc = Some(BaseAssujettie::du_code(v).ok_or_else(|| {
                    refus!("La DSN déposée {} porte, en {}, « {} », qui n'est pas un code de sa liste dans la norme.", d.dit(), k, v)
                })?);
                affiliation = None;
            }
            MONTANT_78 => b78.push((bloc.ok_or_else(|| refus!("{} sans S21.G00.78.001 dans {}", k, d.dit()))?, lu(k, v)?)),
            AFFILIATION_78 => affiliation = Some(IdentifiantDAffiliation::lire(v)?),
            CODE_81 => l81.push(Ligne81 {
                code: CodeCotisation81::du_code(v).ok_or_else(|| {
                    refus!("La DSN déposée {} porte, en {}, « {} », qui n'est pas un code de sa liste dans la norme.", d.dit(), k, v)
                })?,
                org: None, base: None, montant: None, commune: None, taux: None, affiliee: affiliation.is_some() }),
            ORGANISME_81 | BASE_81 | MONTANT_81 | COMMUNE_81 | TAUX_81 => {
                let l = l81.last_mut().ok_or_else(|| refus!("{} sans S21.G00.81.001 dans {}", k, d.dit()))?;
                match k {
                    ORGANISME_81 => {
                        l.org = Some(OrganismeDeLaDsn::lire(v).map_err(|_| {
                            refus!("La DSN déposée {} porte, en {}, « {} », qui n'a pas la forme d'un identifiant d'organisme.", d.dit(), k, v)
                        })?)
                    }
                    BASE_81 => l.base = Some(lu(k, v)?),
                    COMMUNE_81 => l.commune = Some(droit::fiche::CodeInsee::lire(v).map_err(|_| crate::versement_declare::illisible(k, v, &d.dit()))?),
                    TAUX_81 => l.taux = Some(socle::grandeurs::lu::norme(v).ok_or_else(|| crate::versement_declare::illisible(k, v, &d.dit()))?),
                    _ => l.montant = Some(lu(k, v)?),
                }
            }
            _ => {}
        }
    }
    Ok((b78, l81))
}

impl Lecture {
    fn roles_de(&self, code: CodeCotisation81, org: &Option<OrganismeDeLaDsn>) -> Vec<&Role81> {
        self.roles.iter().filter(|(c, o, _)| *c == code && o == org).map(|(_, _, r)| r).collect()
    }

    /// La base `nom` telle que les lignes deposees la portent : les 78.004 des blocs 78 dont le bareme dit qu'ils la
    /// portent (et rien d'autre), les 81.003 des cotisations dont il dit de meme. Elles doivent toutes dire la meme
    /// chose, et il en faut une.
    fn base(&self, nom: Assiette, b78: &[(BaseAssujettie, Montant)], l81: &[Ligne81]) -> R<Montant> {
        let bloc_sur = |b: BaseAssujettie| {
            let siens: Vec<Assiette> = self.blocs.iter().filter(|(x, _)| *x == b).map(|(_, base)| *base).collect();
            !siens.is_empty() && siens.iter().all(|x| *x == nom)
        };
        let cotisation_sur = |code: CodeCotisation81, org: &Option<OrganismeDeLaDsn>| {
            let r = self.roles_de(code, org);
            !r.is_empty() && r.iter().all(|x| matches!(x, Role81::Cotisation { base: Some(b), .. } if *b == nom))
        };
        let mut vus: Vec<(String, Montant)> = Vec::new();
        for (b, v) in b78 {
            if bloc_sur(*b) {
                vus.push((format!("S21.G00.78.004 du bloc {}", b), *v));
            }
        }
        for l in l81 {
            if let (Some(v), true) = (l.base, cotisation_sur(l.code, &l.org)) {
                vus.push((format!("S21.G00.81.003 de la cotisation {}", l.code), v));
            }
        }
        let Some((_, premiere)) = vus.first() else {
            return Err(refus!("aucune ligne déposée ne porte la base « {} » (ni bloc 78, ni cotisation que le barème y rattache sans ambiguïté)", nom));
        };
        if vus.iter().any(|(_, v)| v != premiere) {
            let detail: Vec<String> = vus.iter().map(|(q, v)| format!("{} = {}", q, norme::montant(*v))).collect();
            return Err(refus!("les lignes déposées portent la base « {} » à des montants différents ({})", nom, detail.join(", ")));
        }
        Ok(*premiere)
    }

    /// La reduction generale que l'Urssaf recouvre, en positif, telle que des lignes 81 la portent : l'oppose des 81.004
    /// des lignes declarees sous le code et l'organisme de la part Urssaf. Le bareme d'un permanent y declare aussi la
    /// part chomage (018 chez l'Urssaf, qui recouvre son assurance chomage : `cle_total_chomage`) ; celui d'un
    /// intermittent la declare chez France Travail, hors de ces lignes. C'est ce que le bordereau porte : « La somme des
    /// donnees individuelles (S21.G00.81.004 : code 018) doit etre egale aux donnees agregees (S21.G00.23.005) », « le
    /// montant agrege contient uniquement les montants Urssaf et assurance chomage » (guide declaratif Urssaf, § 8.2 ;
    /// atelier/reference/sources/editeur-dsn/guide-urssaf-regularisation.txt, lignes 1289-1290, 1300-1311 et 1355-1356).
    /// Les lignes n'ont donc pas a dire quelle part est laquelle. Sans ligne, rien n'a ete declare (`cotisations`
    /// n'ecrit pas une part nulle) ; une cotisation que le bareme declare sous le meme code et le meme organisme ne
    /// s'en separe pas : refus.
    fn reduction_a_l_urssaf(&self, l81: &[Ligne81]) -> R<Montant> {
        let urssaf = self.roles.iter().find(|(_, _, r)| matches!(r, Role81::Reduction { part: "urssaf", .. }));
        let Some((code, org, _)) = urssaf else {
            return Ok(Montant::ZERO);
        };
        if self.roles_de(*code, org).iter().any(|r| matches!(r, Role81::Cotisation { .. })) {
            return Err(refus!(
                "la réduction générale se déclare en S21.G00.81.001 = {}{}, comme une cotisation du barème : les lignes ne disent pas laquelle est laquelle",
                code,
                org.iter().map(|o| format!(" chez {}", o)).collect::<String>()
            ));
        }
        let mut total = Montant::ZERO;
        for l in l81.iter().filter(|l| l.code == *code && l.org == *org) {
            total -= l.montant.ok_or_else(|| refus!("la réduction générale {} n'a pas de S21.G00.81.004", code))?;
        }
        Ok(total)
    }
}

/// Les lignes 81 que le nominatif d'une paie declare (`cotisations`, comme `bases_et_cotisations` les ecrit), dans la
/// forme ou `lignes_declarees` relit celles d'une DSN deposee.
fn lignes_81(p: &Paie, bar: &BaremeDuMois) -> R<Vec<Ligne81>> {
    cotisations(p, bar)?
        .into_iter()
        .filter(|c| c.montant.is_some())
        .map(|c| {
            Ok(Ligne81 {
                code: code_declare(&c)?,
                base: if c.org.is_some() || c.cle_total.is_some() { c.base81 } else { None },
                org: c.org,
                montant: c.montant,
                commune: c.code_insee.clone(),
                taux: c.taux,
                affiliee: c.adhesion.is_some(),
            })
        })
        .collect()
}

/// La reduction generale que l'Urssaf recouvre pour une paie (CTP 671 d'un technicien intermittent, 668 d'un
/// permanent), lue dans son nominatif comme celle d'une DSN deposee (`Lecture::reduction_a_l_urssaf`) : une seule
/// lecture pour le bordereau courant et le bordereau regularise.
fn reduction_a_l_urssaf(p: &Paie, bar: &BaremeDuMois) -> R<Montant> {
    if p.reduction_generale.as_ref().is_none_or(|r| r.montant.est_nul()) {
        return Ok(Montant::ZERO);
    }
    let numero = p.engagement.numero_declare()?;
    lecture(p, bar)?.reduction_a_l_urssaf(&lignes_81(p, bar)?).map_err(|e| e.reformuler(|e| format!("Contrat {} : {}. Rien n'est écrit.", numero, e)))
}

/// La valeur que la part `part` (`PartDeclaree`) de ce que le contrat d'une regularisation a DECLARE apportait a
/// l'assiette `cle` de la table des CTP (celles de `assiettes_ctp`), au bareme `bar` de son mois. La nature (permanent,
/// intermittent) et le statut (artiste, technicien) sont ceux de sa situation (`PartDeclaree::situation`).
fn assiette_declaree(cle: CleCtp, r: &Regularisation, part: &PartDeclaree, bar: &BaremeDuMois) -> R<R<Montant>> {
    // Un contrat ajoute apres la limite (`produire_regularisations::ajout`) : rien de declare, toutes ses assiettes sont
    // nulles -- le bordereau du mois d'origine porte tout le corrige.
    if r.declare.lignes.is_empty() && r.declare.declaree.is_none() {
        return Ok(Ok(Montant::ZERO));
    }
    let p = &part.situation;
    let mensuelle = p.engagement.nat()?.mensuelle();
    // Un permanent declare a la caisse des Conges Spectacles a declare sa taxe d'apprentissage et son FNAL
    // sur des assiettes majorees ; les autres, sur le brut et la tranche 1.
    let caisse = mensuelle && p.declaree_a_la_caisse_des_conges()?;
    // L'artiste, permanent ou non, sous les CTP des artistes ; le permanent qui ne l'est pas, sous ceux du cas general
    // au taux plein (`assiettes_ctp`).
    let population = PopulationDuBordereau::de(p)?;
    let tech = population == PopulationDuBordereau::TechnicienIntermittent;
    let art = population == PopulationDuBordereau::Artiste;
    let plein = population == PopulationDuBordereau::PermanentAuTauxPlein;
    let a_l_urssaf = droit::caisse_conges::chomage_a_l_urssaf(&*p.engagement.nat()?, &p.salarie, &p.engagement.contrat().debut())?;
    // Domicilie hors de France : ni CSG (`assiettes_ctp`), mais sa cotisation maladie (206, 286).
    let nr = p.salarie.champs.domicile_fiscal() != droit::fiche::DomicileFiscal::EnFrance;
    let zone = bareme::alsace_moselle(&bar.entreprise.fiche, &p.salarie);
    let l = lecture(p, bar)?;
    let (b78, l81) = lignes_declarees(&r.declare, part)?;
    let stage = p.engagement.nat()?.stage();
    // D'un stagiaire, la base 03 : son 51 porte aussi la gratification exoneree (`brut_du_51`). A zero, il n'a rien
    // declare d'autre (`cotisations`).
    // Des autres, le 51 et la prevoyance reintegree, que le 51 ne porte pas et que l'assiette corrigee compte
    // (`Assiette::Brut`).
    let brut = if stage { l.base(Assiette::Brut, &b78, &l81)? } else { brut_declare(&r.declare, part)? + prevoyance_declaree(&r.declare, part)? };
    if stage && brut.est_nul() {
        return Ok(Ok(Montant::ZERO));
    }
    let si = |oui: bool, v: &dyn Fn() -> R<Montant>| if oui { v() } else { Ok(Montant::ZERO) };
    let somme_81 = |code: CodeCotisation81, de: &dyn Fn(&Ligne81) -> Option<Montant>| -> Montant { l81.iter().filter(|x| x.code == code).filter_map(de).fold(Montant::ZERO, |a, m| a + m) };
    // Sous l'activite partielle, la base 04 deposee porte aussi l'indemnite, et deux cotisations de chaque code : le salaire
    // est ce qui n'est pas elle (`cotisations`).
    let du_remplacement = csg_du_remplacement(p)?;
    let base = |a: Assiette| match a {
        Assiette::Csg if !du_remplacement.est_nul() => Ok(b78.iter().filter(|(b, _)| *b == BaseAssujettie::Csg).map(|(_, m)| *m).sum::<Montant>() - du_remplacement),
        a => l.base(a, &b78, &l81),
    };
    let t1_ou_majoree = if caisse { Assiette::T1MensuelleX115 } else { Assiette::T1Mensuelle };
    // L'assiette plafonnee d'un permanent est sa tranche 1, majoree pour son FNAL (`assiettes_ctp`).
    let plafonnee = |a: Assiette| match (mensuelle, a) {
        (true, Assiette::BrutX115Plafonne) => base(t1_ou_majoree),
        (true, _) => base(Assiette::T1Mensuelle),
        (false, _) => base(a),
    };
    let base_07_declaree = || -> R<Montant> {
        let v: Vec<Montant> = b78.iter().filter(|(b, _)| *b == BaseAssujettie::AssuranceChomage).map(|(_, v)| *v).collect();
        match v.first() {
            None => Ok(Montant::ZERO),
            Some(x) if v.iter().all(|y| y == x) => Ok(*x),
            Some(_) => Err(socle::refus!("la DSN déposée porte deux bases 07 différentes")),
        }
    };
    // Ce que la DSN deposee a declare exonere : le 81.003 du 109, une fois par versement.
    let exonere = somme_81(CodeCotisation81::ApprentiRetraiteComplementaire, &|x| x.base);
    let sans_taxes = stage || p.bases.contains_key(&Assiette::ApprentiSansTaxes);
    use AssietteDuBordereau as A;
    use MontantDuBordereau as M;
    Ok(match cle {
        CleCtp::Assiette(A::Brut) => si(!stage, &|| Ok(brut)),
        CleCtp::Assiette(A::Csg) => si(!nr, &|| base(Assiette::Csg)),
        CleCtp::Assiette(A::CsgRemplacement) => si(!nr, &|| Ok(du_remplacement)),
        CleCtp::Assiette(A::ContributionDeRupture) => Ok(somme_81(CodeCotisation81::IndemnitesDeMiseALaRetraite, &|x| x.base)),
        CleCtp::Montant(M::EcretementCsgRemplacement) => Ok(base_de_la_paie(p, Assiette::CsgRemplacementEcretee)?.into_iter().sum()),
        CleCtp::Assiette(A::BrutX115) => base(Assiette::BrutX115),
        CleCtp::Assiette(A::BrutX110) => base(Assiette::BrutX110),
        CleCtp::Assiette(A::BrutPermanent) => si(plein, &|| Ok(brut)),
        CleCtp::Assiette(A::BrutPermanentHorsExoneration) => si(plein, &|| Ok(brut - exonere)),
        CleCtp::Assiette(A::ApprentiExonere) => si(!zone, &|| Ok(exonere)),
        CleCtp::Assiette(A::ApprentiExonereAlsaceMoselle) => si(zone, &|| Ok(exonere)),
        CleCtp::Plafonnee(A::ApprentiExonere) => si(!zone, &|| Ok(exonere)),
        CleCtp::Plafonnee(A::ApprentiExonereAlsaceMoselle) => si(zone, &|| Ok(exonere)),
        CleCtp::Assiette(A::ApprentiChomage) => Ok(exonere),
        CleCtp::Assiette(A::CsgPermanent) => si(plein && !nr, &|| base(Assiette::Csg)),
        CleCtp::Assiette(A::T1Permanent) => si(plein, &|| Ok(base(Assiette::T1Mensuelle)? - exonere)),
        // La base 07 deposee (78.004 sous le bloc 07), comme `base_07` pour le corrige.
        CleCtp::Assiette(A::ChomagePermanent) => si(a_l_urssaf, &base_07_declaree),
        CleCtp::Assiette(A::ChomagePermanentHorsExoneration) => si(a_l_urssaf, &|| Ok(base_07_declaree()? - exonere)),
        CleCtp::Assiette(A::T1X115Permanent) => si(plein, &|| base(t1_ou_majoree)),
        CleCtp::Assiette(A::BrutX115Permanent) => si(plein, &|| base(Assiette::BrutX115)),
        CleCtp::Montant(M::ReductionGeneralePermanent) => si(a_l_urssaf, &|| l.reduction_a_l_urssaf(&l81)),
        // Les 81.003 de la cotisation 129 deposee (aucune, pour un mois depose sans elles : la correction declare
        // alors toute la contribution, qui etait due).
        CleCtp::Assiette(A::CpfCdd) => Ok(somme_81(CODE81_CPF_CDD, &|x| x.base)),
        // Les 81.003 de la cotisation 128 deposee d'un permanent, comme `assiettes_ctp`.
        CleCtp::Assiette(A::CfpPermanent) => si(mensuelle, &|| Ok(somme_81(CODE81_CFP, &|x| x.base))),
        // Les 81.003 de la cotisation 071 deposee, comme `assiettes_ctp`.
        CleCtp::Assiette(A::ForfaitSocial) => Ok(somme_81(CODE81_FORFAIT_SOCIAL, &|x| x.base)),
        CleCtp::Assiette(A::BrutIntermittent) => si(!mensuelle, &|| Ok(brut)),
        CleCtp::Assiette(A::CsgIntermittent) => si(!mensuelle && !nr, &|| base(Assiette::Csg)),
        CleCtp::Assiette(A::TaPrincipale) => si(!zone && !sans_taxes, &|| if mensuelle && !caisse { Ok(brut) } else { base(Assiette::BrutX110) }),
        CleCtp::Assiette(A::TaAlsaceMoselle) => si(zone && !sans_taxes, &|| if mensuelle && !caisse { Ok(brut) } else { base(Assiette::BrutX110) }),
        CleCtp::Assiette(A::BrutTechnicien) => si(tech, &|| Ok(brut)),
        CleCtp::Assiette(A::BrutX115Technicien) => si(tech, &|| base(Assiette::BrutX115)),
        CleCtp::Assiette(A::BrutArtiste) => si(art, &|| Ok(brut)),
        CleCtp::Assiette(A::BrutX115Artiste) => si(art, &|| base(Assiette::BrutX115)),
        CleCtp::Assiette(A::BrutArtisteHorsAlsaceMoselle) => si(art && !zone, &|| Ok(brut)),
        CleCtp::Assiette(A::BrutArtisteAlsaceMoselle) => si(art && zone, &|| Ok(brut)),
        CleCtp::Assiette(A::BrutRegimeLocal) => si(zone && !art, &|| Ok(brut - exonere)),
        CleCtp::Assiette(A::BrutNonResident) => si(nr && !art, &|| Ok(brut)),
        CleCtp::Assiette(A::BrutArtisteNonResident) => si(nr && art, &|| Ok(brut)),
        CleCtp::Montant(M::ReductionGeneraleUrssaf) => si(tech && !a_l_urssaf, &|| l.reduction_a_l_urssaf(&l81)),
        // Les 114 et 021 deposes, signes '-' au nominatif : le montant de la ligne 23 est leur oppose.
        CleCtp::Montant(M::ReductionHeuresEnPlus) => Ok(Montant::ZERO - somme_81(CODE81_REDUCTION_HEURES, &|x| x.montant)),
        CleCtp::Montant(M::DeductionHeuresSupplementaires) => Ok(Montant::ZERO - somme_81(CODE81_DEDUCTION_HEURES, &|x| x.montant)),
        // Sous 921, l'assiette plafonnee (`assiettes_ctp`) : ce que la DSN deposee a declare en base 02 et sous le FNAL.
        CleCtp::Plafonnee(A::T1Permanent) => si(plein, &|| Ok(base(Assiette::T1Mensuelle)? - exonere)),
        CleCtp::Plafonnee(A::T1X115Permanent) => si(plein, &|| base(t1_ou_majoree)),
        CleCtp::Plafonnee(A::BrutArtiste) => si(art, &|| plafonnee(Assiette::BrutPlafonne)),
        CleCtp::Plafonnee(A::BrutX115Artiste) => si(art, &|| plafonnee(Assiette::BrutX115Plafonne)),
        CleCtp::Plafonnee(A::BrutArtisteHorsAlsaceMoselle) => si(art && !zone, &|| plafonnee(Assiette::BrutPlafonne)),
        CleCtp::Plafonnee(A::BrutArtisteAlsaceMoselle) => si(art && zone, &|| plafonnee(Assiette::BrutPlafonne)),
        CleCtp::Plafonnee(A::BrutTechnicien) => si(tech, &|| base(Assiette::BrutPlafonne)),
        CleCtp::Plafonnee(A::BrutX115Technicien) => si(tech, &|| base(Assiette::BrutX115Plafonne)),
        autre @ CleCtp::Plafonnee(_) => return Err(refus!("assiette inconnue : {}", socle::fichiers::repr(&autre.to_string()))),
    })
}

/// La cotisation d'un code a-t-elle un versement 20 hors Urssaf (le bordereau Urssaf se fait par les CTP) ? Les cles de
/// totalisation d'un versement sont ses `codes81` (`organismes-base.json`). Agirc-Arrco y porte 131 et 132
/// (« Cotisation regime unifie Agirc-Arrco », « Cotisation Apec »), et 105 (« y compris Apec »), que la norme 2026.1 ne
/// garde que « pour regularisation des periodes anterieures a 2025 » (cahier technique 2026.1, p. 302 et 305 ;
/// `atelier/reference/norme-dsn/texte/bloc-S21.G00.81.txt`, lignes 79-81).
fn sert_a_un_versement(orgs: &Organismes, code: CodeCotisation81) -> bool {
    orgs.versements().iter().filter(|v| !orgs.est_urssaf(v)).any(|v| v.codes81.iter().any(|c| c.code == code))
}

/// `cumuler_totaux` de ce qui a ete DECLARE pour le contrat d'une regularisation, sa part `part` : ses lignes 81
/// deposees, chacune a sa cle de totalisation (le bareme de sa situation la dit, au mois de la part, par le code et
/// l'organisme). Les composants du bloc 55 ne se
/// cumulent plus ici : ils se lisent dans le nominatif ecrit (`composants_de_versement`), ou `annuler_le_declare` a deja
/// rattache chaque base 31 deposee a son adhesion (70.013).
fn cumuler_le_declare(
    totaux: &mut Vec<(CleDeTotalisation, Montant)>, r: &Regularisation, part: &PartDeclaree, bar: &BaremeDuMois, orgs: &Organismes, signe: Signe,
) -> R<()> {
    let d = &r.declare;
    let numero = r.apres.engagement.numero_declare()?;
    let refus = |quoi: String| {
        refus!(
            "Correction de {} (contrat {}) : {}. Les versements de la régularisation portent la différence « corrigé moins déclaré », comme le nominatif ; elle ne se devine pas. Rien n'est écrit.",
            r.mois, numero, quoi
        )
    };
    let l = lecture(&part.situation, bar)?;
    let (_, l81) = lignes_declarees(d, part)?;
    // L'exoneration d'un apprenti ou d'un stagiaire n'a pas de montant, et aucun versement ne la lit.
    for x in l81.iter().filter(|x| !x.code.exoneration_sans_montant()) {
        let montant = x.montant.ok_or_else(|| refus(socle::mots!("la cotisation {} de {} n'a pas de montant", x.code, d.dit())))?;
        let mut cles: Vec<CleDeTotalisation> = l.roles_de(x.code, &x.org).iter().map(|r| r.cle()).collect();
        cles.sort();
        cles.dedup();
        let cle = match cles.as_slice() {
            [une] => *une,
            _ if !sert_a_un_versement(orgs, x.code) => continue,
            _ => {
                return Err(refus(socle::mots!(
                    "{} déclare la cotisation {}{}, que le barème de {} {} ; à quel versement elle revient ne se lit pas",
                    d.dit(),
                    x.code,
                    x.org.iter().map(|o| format!(" chez {}", o)).collect::<String>(),
                    part.mois,
                    if cles.is_empty() { "ne connaît pas pour ce contrat".to_string() } else { format!("rattaché à plusieurs totaux ({})", cles.iter().map(CleDeTotalisation::to_string).collect::<Vec<_>>().join(", ")) }
                )))
            }
        };
        ajouter(totaux, cle, signe.de(montant));
        if x.code == CodeCotisation81::PrevoyanceAssuranceMutuelle && !x.affiliee {
            return Err(refus(socle::mots!(
                "une cotisation 059 de {} n'est rattachée à aucune affiliation : son versement ne se lit pas",
                d.dit()
            )));
        }
    }
    Ok(())
}

// --------------------------------------------- totaux, bordereau, versements

fn cumuler_totaux(totaux: &mut Vec<(CleDeTotalisation, Montant)>, paies: &[&Paie], bar: &BaremeDuMois) -> R<()> {
    for p in paies {
        for c in cotisations(p, bar)? {
            let m = match c.montant {
                Some(m) => m,
                None => continue,
            };
            let cle = match c.cle_total {
                Some(cle) => cle,
                None => code_declare(&c)?.into(),
            };
            ajouter(totaux, cle, m);
        }
    }
    Ok(())
}

fn ajouter(v: &mut Vec<(CleDeTotalisation, Montant)>, cle: CleDeTotalisation, m: Montant) {
    match v.iter_mut().find(|(k, _)| *k == cle) {
        Some((_, x)) => *x += m,
        None => v.push((cle, Montant::ZERO + m)),
    }
}

fn lire(v: &[(CleDeTotalisation, Montant)], cle: CleDeTotalisation) -> Option<Montant> {
    v.iter().find(|(k, _)| *k == cle).map(|(_, x)| *x)
}

fn taux_at_du_ctp(ctp: &Ctp, bar: &Pile) -> R<Option<TauxDeLaLigne>> {
    if ctp.taux_at.is_none() {
        return Ok(None);
    }
    // LE TAUX DU BAREME DU MOIS DECLARE : il peut changer en cours d'annee (1,69 puis 1,65 au 01/06/2025) ; `taux_at` du CTP
    // dit seulement « cette ligne porte le taux AT » ("bareme"), le taux ne se recopie pas.
    let Some(valeur) = bar.taux_atmp.as_ref().and_then(|t| t.valeur).filter(|v| !v.est_nul()) else {
        return Err(droit::fiche::CaseARemplir::de_l_entreprise(droit::fiche::CaseEntreprise::TauxAtmp).refus(
            socle::echec::Classe::Refuse,
            socle::mots!("Il manque le taux AT/MP du mois, qu'un CTP de la DSN porte : celui que notifie l'Assurance Maladie. Rien n'est écrit."),
        ));
    };
    // L'ARTISTE : au bloc 23, son taux abattu ; en 40.043, le taux notifie, « donc non abattu » (la meme fiche 863).
    // La cotisation individuelle 045 porte le meme taux que le bloc 23 (`bareme::bareme_du_detail_urssaf`).
    Ok(Some(TauxDeLaLigne::AtMp(bareme::taux_atmp_du_statut(valeur, ctp.statut)?)))
}

/// LE TAUX AT/MP AUQUEL LA PART `part` A ETE DECLAREE sur la ligne 23 d'un CTP qui le porte : celui que sa paie declaree
/// applique (`Paie::taux_atmp`, abattu pour un artiste), a deux decimales (`au_centieme`). Il se lit, il ne se recalcule pas
/// (regle 4) : le taux du mois a pu changer depuis.
fn taux_at_declare(part: &PartDeclaree) -> R<TauxDeLaLigne> {
    match part.situation.taux_atmp() {
        Some(t) => Ok(TauxDeLaLigne::AtMp(au_centieme(t))),
        None => Err(socle::refus!("la paie déclarée ne dit pas son taux AT/MP")),
    }
}

/// Le taux d'une ligne 23 tel que S21.G00.23.003 l'ecrit, deux decimales (son format, `[0]?([0-9]{1,2}\.[0-9]{2}|100\.00)` :
/// `atelier/reference/norme-dsn/texte/bloc-S21.G00.23.txt`, l. 42) : le taux AT/MP sur cinq caracteres ; celui du versement
/// mobilite que la paie applique (`lignes_bordereau`).
fn taux_23(t: TauxDeLaLigne) -> String {
    match t {
        TauxDeLaLigne::AtMp(t) => format!("{:0>5}", norme::taux(t, 2)),
        TauxDeLaLigne::Mobilite(t) => norme::taux(t, 2),
    }
}

fn ligne(code: CodeCtp, qualifiant: QualifiantDAssiette, taux_at: Option<TauxDeLaLigne>, assiette: Option<Montant>, montant: Option<Montant>, commune: Option<droit::fiche::CodeInsee>) -> LigneBordereau {
    LigneBordereau { code, qualifiant, taux_at, assiette, montant, commune }
}

fn ecrire_lignes_23(f: &mut Fichier, lignes: &[LigneBordereau]) -> R<()> {
    for l in lignes {
        f.add(droit::rubrique!("S21.G00.23.001"), &l.code);
        f.add(droit::rubrique!("S21.G00.23.002"), &l.qualifiant);
        if let Some(t) = l.taux_at {
            f.add(droit::rubrique!("S21.G00.23.003"), taux_23(t));
        }
        // Un montant (23.005), ou une assiette (23.004) : une ligne qui n'a ni l'un ni l'autre ne s'ecrit pas a zero.
        match l.montant {
            Some(m) => f.add(droit::rubrique!("S21.G00.23.005"), norme::montant(m)),
            None => f.add_opt(droit::rubrique!("S21.G00.23.004"), l.assiette.map(norme::montant))?,
        }
        if let Some(c) = &l.commune {
            f.add(droit::rubrique!("S21.G00.23.006"), c.as_ref());
        }
    }
    Ok(())
}

/// LA POPULATION D'UNE PAIE AU BORDEREAU : sous quels CTP ses cotisations de securite sociale se totalisent. L'artiste,
/// quel que soit son contrat, sous ceux des artistes, aux taux reduits (Urssaf, taux reduits cas particuliers,
/// `urssaf-taux-reduits-cas-particuliers-20261123.txt`, l. 24 et 29) ; le permanent qui n'est pas artiste, sous ceux du
/// cas general au taux plein ; le technicien intermittent, sous les siens. Le bordereau (`assiettes_ctp`) et
/// l'assiette que le nominatif declare (`assiette_declaree`) la lisent ici, et nulle part ailleurs. Le statut est
/// exige : sans lui, le bareme de la paie ne s'est pas fait non plus (`bareme::bareme_applique`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PopulationDuBordereau {
    Artiste,
    PermanentAuTauxPlein,
    TechnicienIntermittent,
}

impl PopulationDuBordereau {
    fn de(p: &Paie) -> R<PopulationDuBordereau> {
        Ok(if *p.salarie.statut.exigee(&p.salarie, droit::fiche::CaseSalarie::Statut)? == droit::fiche::Statut::Artiste {
            PopulationDuBordereau::Artiste
        } else if p.engagement.nat()?.mensuelle() {
            PopulationDuBordereau::PermanentAuTauxPlein
        } else {
            PopulationDuBordereau::TechnicienIntermittent
        })
    }
}

/// L'assiette d'une cotisation : la base de son taux (81.003), sinon celle de son bloc 78.
/// Le code (81.001) d'une cotisation qui se declare : le bareme le dit pour toute cotisation qui porte un montant.
fn code_declare(c: &Cotisation) -> R<CodeCotisation81> {
    match c.code81 {
        Some(code) => Ok(code),
        None => Err(socle::echec::livree(&droit::contexte::BAREME, "cotisations_dsn.code81")),
    }
}

fn base_de_la_cotisation(c: &Cotisation) -> Montant {
    match c.base81 {
        Some(b) => b,
        None => c.base78,
    }
}

/// L'assiette `a` d'une table d'assiettes, qui la porte.
fn assiette(t: &HashMap<Assiette, Montant>, a: Assiette) -> Montant {
    t[&a]
}

/// Les assiettes agregees du bordereau Urssaf.
fn assiettes_ctp(paies: &[&Paie], bar: &BaremeDuMois) -> R<HashMap<CleCtp, Montant>> {
    use AssietteDuBordereau as A;
    // Sous deduction forfaitaire specifique, les assiettes de la securite sociale sont celles des bases abattues
    // (`cle_abattue`, la base 03 ; le 51 de type 001, `brut_du_51`) ; la CSG garde la sienne.
    // Le salarie domicilie hors de France ne doit ni CSG ni CRDS (CSS L136-1, `bareme::bareme_non_resident`) : son
    // assiette n'entre dans aucun CTP de la CSG (260 et suivants).
    let non_resident: Vec<bool> = paies.iter().map(|p| p.salarie.champs.domicile_fiscal() != droit::fiche::DomicileFiscal::EnFrance).collect();
    let mut b = Vec::new();
    for p in paies {
        let mut x = bases(p)?;
        if non_resident[b.len()] {
            x.insert(Assiette::Csg, Montant::ZERO);
        }
        for a in [Assiette::Brut, Assiette::BrutX115, Assiette::BrutX110, Assiette::BrutPlafonne, Assiette::BrutX115Plafonne] {
            if x.contains_key(&a) {
                let k = cle_abattue(p, BaseAssujettie::BruteDeplafonnee, a)?;
                let v = x[&k];
                x.insert(a, v);
            }
        }
        b.push(x);
    }
    let somme = |idx: &dyn Fn(usize) -> bool, f: &dyn Fn(usize) -> Montant| -> Montant {
        (0..paies.len()).filter(|i| idx(*i)).fold(Montant::ZERO, |s, i| s + f(i))
    };
    let tous = |_: usize| true;
    let mut out = HashMap::new();
    for x in A::TOUTES {
        if let Some(a) = x.de_toutes_les_paies() {
            out.insert(CleCtp::Assiette(*x), somme(&tous, &|i| assiette(&b[i], a)));
        }
    }
    // Le brut des salaries (CTP 027, le dialogue social) : un stagiaire n'en est pas (Urssaf, « Accueillir un stagiaire
    // étudiant » : la contribution au dialogue social n'est pas due), ni de la taxe d'apprentissage.
    let stage: Vec<bool> = paies.iter().map(|p| p.engagement.nat().map(|n| n.stage())).collect::<socle::echec::R<_>>()?;
    out.insert(CleCtp::Assiette(A::Brut), somme(&|i| !stage[i], &|i| assiette(&b[i], Assiette::Brut)));
    let mensuelle: Vec<bool> = paies.iter().map(|p| p.engagement.nat().map(|n| n.mensuelle())).collect::<socle::echec::R<_>>()?;
    let perm = |i: usize| mensuelle[i];
    let inter = |i: usize| !mensuelle[i];
    // L'ARTISTE, QUEL QUE SOIT SON CONTRAT : « Seuls les artistes du spectacle sont concernés par l'application des taux
    // réduits » et « Les taux réduits s'appliquent sur l'ensemble des rémunérations » (Urssaf, taux reduits cas
    // particuliers, `atelier/reference/sources/urssaf-taux-reduits-artistes/urssaf-taux-reduits-cas-particuliers-20261123.txt`,
    // l. 24 et 29 ; arrete du 24/01/1975, art. 1, les artistes du 15° de L. 311-3, sans condition de contrat). Le permanent
    // artiste cotise donc sous les CTP des artistes (312 ou 313, 636, 432, 334 ou 316), comme son bulletin ; les CTP du
    // cas general au taux plein (100, 635, 430, 332, 381) ne gardent que les autres permanents.
    let population: Vec<PopulationDuBordereau> = paies.iter().map(|p| PopulationDuBordereau::de(p)).collect::<R<_>>()?;
    let art = |i: usize| population[i] == PopulationDuBordereau::Artiste;
    let perm_plein = |i: usize| population[i] == PopulationDuBordereau::PermanentAuTauxPlein;
    out.insert(CleCtp::Assiette(A::BrutPermanent), somme(&perm_plein, &|i| assiette(&b[i], Assiette::Brut)));
    // L'apprenti : la part exoneree de sa remuneration sous les CTP 726 (727 en Alsace-Moselle) et 423, le reste sous ceux du cas
    // general (100, 381, 772) (Urssaf, « Embaucher un alternant en contrat d'apprentissage », Les modalites declaratives :
    // `atelier/reference/sources/apprentissage-et-stages/`). Les complements 635 et 430, le FNAL, l'AGS se font sur le tout.
    let exonere: Vec<Montant> = paies.iter().map(|p| exonere_de_l_apprenti(p)).collect::<R<_>>()?;
    out.insert(CleCtp::Assiette(A::BrutPermanentHorsExoneration), somme(&perm_plein, &|i| assiette(&b[i], Assiette::Brut) - exonere[i]));
    out.insert(CleCtp::Assiette(A::ApprentiChomage), somme(&tous, &|i| exonere[i]));
    out.insert(CleCtp::Assiette(A::CsgPermanent), somme(&perm_plein, &|i| assiette(&b[i], Assiette::Csg)));
    // La tranche 1 de chaque permanent, et la meme majoree pour un contrat declare a la caisse (`t1_mensuelle_x115`,
    // sinon la tranche 1 elle-meme) : l'assiette plafonnee d'un permanent, artiste ou non.
    let mut t1_de = vec![(Montant::ZERO, Montant::ZERO); paies.len()];
    for i in (0..paies.len()).filter(|i| perm(*i)) {
        let t = base_de_la_paie(paies[i], Assiette::T1Mensuelle)?.ok_or_else(|| socle::echec::paie_illisible(Assiette::T1Mensuelle.nom()))?;
        let majoree = match base_de_la_paie(paies[i], Assiette::T1MensuelleX115)? {
            Some(majoree) => majoree,
            None => t,
        };
        t1_de[i] = (t, majoree);
    }
    let t1 = somme(&perm_plein, &|i| t1_de[i].0 - exonere[i]);
    let t1_x115 = somme(&perm_plein, &|i| t1_de[i].1);
    out.insert(CleCtp::Assiette(A::T1Permanent), t1);
    // Le chomage et l'AGS que l'Urssaf recouvre (CTP 772 et 937, qualifiant 920 ; `caisse_conges::chomage_a_l_urssaf` :
    // les permanents et le CDD d'usage hors des annexes) : la somme des bases 07 que leur nominatif declare (`base_07`).
    // Le tableau d'equivalence de l'Urssaf rattache ces deux CTP a la base 07 (040 et 048) sous le qualifiant 920
    // (atelier/reference/sources/chomage-permanents/urssaf-equivalence-dida-20260611.csv, lignes 1640 et 280) ; c'est le
    // brut dans la limite de quatre plafonds de la periode.
    let a_l_urssaf: Vec<bool> = paies.iter().map(|p| droit::caisse_conges::chomage_a_l_urssaf(&*p.engagement.nat()?, &p.salarie, &p.engagement.contrat().debut())).collect::<R<_>>()?;
    let mut chomage = Montant::ZERO;
    for i in (0..paies.len()).filter(|i| a_l_urssaf[*i]) {
        chomage += base_07(paies[i], bar)?;
    }
    out.insert(CleCtp::Assiette(A::ChomagePermanent), chomage);
    out.insert(CleCtp::Assiette(A::ChomagePermanentHorsExoneration), chomage - somme(&tous, &|i| exonere[i]));
    // Les assiettes que le bordereau somme des 81.003 du nominatif, les cotisations de chaque paie lues une fois :
    // - la contribution CPF-CDD (CTP 987, qualifiant 920), sa cotisation 129 (DIDA : 987 -> 129, base 03) ;
    // - la contribution a la formation professionnelle des permanents (CTP 959 ou 971, qualifiant 920), leur cotisation
    //   128, l'assiette majoree de 11,5 % d'un contrat declare a la caisse des Conges Spectacles (guide Urssaf des
    //   contributions de formation, 12/03/2026 ; fiche net-entreprises 2503 :
    //   atelier/reference/sources/majoration-caisses-conges/LISEZ-MOI.md) ;
    // - le forfait social (CTP 479, qualifiant 920), sa cotisation 071, qu'une paie ne declare que si elle en porte
    //   l'assiette (`cotisations`) (table d'equivalence de l'Urssaf : 479 -> base 05, cotisation 071,
    //   `atelier/reference/sources/chomage-permanents/urssaf-equivalence-dida-20260611.csv`).
    let (mut cpf_cdd, mut cfp, mut forfait_social) = (Montant::ZERO, Montant::ZERO, Montant::ZERO);
    for (i, p) in paies.iter().enumerate() {
        for c in cotisations(p, bar)? {
            match c.code81 {
                Some(CODE81_CPF_CDD) => cpf_cdd += base_de_la_cotisation(&c),
                Some(CODE81_CFP) if perm(i) => cfp += base_de_la_cotisation(&c),
                Some(CODE81_FORFAIT_SOCIAL) => forfait_social += base_de_la_cotisation(&c),
                _ => {}
            }
        }
    }
    out.insert(CleCtp::Assiette(A::CpfCdd), cpf_cdd);
    out.insert(CleCtp::Assiette(A::CfpPermanent), cfp);
    out.insert(CleCtp::Assiette(A::ForfaitSocial), forfait_social);
    // La reduction generale que l'Urssaf recouvre (`reduction_a_l_urssaf`) : pour un permanent, CTP 668 « reduction
    // generale etendue », sa part securite sociale ET sa part chomage, comme pour le CDD d'usage hors des annexes, dont
    // l'Urssaf recouvre aussi le chomage (`chomage_a_l_urssaf`) ; pour un technicien intermittent des annexes, CTP 671,
    // la seule part securite sociale (France Travail recouvre son chomage).
    let (mut rg_perm, mut rg_tech) = (Montant::ZERO, Montant::ZERO);
    for i in 0..paies.len() {
        if a_l_urssaf[i] {
            rg_perm += reduction_a_l_urssaf(paies[i], bar)?;
        } else if population[i] == PopulationDuBordereau::TechnicienIntermittent {
            rg_tech += reduction_a_l_urssaf(paies[i], bar)?;
        }
    }
    out.insert(CleCtp::Montant(MontantDuBordereau::ReductionGeneralePermanent), rg_perm);
    out.insert(CleCtp::Assiette(A::BrutIntermittent), somme(&inter, &|i| assiette(&b[i], Assiette::Brut)));
    out.insert(CleCtp::Assiette(A::CsgIntermittent), somme(&inter, &|i| assiette(&b[i], Assiette::Csg)));
    // Le FNAL plafonne des permanents (CTP 332 sous 921) : la tranche 1, majoree pour un contrat declare a la caisse
    // (`calcul::calculer`, `t1_mensuelle_x115`). Le 100 sous 921 garde `t1_permanent`.
    out.insert(CleCtp::Assiette(A::T1X115Permanent), t1_x115);
    // Le FNAL sur la totalite des permanents a partir de cinquante salaries (CTP 236) : leur brut majore.
    out.insert(CleCtp::Assiette(A::BrutX115Permanent), somme(&perm_plein, &|i| assiette(&b[i], Assiette::BrutX115)));
    let tech = |i: usize| population[i] == PopulationDuBordereau::TechnicienIntermittent;
    out.insert(CleCtp::Assiette(A::BrutTechnicien), somme(&tech, &|i| assiette(&b[i], Assiette::Brut)));
    out.insert(CleCtp::Assiette(A::BrutX115Technicien), somme(&tech, &|i| assiette(&b[i], Assiette::BrutX115)));
    out.insert(CleCtp::Assiette(A::BrutArtiste), somme(&art, &|i| assiette(&b[i], Assiette::Brut)));
    out.insert(CleCtp::Assiette(A::BrutX115Artiste), somme(&art, &|i| assiette(&b[i], Assiette::BrutX115)));
    // La cotisation maladie du salarie domicilie hors de France (CSS L131-9, D242-3) : CTP 206, et 286 pour un artiste.
    out.insert(CleCtp::Assiette(A::BrutNonResident), somme(&|i| non_resident[i] && !art(i), &|i| assiette(&b[i], Assiette::Brut)));
    out.insert(CleCtp::Assiette(A::BrutArtisteNonResident), somme(&|i| non_resident[i] && art(i), &|i| assiette(&b[i], Assiette::Brut)));
    // L'Alsace-Moselle (l'etablissement du salarie, `bareme::alsace_moselle`) : l'artiste, permanent ou non, y releve du CTP
    // 313, dont le taux deplafonne porte son regime local (0,91 : 10,29 contre 9,38 au 312, la part salariale 1,19
    // contre 0,28 ; table des CTP de l'Urssaf, `atelier/reference/sources/urssaf-codes-types-personnel-20261029.xml`),
    // les autres salaries de la zone du CTP 381 (1,30), sur la meme assiette que la cotisation 115 du nominatif.
    let zone: Vec<bool> = paies.iter().map(|p| bareme::alsace_moselle(&bar.entreprise.fiche, &p.salarie)).collect();
    let art_hors_zone = |i: usize| art(i) && !zone[i];
    let art_zone = |i: usize| art(i) && zone[i];
    let regime_local = |i: usize| zone[i] && !art(i);
    out.insert(CleCtp::Assiette(A::BrutArtisteHorsAlsaceMoselle), somme(&art_hors_zone, &|i| assiette(&b[i], Assiette::Brut)));
    out.insert(CleCtp::Assiette(A::BrutArtisteAlsaceMoselle), somme(&art_zone, &|i| assiette(&b[i], Assiette::Brut)));
    out.insert(CleCtp::Assiette(A::BrutRegimeLocal), somme(&regime_local, &|i| assiette(&b[i], Assiette::Brut) - exonere[i]));
    // La taxe d'apprentissage sur l'assiette majoree de chaque contrat declare a la caisse (D. 243-0-2), le brut des
    // autres (une majoration de 1,0) : intermittents et permanents ensemble, au CTP de leur etablissement. La table
    // d'equivalence de l'Urssaf rattache la cotisation 130 de la base 03 au 992 « TA PRINCIPALE HORS ALSACE-MOSELLE » et
    // au 993 « TA ALSACE-MOSELLE », celle « des établissements des départements du Haut-Rhin, du Bas-Rhin et de la
    // Moselle » (`atelier/reference/sources/chomage-permanents/urssaf-equivalence-dida-20260611.csv`, l. 289 et 1756) ;
    // L. 6241-1-1, II (`atelier/reference/sources/code-du-travail/articles-20261110.md`) : son taux y est de 0,44 %.
    // Celle d'un apprenti n'y entre pas sous onze salaries (`Assiette::ApprentiSansTaxes`).
    let hors_zone = |i: usize| !zone[i];
    let en_zone = |i: usize| zone[i];
    let taxee = |i: usize| !stage[i] && !paies[i].bases.contains_key(&Assiette::ApprentiSansTaxes);
    out.insert(CleCtp::Assiette(A::TaPrincipale), somme(&|i| hors_zone(i) && taxee(i), &|i| assiette(&b[i], Assiette::BrutX110)));
    out.insert(CleCtp::Assiette(A::TaAlsaceMoselle), somme(&|i| en_zone(i) && taxee(i), &|i| assiette(&b[i], Assiette::BrutX110)));
    // La part exoneree d'un apprenti est sous le plafond : la meme sous les qualifiants 920 et 921.
    for (cle, siens) in [(A::ApprentiExonere, somme(&hors_zone, &|i| exonere[i])), (A::ApprentiExonereAlsaceMoselle, somme(&en_zone, &|i| exonere[i]))] {
        out.insert(CleCtp::Assiette(cle), siens);
        out.insert(CleCtp::Plafonnee(cle), siens);
    }
    out.insert(CleCtp::Montant(MontantDuBordereau::ReductionGeneraleUrssaf), rg_tech);
    // Sous le qualifiant 921 (« Assiette plafonnee », cahier technique 2026.1, p. 168), une population porte son assiette
    // PLAFONNEE : celle du bulletin et de la base 02 de chaque contrat (point 22). La cle de la table des CTP reste
    // celle de la population (`brut_artiste_hors_alsace_moselle` sous 312/921) ; c'est le qualifiant qui dit plafonnee.
    let base = |i: usize, a: Assiette| b[i].get(&a).copied().ok_or_else(|| socle::fichiers::absent(a.nom()));
    // Celle d'un permanent est sa tranche 1 (le plafond du mois, celui de sa vieillesse plafonnee au bulletin,
    // `par_nature.permanent`) ; majoree, sa tranche 1 majoree (son FNAL).
    let plaf = |f: &dyn Fn(usize) -> bool, a: Assiette| -> R<Montant> {
        (0..paies.len()).filter(|i| f(*i)).try_fold(Montant::ZERO, |s, i| {
            Ok(s + match (perm(i), a) {
                (true, Assiette::BrutX115Plafonne) => t1_de[i].1,
                (true, _) => t1_de[i].0,
                (false, _) => base(i, a)?,
            })
        })
    };
    out.insert(CleCtp::Plafonnee(A::T1Permanent), t1);
    out.insert(CleCtp::Plafonnee(A::T1X115Permanent), t1_x115);
    out.insert(CleCtp::Plafonnee(A::BrutArtiste), plaf(&art, Assiette::BrutPlafonne)?);
    out.insert(CleCtp::Plafonnee(A::BrutX115Artiste), plaf(&art, Assiette::BrutX115Plafonne)?);
    out.insert(CleCtp::Plafonnee(A::BrutArtisteHorsAlsaceMoselle), plaf(&art_hors_zone, Assiette::BrutPlafonne)?);
    out.insert(CleCtp::Plafonnee(A::BrutArtisteAlsaceMoselle), plaf(&art_zone, Assiette::BrutPlafonne)?);
    out.insert(CleCtp::Plafonnee(A::BrutTechnicien), plaf(&tech, Assiette::BrutPlafonne)?);
    out.insert(CleCtp::Plafonnee(A::BrutX115Technicien), plaf(&tech, Assiette::BrutX115Plafonne)?);
    out.insert(CleCtp::Montant(MontantDuBordereau::EcretementCsgRemplacement), {
        let retires: Vec<Option<Montant>> = paies.iter().map(|p| base_de_la_paie(p, Assiette::CsgRemplacementEcretee)).collect::<R<_>>()?;
        retires.into_iter().flatten().sum()
    });
    // Les heures en plus : la reduction salariale (CTP 003) et la deduction patronale (CTP 004, 005), en montant, comme
    // le nominatif les declare (114 et 021, `cotisations`).
    for (cle, id) in [
        (MontantDuBordereau::ReductionHeuresEnPlus, engagement::heures_en_plus::REDUCTION),
        (MontantDuBordereau::DeductionHeuresSupplementaires, engagement::heures_en_plus::DEDUCTION),
    ] {
        let m = paies.iter().flat_map(|p| p.lignes.iter()).filter(|l| l.est(&id)).fold(Montant::ZERO, |a, l| a - (l.montant_pat + l.montant_sal));
        out.insert(CleCtp::Montant(cle), m);
    }
    Ok(out)
}

/// La base 07 (« Assiette des contributions d'Assurance Chomage », norme 2026.1 p. 294) que le nominatif du contrat
/// declare : le 78.004 des lignes de `cotisations` sous le bloc 07, le meme montant que le bulletin (la base de la ligne
/// chomage, `brut_chomage` dans les baremes). Zero sans bloc 07 ; deux montants differents refusent.
fn base_07(p: &Paie, bar: &BaremeDuMois) -> R<Montant> {
    let mut vu: Option<Montant> = None;
    for c in cotisations(p, bar)?.into_iter().filter(|c| c.bloc78 == BaseAssujettie::AssuranceChomage) {
        match vu {
            Some(v) if v != c.base78 => {
                return Err(refus!(
                    "Contrat {} : le barème déclare deux bases 07 différentes ({} et {}). Rien n'est écrit.",
                    p.engagement.numero_declare()?,
                    norme::montant(v),
                    norme::montant(c.base78)
                ))
            }
            _ => vu = Some(c.base78),
        }
    }
    Ok(match vu {
        Some(v) => v,
        None => Montant::ZERO,
    })
}

/// Le qualifiant d'assiette plafonnee de la table des CTP (S21.G00.23.002, p. 168).
const QUALIFIANT_PLAFONNEE: QualifiantDAssiette = QualifiantDAssiette::AssiettePlafonnee;

/// UNE CLE DE LA TABLE DES CTP (`assiettes_ctp`) : une assiette du bordereau, sa forme plafonnee sous le qualifiant 921,
/// ou un montant. Elle s'ecrit comme la ligne de `ctp_urssaf` la nomme, precedee de « 921: » pour la forme plafonnee.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum CleCtp {
    Assiette(AssietteDuBordereau),
    Plafonnee(AssietteDuBordereau),
    Montant(MontantDuBordereau),
}

impl Display for CleCtp {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            CleCtp::Assiette(a) => write!(f, "{}", a),
            CleCtp::Plafonnee(a) => write!(f, "{}:{}", QUALIFIANT_PLAFONNEE, a),
            CleCtp::Montant(m) => write!(f, "{}", m),
        }
    }
}

/// La cle d'une ligne de la table des CTP dans `assiettes_ctp` : son montant, ou son assiette, plafonnee sous 921.
fn cle_ctp(ctp: &Ctp) -> R<(CleCtp, bool)> {
    if let Some(m) = ctp.montant {
        return Ok((CleCtp::Montant(m), true));
    }
    let k = ctp.assiette.ok_or_else(|| socle::echec::livree(&droit::organismes::BASE, &format!("ctp_urssaf.{}.assiette", ctp.code)))?;
    Ok((if ctp.qualifiant == QUALIFIANT_PLAFONNEE { CleCtp::Plafonnee(k) } else { CleCtp::Assiette(k) }, false))
}

fn valeur_ctp(somme: &HashMap<CleCtp, Montant>, ctp: &Ctp) -> R<(Montant, bool)> {
    let (k, par_montant) = cle_ctp(ctp)?;
    match (somme.get(&k), k) {
        (Some(v), _) => Ok((*v, par_montant)),
        (None, CleCtp::Plafonnee(a)) => Err(refus_avec(
            format!(
                socle::du_logiciel!("La table des CTP livrée avec le logiciel : le CTP {} sous le qualifiant {} (assiette plafonnée, cahier \
technique 2026.1, p. 168) lit une assiette qui n'a pas de forme plafonnée. Aucune saisie de la compagnie ne le corrige. Rien n'est écrit."),
                ctp.code,
                QUALIFIANT_PLAFONNEE
            ),
            Lieu { fichier: Some(droit::organismes::BASE), cle: Some(a.nom().to_string()), ..Default::default() },
        )),
        (None, _) => Err(socle::echec::livree(&droit::organismes::BASE, &k.to_string())),
    }
}

/// La contribution CPF-CDD : sa cotisation au nominatif (norme DSN 2026.1, S21.G00.81.001 : « 129 - Contribution dediee
/// au financement du Compte Personnel de Formation pour les titulaires de CDD (CPF-CDD) »).
const CODE81_CPF_CDD: CodeCotisation81 = CodeCotisation81::CpfCdd;
/// La contribution a la formation professionnelle au nominatif (« 128 - Contribution a la formation professionnelle
/// (CFP) », fiche net-entreprises 2503) ; l'assiette de ses CTP de droit commun (959 sous onze salaries, 971 au-dela)
/// est la somme de ses 81.003 chez les permanents (`AssietteDuBordereau::CfpPermanent`).
const CODE81_CFP: CodeCotisation81 = CodeCotisation81::FormationProfessionnelle;
/// Le forfait social au nominatif (« 071 - Contribution forfait social »), dont l'assiette du CTP 479 somme les 81.003
/// (`AssietteDuBordereau::ForfaitSocial`).
const CODE81_FORFAIT_SOCIAL: CodeCotisation81 = CodeCotisation81::ForfaitSocial;
/// « 114 - Montant de réduction des heures supplémentaires/complémentaires » et « 021 - Déduction patronale au titre des
/// heures supplémentaires » (cahier technique 2026.1, `atelier/reference/norme-dsn/texte/bloc-S21.G00.81.txt`, l. 191 et 281).
const CODE81_REDUCTION_HEURES: CodeCotisation81 = CodeCotisation81::ReductionHeuresSupplementaires;
const CODE81_DEDUCTION_HEURES: CodeCotisation81 = CodeCotisation81::DeductionHeuresSupplementaires;

/// Les seuils d'effectif d'un mois, pour les CTP qui en dependent (`au_dela_de`, `sous` d'une ligne de
/// `ctp_urssaf`) : l'effectif A01 que l'Urssaf renvoie en CRM 118 (`config/effectifs.json`, regle 8), la regle des cinq
/// annees civiles consecutives (L. 130-1, II, CSS ; `EffectifsParAnnee::atteint`), pour payer l'annee du mois. Comme
/// l'echeance de la DSN (`Contexte::echeance_dsn`), un effectif qu'un seuil demande et que le moteur ne connait pas se
/// refuse en nommant les annees qui manquent.
pub struct Seuils {
    effectif: droit::contexte::EffectifsParAnnee,
    an: Annee,
}

impl Seuils {
    fn du_mois(ctx: &Contexte, mois: Mois) -> R<Seuils> {
        Ok(Seuils { effectif: ctx.effectif()?, an: mois.annee() })
    }

    /// La ligne `ctp` du fichier des organismes s'ecrit-elle a l'effectif de ce mois ? Un effectif inconnu compte sous le
    /// seuil (`EffectifsParAnnee::atteint`).
    fn retient(&self, ctp: &Ctp) -> R<bool> {
        let regles = droit::regles::regles()?;
        let atteint = |seuil: droit::regles::SeuilNomme| self.effectif.atteint(seuil.regle(&regles).effectif, self.an);
        Ok(ctp.au_dela_de.map(atteint).transpose()?.is_none_or(|a| a) && ctp.sous.map(atteint).transpose()?.is_none_or(|a| !a))
    }
}

/// `assujettissement::taxe_apprentissage_non_due_au_mois` pour le mois `m`.
fn taxe_apprentissage_non_due_du_mois(ent: &ChampsEntreprise, m: Mois) -> R<bool> {
    droit::apprentissage::taxe_apprentissage_non_due_au_mois(ent, m)
}

/// Le bordereau Urssaf de l'etablissement `nic`. Un CTP hors d'Alsace-Moselle (`AssietteDuBordereau::hors_alsace_moselle` :
/// le 992 de la taxe d'apprentissage) ne concerne pas un etablissement du Bas-Rhin, du Haut-Rhin ou de la Moselle : son
/// bordereau ne l'ecrit pas, pas meme a zero.
fn lignes_bordereau(
    paies: &[&Paie], orgs: &Organismes, ent: &ChampsEntreprise, nic: &Nic, bar: &BaremeDuMois, solde_ta: Option<&SoldeTa>,
    doeth: Option<&crate::oeth::Declaration>, csa: Option<&crate::csa::Csa>, mois: Mois, effectif: &Seuils,
) -> R<Vec<LigneBordereau>> {
    let en_zone = bareme::etablissement_en_alsace_moselle(ent, Some(nic));
    let mut lignes = Vec::new();
    let somme = assiettes_ctp(paies, bar)?;
    let ctps = crate::assujettissement::ctp_sans_la_taxe_non_due(orgs.ctp_urssaf().to_vec(), taxe_apprentissage_non_due_du_mois(ent, mois)? || bar.taxe_apprentissage_exoneree)?;
    let ctps = ctps.as_slice();
    let brut_permanent = somme[&CleCtp::Assiette(AssietteDuBordereau::BrutPermanent)];
    if !brut_permanent.est_nul() &&!ctps.iter().any(|c| c.population == Some(droit::natures::Paie::Mensuelle)) {
        return Err(refus!(
            "La DSN de {} porte {} de brut de salariés permanents, et la table des CTP livrée avec le logiciel \
n'a aucun CTP des permanents. Le bordereau Urssaf serait faux : un \
permanent relève du régime général (CTP 100 et suivants) et son assurance chômage est recouvrée par l'Urssaf, \
contrairement à celle d'un intermittent. Aucune saisie de la compagnie ne le corrige. Rien n'est écrit.",
            mois,
            socle::texte::euros(brut_permanent)
        ));
    }
    for ctp in ctps {
        if !effectif.retient(ctp)? || (en_zone && ctp.assiette.is_some_and(AssietteDuBordereau::hors_alsace_moselle)) {
            continue;
        }
        let (valeur, par_montant) = valeur_ctp(&somme, ctp)?;
        // Une reduction ou une deduction que personne n'a n'est pas a declarer : une ligne en montant ne s'ecrit pas a zero.
        let seulement_non_nulle = par_montant || ctp.statut.is_some() || ctp.population.is_some() || ctp.assiette.is_some_and(AssietteDuBordereau::ne_s_ecrit_que_non_nulle);
        if seulement_non_nulle && valeur.est_nul() {
            continue;
        }
        let v = droit::regles::declare(valeur)?;
        lignes.push(ligne(
            ctp.code.clone(),
            ctp.qualifiant,
            taux_at_du_ctp(ctp, bar)?,
            if par_montant { None } else { Some(v) },
            if par_montant { Some(v) } else { None },
            None,
        ));
    }
    let mut mobilites = Mobilites::default();
    for p in paies {
        mobilites.dus(p, bar)?;
    }
    lignes.extend(mobilites.lignes()?);
    if let Some(s) = solde_ta {
        let code = droit::regles::regles()?.codes_du_bordereau.solde_de_la_taxe_d_apprentissage.code.clone();
        lignes.push(ligne(code, QualifiantDAssiette::AutreAssiette, None, Some(s.assiette), None, None));
    }
    if let Some(d) = doeth {
        if let Some((ctp, montant)) = d.bordereau()? {
            lignes.push(ligne(ctp, QualifiantDAssiette::AutreAssiette, None, Some(montant), None, None));
        }
    }
    // La contribution supplementaire a l'apprentissage de mars : le CTP 998, son montant en 23.004 (taux de 100 %),
    // comme le CTP 730 de l'OETH (guide Urssaf du 12/03/2026, l. 2453-2458 ; `csa`).
    if let Some((ctp, montant)) = csa.map(crate::csa::Csa::bordereau).transpose()?.flatten() {
        lignes.push(ligne(ctp, QualifiantDAssiette::AutreAssiette, None, Some(montant), None, None));
    }
    Ok(lignes)
}

/// Le bordereau Urssaf d'un mois d'origine que la DSN courante regularise : par CTP, la difference « corrige moins
/// declare » (`assiette_declaree`), la meme que celle que porte le nominatif.
///
/// UN TAUX AT/MP QUI A CHANGE DEPUIS LA DECLARATION : l'assiette declaree s'annule a son taux, l'assiette corrigee se declare
/// au taux du mois, sur deux lignes. « Pour la maille agrégée, une régularisation d’erreur de taux consiste à annuler le
/// montant initialement déclaré et à effectuer une nouvelle déclaration avec le nouveau montant » (guide Urssaf des
/// regularisations v5.2, § 3.5, `atelier/reference/sources/editeur-dsn/guide-urssaf-regularisation-v5.2-20261019.txt`). Au
/// meme taux, une seule ligne porte la difference.
///
/// `bar_o` : le bareme du mois d'origine POUR L'ETABLISSEMENT de la DSN (`bar_du`), le meme que celui du nominatif de la
/// correction et du bordereau courant. Point 25 : il etait pris sans `surcharger`, et un etablissement
/// secondaire valorisait son bordereau regularise au taux AT/MP du principal (23.003, `taux_at_du_ctp`) ; regle 8,
/// chaque etablissement a le sien.
///
/// LES RAPPELS DE SALAIRE QUI CORRIGENT CE MOIS (`rappels`, chacun `RappelCotise::en_paie` : sa difference
/// `calcul(R + rappel) − calcul(R)`, la meme que son nominatif, `rappels_du_versement`) s'y ajoutent au corrige, sans
/// rien de declare : ils n'ont jamais ete declares, et la regularisation « s'opère en différentiel » (guide Urssaf des
/// regularisations v5.2, `atelier/reference/sources/editeur-dsn/guide-urssaf-regularisation-v5.2-20261019.txt` l. 714).
fn lignes_regularisees(
    orgs: &Organismes, ent: &ChampsEntreprise, regs: &[Regularisation], rappels: &[&Paie], mois_o: Mois, bar_o: &BaremeDuMois, effectif: &Seuils,
) -> R<Vec<LigneBordereau>> {
    let siens: Vec<&Regularisation> = regs.iter().filter(|r| r.mois == mois_o).collect();
    // Une paie corrigee redit les rappels de salaire qu'elle verse (`bloc_regularisation`) : ils sont du corrige du mois
    // qu'ils corrigent, comme ce que la paie declaree en versait est du declare de ce mois (`PartDeclaree`).
    let des_corrigees: Vec<Paie> =
        regs.iter().flat_map(|r| r.apres.rappels.iter().filter(|x| x.mois_rappele == mois_o).map(|x| x.en_paie(&r.apres))).collect();
    let mut parts: Vec<(&Regularisation, PartDeclaree)> = Vec::new();
    for r in regs {
        parts.extend(PartDeclaree::de(r)?.into_iter().filter(|p| p.mois == mois_o).map(|p| (r, p)));
    }
    let rappels: Vec<&Paie> = rappels.iter().copied().chain(des_corrigees.iter()).collect();
    let rappels = rappels.as_slice();
    let apres = assiettes_ctp(&siens.iter().flat_map(|r| r.apres.elementaires()).chain(rappels.iter().copied()).collect::<Vec<_>>(), bar_o)?;
    let mut lignes = Vec::new();
    let ctps = crate::assujettissement::ctp_sans_la_taxe_non_due(orgs.ctp_urssaf().to_vec(), taxe_apprentissage_non_due_du_mois(ent, mois_o)? || bar_o.taxe_apprentissage_exoneree)?;
    for ctp in &ctps {
        if !effectif.retient(ctp)? {
            continue;
        }
        let (corrige, par_montant) = valeur_ctp(&apres, ctp)?;
        let (cle, _) = cle_ctp(ctp)?;
        // Ce que chaque taux porte : le declare, en negatif, au sien ; puis le corrige, a celui du mois.
        let mut par_taux: Vec<(Option<TauxDeLaLigne>, Montant)> = Vec::new();
        let mut porter = |taux: Option<TauxDeLaLigne>, m: Montant| match par_taux.iter_mut().find(|(t, _)| *t == taux) {
            Some((_, x)) => *x += m,
            None => par_taux.push((taux, m)),
        };
        for (r, part) in &parts {
            let numero = r.apres.engagement.numero_declare()?;
            let lu = match assiette_declaree(cle, r, part, bar_o)? {
                Ok(v) if v.est_nul() => continue,
                Ok(v) if ctp.taux_at.is_some() => taux_at_declare(part).map(|t| (Some(t), v)),
                lu => lu.map(|v| (None, v)),
            };
            let (taux, v) = lu.map_err(|e| {
                e.reformuler(|e| format!(
                    "Correction de {} (contrat {}) : la ligne {} ({}) du bordereau Urssaf de ce mois, assiette « {} », ne se recompose pas depuis ce que {} a déclaré pour le contrat : {}. Le bordereau d'une régularisation porte la différence « corrigé moins déclaré », comme le nominatif ; elle ne se devine pas. Rien n'est écrit.",
                    r.mois,
                    numero,
                    ctp.code,
                    ctp.qualifiant,
                    cle,
                    r.declare.dit(),
                    e
                ))
            })?;
            porter(taux, -v);
        }
        if !corrige.est_nul() {
            porter(taux_at_du_ctp(ctp, bar_o)?, corrige);
        }
        for (taux_at, m) in par_taux {
            let v = droit::regles::declare(m)?;
            if v.est_nul() {
                continue;
            }
            let code = ctp.code.clone();
            if par_montant && v < Montant::ZERO {
                // Une reduction qui BAISSE (un salaire corrige a la hausse) : son CTP de regularisation, en assiette (23.004)
                // et sans signe, et non le CTP de la reduction en montant negatif. Guide declaratif Urssaf 5.1, § 8.2,
                // « Schema de l'attendu declaratif » : « Ctp 668/671 : […] Montant de cotisation (reduction) XX ; Ctp
                // 669/801 : Montant d'assiette XX », « les montants ne doivent pas comporter de signe ; les CTP comprennent
                // les signes necessaires » (atelier/reference/sources/editeur-dsn/guide-urssaf-regularisation.txt, lignes
                // 1341-1362). La table des CTP valorise 669 et 801 (format E) a 100 % : le montant du bordereau est celui
                // qu'aurait deduit le montant negatif.
                let qualifiant = ctp.qualifiant;
                let regularisation = ctp_de_regularisation(&code, &siens, rappels, bar_o)?.ok_or_else(|| {
                    socle::echec::cle(
                        socle::mots!(
                            "Correction de {} : la ligne {} ({}) du bordereau Urssaf baisse de {}, et le barème du mois ne dit pas sous quel CTP se régularise cette réduction : un montant de réduction ne s'écrit pas négatif. Rien n'est écrit.",
                            mois_o,
                            code,
                            qualifiant,
                            socle::texte::euros(-v)
                        ),
                        "reduction_generale.ctp_regularisation",
                    )
                })?;
                lignes.push(ligne(regularisation, qualifiant, taux_at, Some(-v), None, None));
                continue;
            }
            if ctp.assiette == Some(AssietteDuBordereau::ForfaitSocial) && v < Montant::ZERO {
                // Un forfait social trop declare : son CTP de regularisation (478, qualifiant 921, format F), le montant de
                // cotisation, sans signe, et non le 479 en assiette negative. Table d'equivalence de l'Urssaf : « Les
                // régularisations du forfait social à 8% sont à produire en utilisant le CTP 478 » ; le 478 « sert à
                // régulariser un excédent de cotisations déclarées au titre des CTP 012, 479, 480 et 578 », et « Dans la
                // rubrique « Montant de cotisation » (S21.G00.23.005), ce montant doit figurer sans signe négatif »
                // (`atelier/reference/sources/chomage-permanents/urssaf-equivalence-dida-20260611.csv`, l. 742-746 et 1401).
                // Le montant : ce que l'Urssaf aurait valorise d'un 479 portant la baisse, son assiette a l'euro (`v`) au taux
                // du forfait social du mois d'origine (la table valorise le 479, format E, a 8 %), au centime, comme le 669 et
                // le 801 reprennent l'assiette que le CTP de la reduction aurait valorisee. `v` n'est pas nul (plus haut) :
                // le montant ne l'est pas non plus, et l'ecart s'ecrit toujours.
                let fs = forfait_social_du_mois(&siens, rappels, bar_o)?.ok_or_else(|| {
                    socle::echec::cle(
                        socle::mots!(
                            "Correction de {} : l'assiette du forfait social (CTP {}) baisse de {}, et le barème du mois ne dit pas le forfait social : son taux et son CTP de régularisation manquent. Rien n'est écrit.",
                            mois_o,
                            code,
                            socle::texte::euros(-v)
                        ),
                        "forfait_social",
                    )
                })?;
                let montant = (-v).fois_taux(fs.taux_pat).au_centime();
                lignes.push(ligne(fs.ctp_regularisation, fs.qualifiant_regularisation, None, None, Some(montant), None));
                continue;
            }
            lignes.push(ligne(
                code,
                ctp.qualifiant,
                taux_at,
                if par_montant { None } else { Some(v) },
                if par_montant { Some(v) } else { None },
                None,
            ));
        }
    }
    let mut mobilites = Mobilites::default();
    for (r, part) in &parts {
        mobilites.retirer_les_declares(&r.declare, part)?;
    }
    for p in siens.iter().flat_map(|r| r.apres.elementaires()).chain(rappels.iter().copied()) {
        mobilites.dus(p, bar_o)?;
    }
    lignes.extend(mobilites.lignes()?);
    Ok(lignes)
}

/// Le CTP qui regularise le CTP de reduction `code` (668 -> 669, 671 -> 801) : `declaration_de_la_reduction.ctp_regularisation`
/// de la pile de bareme d'un des contrats corriges, celle dont `ctp` est ce code (le bareme livre :
/// `par_nature.permanent` et `par_statut.technicien`). Aucun : `None`.
fn ctp_de_regularisation(code: &CodeCtp, siens: &[&Regularisation], rappels: &[&Paie], bar: &BaremeDuMois) -> R<Option<CodeCtp>> {
    for p in siens.iter().flat_map(|r| r.apres.elementaires().into_iter().chain(r.avant.elementaires())).chain(rappels.iter().copied()) {
        {
            let pile = bareme_de(p, bar)?;
            let Some(dsn) = reduction_dsn(&pile) else { continue };
            if dsn.ctp.as_ref() == Some(code) {
                if let Some(x) = dsn.ctp_regularisation.clone() {
                    return Ok(Some(x));
                }
            }
        }
    }
    Ok(None)
}

/// Le forfait social du bareme du mois d'origine (son taux, son CTP de regularisation), lu sur la pile d'un des contrats
/// corriges, comme `ctp_de_regularisation` : la pile de tout contrat le porte (`bareme::bareme_forfait_social`). Aucune
/// paie : `None`.
fn forfait_social_du_mois(siens: &[&Regularisation], rappels: &[&Paie], bar: &BaremeDuMois) -> R<Option<droit::forme_bareme::ForfaitSocial>> {
    let mut paies = siens.iter().flat_map(|r| r.apres.elementaires().into_iter().chain(r.avant.elementaires())).chain(rappels.iter().copied());
    paies.next().map(|p| Ok(bareme_de(p, bar)?.forfait_social.clone())).transpose()
}

/// S21.G00.20.002 d'un versement : la reference de l'organisme, le compte France Travail de la fiche Employeur.
pub fn reference_versement(v: &Versement, ent: &ChampsEntreprise) -> R<Option<String>> {
    if v.organisme != droit::organismes::base()?.versements.france_travail.organisme {
        return Ok(None);
    }
    Ok(ent.france_travail_dossier_recouvrement.portee().map(|s| s.trim().to_string()))
}

/// Le montant d'un versement : la somme des totaux du mois dont la cle va a ce versement (`Organismes::versement_de_la_cle`,
/// ou le journal comptable lit aussi l'organisme d'une cotisation). Une cle qu'aucune cotisation du mois ne porte n'ajoute
/// rien.
fn montant_versement(orgs: &Organismes, v: &Versement, totaux: &[(CleDeTotalisation, Montant)]) -> Montant {
    totaux.iter().filter(|(k, _)| orgs.versement_de_la_cle(k).is_some_and(|w| w.organisme == v.organisme)).fold(Montant::ZERO, |a, (_, m)| a + *m)
}

// ------------------------------------ le versement a un organisme complementaire
//
// Les composants d'un versement de prevoyance (bloc S21.G00.55, norme 2026.1, `atelier/reference/norme-dsn/texte/
// bloc-S21.G00.55.txt`) se LISENT dans ce que le fichier declare, une fois les individus ecrits : chaque cotisation
// d'une base rattachee a une affiliation (78.005) va au contrat que cette affiliation reference (70.012 -> 70.013 ->
// 15.005), et le code d'affectation est la reference de ce contrat (« Le contrat mentionne doit faire l'objet d'un bloc
// Adhesion Prevoyance S21.G00.15 dans la declaration », p. 260, lignes 72-74 ; CCH-11, lignes 75-79 : le couple
// 20.001 / 55.003 se retrouve en 15.002 / 15.001). Le montant d'un composant est « la part du versement affectee au
// contrat [...] pour la periode d'affectation » (p. 259, lignes 44-46) ; la periode est « une periode civile complete
// (mois, trimestre, semestre ou annee) contenant la ou les periodes cotisees » (p. 260, lignes 85-87). Le versement
// (20.005) est la somme de ses composants, ou zero si elle est negative (bloc-S21.G00.20.txt, p. 157, lignes 191-193
// et CCH-12 lignes 211-213).

/// Un composant de versement (bloc S21.G00.55), lu dans le fichier.
#[derive(Clone, Debug, PartialEq)]
pub struct Composant {
    /// L'organisme de l'adhesion (S21.G00.15.002), celui du versement (S21.G00.20.001).
    pub organisme: IdentifiantDOrganisme,
    /// La reference du contrat chez l'organisme (S21.G00.15.001), le code d'affectation (S21.G00.55.003).
    pub code: String,
    /// S21.G00.55.004.
    pub periode: PeriodeDAffectation,
    pub montant: Montant,
}

/// LA PERIODE D'AFFECTATION D'UN COMPOSANT DE VERSEMENT (S21.G00.55.004), « AAAAPNN » : l'annee, puis le trimestre (T01
/// a T04), le semestre (S01, S02) ou l'annee (A00) (`formats-dsn-*-base.json`, CSL 00, qui admet aussi le mois et
/// l'exercice, que le moteur n'ecrit pas) : celle qui contient les periodes cotisees (`periode_d_affectation`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PeriodeDAffectation {
    Trimestre(Annee, u32),
    Semestre(Annee, u32),
    Annee(Annee),
}

impl Display for PeriodeDAffectation {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            PeriodeDAffectation::Trimestre(a, t) => write!(f, "{}T{:02}", a, t),
            PeriodeDAffectation::Semestre(a, s) => write!(f, "{}S{:02}", a, s),
            PeriodeDAffectation::Annee(a) => write!(f, "{}A00", a),
        }
    }
}

/// La plus petite periode civile (trimestre, semestre, annee) qui contient la periode cotisee d'une base 78 (ses deux
/// dates JJMMAAAA). Le trimestre etait deja la periode ecrite pour un mois courant ; la norme l'admet (p. 260, ligne 89).
fn periode_d_affectation(cotisee: &Periode) -> R<PeriodeDAffectation> {
    let (debut, fin) = (cotisee.debut(), cotisee.fin());
    // Le code de la norme (« AAAAPNN ») se compte du numero des mois du premier et du dernier jour : sa porte.
    let (premier, dernier) = (debut.mois_civil(), fin.mois_civil());
    let ((a1, m1), (a2, m2)) = ((premier.annee(), premier.numero()), (dernier.annee(), dernier.numero()));
    if a1 != a2 {
        return Err(refus!(
            "S21.G00.55.004 : une base de prévoyance couvre du {} au {}, de part et d'autre d'un 1er janvier ; la période \
d'affectation est « une période civile complète [...] contenant la ou les périodes cotisées » et aucune \
ne les contient toutes. Rien n'est écrit.",
            debut.jjmmaaaa(),
            fin.jjmmaaaa()
        ));
    }
    let (t1, t2) = ((m1 - 1) / 3 + 1, (m2 - 1) / 3 + 1);
    let (s1, s2) = ((m1 - 1) / 6 + 1, (m2 - 1) / 6 + 1);
    Ok(if t1 == t2 {
        PeriodeDAffectation::Trimestre(a1, t1)
    } else if s1 == s2 {
        PeriodeDAffectation::Semestre(a1, s1)
    } else {
        PeriodeDAffectation::Annee(a1)
    })
}

/// Les composants de versement que declarent les lignes `lignes` (le fichier en cours, individus ecrits), dans l'ordre
/// ou ils apparaissent, cumules par organisme, code d'affectation et periode.
pub fn composants_de_versement(lignes: &[(RubriqueDeLaNorme, String)]) -> R<Vec<Composant>> {
    const LIBELLE_15: RubriqueDeLaNorme = droit::rubrique!("S21.G00.15.001");
    const ORGANISME_15: RubriqueDeLaNorme = droit::rubrique!("S21.G00.15.002");
    const REFERENCE_15: RubriqueDeLaNorme = droit::rubrique!("S21.G00.15.005");
    const NOM: RubriqueDeLaNorme = Fichier::NOM;
    const AFFILIATION_70: RubriqueDeLaNorme = droit::rubrique!("S21.G00.70.012");
    const REFERENCE_70: RubriqueDeLaNorme = droit::rubrique!("S21.G00.70.013");
    const CODE_78: RubriqueDeLaNorme = droit::rubrique!("S21.G00.78.001");
    const DEBUT_78: RubriqueDeLaNorme = droit::rubrique!("S21.G00.78.002");
    const FIN_78: RubriqueDeLaNorme = droit::rubrique!("S21.G00.78.003");
    const AFFILIATION_78: RubriqueDeLaNorme = droit::rubrique!("S21.G00.78.005");
    const COMPOSANT_79: RubriqueDeLaNorme = droit::rubrique!("S21.G00.79.001");
    const CODE_81: RubriqueDeLaNorme = droit::rubrique!("S21.G00.81.001");
    const MONTANT_81: RubriqueDeLaNorme = droit::rubrique!("S21.G00.81.004");
    // 15.005 -> (15.001, 15.002)
    let mut adhesions: HashMap<ReferenceDAdhesion, (String, IdentifiantDOrganisme)> = HashMap::new();
    let (mut lib15, mut org15) = (String::new(), None::<IdentifiantDOrganisme>);
    // 70.012 -> 70.013, pour l'individu en cours (les identifiants y sont uniques, `bloc_contrat`).
    let mut ids: HashMap<IdentifiantDAffiliation, ReferenceDAdhesion> = HashMap::new();
    let mut id70: Option<IdentifiantDAffiliation> = None;
    let mut nom = String::new();
    // La base 78 en cours : (78.002, 78.003, 78.005) ; et le code de la cotisation 81 en cours.
    let mut base: Option<(String, String, Option<IdentifiantDAffiliation>)> = None;
    let mut code81 = String::new();
    let mut out: Vec<Composant> = Vec::new();
    for (k, v) in lignes {
        let (k, v) = (*k, v.clone());
        if ![CODE_78, COMPOSANT_79, CODE_81].iter().any(|b| k.du_meme_bloc(*b)) {
            base = None;
        }
        match k {
            LIBELLE_15 => lib15 = v,
            ORGANISME_15 => org15 = Some(IdentifiantDOrganisme::lire(&v)?),
            REFERENCE_15 => {
                let org = org15.clone().ok_or_else(|| refus!("S21.G00.15.005 {} sans S21.G00.15.002 : l'adhésion n'a pas d'organisme.", v))?;
                adhesions.insert(ReferenceDAdhesion::lire(&v)?, (lib15.clone(), org));
            }
            // Un individu commence a son nom, que tout individu ecrit (le NIR manque a qui n'en a pas : `ntt::poser_nir`).
            NOM => {
                ids.clear();
                nom = v;
            }
            AFFILIATION_70 => id70 = Some(IdentifiantDAffiliation::lire(&v)?),
            REFERENCE_70 => {
                if let Some(i) = id70.take() {
                    ids.insert(i, ReferenceDAdhesion::lire(&v)?);
                }
            }
            CODE_78 => base = Some((String::new(), String::new(), None)),
            DEBUT_78 => {
                if let Some(b) = base.as_mut() {
                    b.0 = v;
                }
            }
            FIN_78 => {
                if let Some(b) = base.as_mut() {
                    b.1 = v;
                }
            }
            AFFILIATION_78 => {
                if let Some(b) = base.as_mut() {
                    b.2 = Some(IdentifiantDAffiliation::lire(&v)?);
                }
            }
            CODE_81 => code81 = v,
            MONTANT_81 => {
                let (debut, fin, aff) = match &base {
                    Some((d, f, Some(a))) => (d, f, a),
                    _ => continue,
                };
                let textes = droit::avis::textes()?;
                let reference = ids.get(aff).ok_or_else(|| {
                    refus!(
                        "Salarié {} : la cotisation {} est rattachée à l'affiliation {}, que son contrat ne déclare pas : l'adhésion à qui elle se verse ne se lit nulle part. Rien n'est écrit.",
                        nom, code81, aff
                    ).selon(&textes.contrat_de_prevoyance_declare)
                })?;
                let (code, organisme) = adhesions.get(reference).cloned().ok_or_else(|| {
                    refus!(
                        concat!("Salarié {} : le contrat se rattache à l'adhésion {}, que la DSN ne déclare \
pas. Ce contrat doit figurer, avec sa référence, dans ", droit::page!(Organismes), " ouvert sur le mois déclaré. Rien n'est écrit."),
                        nom, reference
                    ).selon(&textes.contrat_de_prevoyance_declare)
                })?;
                let montant: Montant = socle::grandeurs::lu::norme(&v)
                    .ok_or_else(|| socle::echec::a_la_cle(&format!("Le montant de la cotisation {} ne se lit pas (S21.G00.81.004).", code81), "S21.G00.81.004", v))?;
                let periode = match (crate::dsn_lue::jour_dsn(debut), crate::dsn_lue::jour_dsn(fin)) {
                    (Some(d), Some(f)) => periode_d_affectation(&Periode::du_au(d, f)?)?,
                    _ => return Err(refus!("S21.G00.55.004 : période cotisée illisible ({} - {}).", debut, fin)),
                };
                match out.iter_mut().find(|c| c.organisme == organisme && c.code == code && c.periode == periode) {
                    Some(c) => c.montant += montant,
                    None => out.push(Composant { organisme, code, periode, montant: Montant::ZERO + montant }),
                }
            }
            _ => {}
        }
    }
    Ok(out)
}

/// Ce que les composants de versement d'un organisme complementaire font verser (S21.G00.20.005) : leur somme, ou zero et
/// le credit quand elle est negative (`bordereau::a_verser`). Le bloc 20 et l'ordre le lisent ici.
fn a_verser_aux_composants(composants: &[&Composant]) -> bordereau::AVerser {
    bordereau::a_verser(composants.iter().fold(Montant::ZERO, |s, c| s + c.montant))
}

/// Le bloc 20 d'un organisme complementaire et ses composants 55, ou rien si aucun composant ne porte de montant.
fn versement_complementaire(
    v: &Versement, identifiant: &IdentifiantDOrganisme, ent: &ChampsEntreprise, banque: &droit::fiche::Banque, composants: &[&Composant], periode: &Periode, echeance: Option<Jour>,
) -> R<Vec<(RubriqueDeLaNorme, String)>> {
    if composants.iter().all(|c| c.montant.est_nul()) {
        return Ok(Vec::new());
    }
    // « sauf si cette somme fait ressortir un montant negatif. Auquel cas un montant nul doit etre renseigne » (p. 157).
    let montant = a_verser_aux_composants(composants).montant;
    let mut f = Fichier::nouveau();
    f.add(droit::rubrique!("S21.G00.20.001"), identifiant);
    if let Some(r) = reference_versement(v, ent)? {
        f.add(droit::rubrique!("S21.G00.20.002"), r);
    }
    f.add_case(droit::rubrique!("S21.G00.20.003"), &banque.bic, &droit::fiche::LaBanque, droit::fiche::CaseBanque::Bic)?;
    f.add_case(droit::rubrique!("S21.G00.20.004"), &banque.iban, &droit::fiche::LaBanque, droit::fiche::CaseBanque::Iban)?;
    f.add(droit::rubrique!("S21.G00.20.005"), norme::montant(montant));
    f.add(droit::rubrique!("S21.G00.20.006"), periode.debut().jjmmaaaa());
    f.add(droit::rubrique!("S21.G00.20.007"), periode.fin().jjmmaaaa());
    f.add(droit::rubrique!("S21.G00.20.010"), "05");
    if let Some(j) = echeance {
        f.add(droit::rubrique!("S21.G00.20.011"), j.jjmmaaaa());
    }
    for c in composants {
        f.add(droit::rubrique!("S21.G00.55.001"), norme::montant(c.montant));
        f.add(droit::rubrique!("S21.G00.55.003"), &c.code);
        f.add(droit::rubrique!("S21.G00.55.004"), &c.periode);
    }
    Ok(f.lignes)
}

// ------------------------------------------------- le versement a la DGFiP
//
// Le prelevement a la source retenu se reverse par la DSN, dans un bloc 20 a part (norme 2026.1, bloc S21.G00.20,
// `atelier/reference/norme-dsn/texte/bloc-S21.G00.20.txt`) : 20.001 = « DGFIP » (p. 154, ligne 47), 20.002 =
// « DGFIP_PAS » (p. 155, ligne 104 ; CCH-11 p. 156, lignes 125-127), 20.005 « arrondi a l'entier le plus proche »
// (p. 157, lignes 194-199), 20.006 et 20.007 le premier et le dernier jour du mois principal declare (p. 158 ligne
// 248, p. 159 ligne 301), 20.010 « 05 » (CCH-14 p. 161, lignes 428-430), 20.011 « non concerne » (p. 161, ligne 466),
// 20.012 interdite en prelevement SEPA (CCH-13 p. 162, lignes 527-529). Aucun bloc 55 : il est « a destination des
// organismes complementaires » (bloc-S21.G00.55.txt, ligne 34).

/// S21.G00.20.001 et S21.G00.20.002 du versement du prelevement a la source.
pub const DGFIP: IdentifiantDOrganisme = IdentifiantDOrganisme::du_moteur("DGFIP");
pub const DGFIP_PAS: &str = "DGFIP_PAS";

/// Les coordonnees bancaires du compte preleve (S21.G00.20.003 et .004) : la fiche Employeur, `banque`. Absentes, la
/// DSN ne s'ecrit pas : un versement en prelevement SEPA (20.010 = 05) les exige (CCH-12 et SIG-13, p. 161).
fn banque_du_prelevement(ent: &ChampsEntreprise) -> R<&droit::fiche::Banque> {
    let banque = ent.banque.dite();
    let manque: Vec<&str> = [(banque.and_then(|b| b.bic.portee()), "le BIC (S21.G00.20.003)"), (banque.and_then(|b| b.iban.portee()), "l'IBAN (S21.G00.20.004)")]
        .iter()
        .filter(|(c, _)| c.is_none())
        .map(|(_, l)| *l)
        .collect();
    if !manque.is_empty() {
        return Err(droit::fiche::CaseARemplir::de_l_entreprise(droit::fiche::CaseEntreprise::Banque).refus(socle::echec::Classe::Refuse, socle::mots!(
            "Coordonnées bancaires absentes de la fiche Employeur : {}. Chaque versement de la DSN (Urssaf, DGFiP, \
caisses) se paie par prélèvement SEPA sur ce compte. Le compte et son BIC sont sur le RIB de la compagnie. Rien n'est écrit.",
            manque.join(" et ")
        )).selon(&droit::avis::textes()?.compte_preleve));
    }
    ent.banque.exigee(&ent, droit::fiche::CaseEntreprise::Banque)
}

/// Le prelevement a la source que CE fichier retient : la somme des S21.G00.50.009 (versements du mois et
/// regularisations positives) et des S21.G00.56.007 (regularisations d'un indu, negatives). Les 56.007 « sont
/// à prendre en compte dans le calcul du montant global dû à la DGFiP » (fiche DSN 1931) ; le versement DGFiP est le « montant des cotisations reglees » (20.005, p. 156) et le PAS
/// precompte est celui des 50.009 (p. 245) corrige des 56.007 (p. 263).
pub fn pas_retenu(lignes: &[(RubriqueDeLaNorme, String)]) -> R<Montant> {
    let mut s = Montant::ZERO;
    for (k, v) in lignes {
        if *k == droit::rubrique!("S21.G00.50.009") || *k == droit::rubrique!("S21.G00.56.007") {
            let k = k.to_string();
            let m: Montant = socle::grandeurs::lu::norme(v).ok_or_else(|| socle::echec::a_la_cle(&format!("Un montant ne se lit pas ({}).", k), &k, v))?;
            s += m;
        }
    }
    Ok(s)
}

/// Ce qui se reverse a la DGFiP (S21.G00.20.005) du PAS retenu `du` : « arrondi a l'entier le plus proche (les deux
/// decimales etant valorisees a zero) » (p. 157, ligne 194) : une somme due au fisc (`droit::regles::due_au_fisc`). UN PAS NEGATIF (les regularisations rendent plus que le mois ne retient) : « ces
/// rubriques doivent etre renseignees a 0.00 » (fiche net-entreprises 1931, l. 4 et 13 ; `bordereau::a_verser`). Le bloc
/// 20 et l'ordre le lisent ici.
fn a_verser_a_la_dgfip(du: Montant) -> R<Montant> {
    Ok(bordereau::a_verser(droit::regles::due_au_fisc(du)?.au_centime()).montant)
}

/// Le bloc 20 de la DGFiP, ou rien. `du` : le PAS retenu par le fichier ; `remplace` : la DSN est un annule et
/// remplace (type 03 ou 05), et `remplacee_versait_pas` dit si la declaration remplacee portait un versement DGFiP.
fn versement_dgfip(
    du: Montant, mois: Mois, periode: &Periode, banque: &droit::fiche::Banque, remplace: bool, remplacee_versait_pas: Option<bool>,
) -> R<Vec<(RubriqueDeLaNorme, String)>> {
    // Un PAS negatif : le bloc, que la fiche admet « par commodite » sur une DSN initiale, s'ecrit a zero pour que l'ecran
    // dise le remboursement a demander (fiche net-entreprises 1931).
    let credit = du < Montant::ZERO;
    let montant = a_verser_a_la_dgfip(du)?;
    let ecrire = if !montant.est_nul() || credit {
        true
    } else if remplace {
        // « Pour une declaration de type annule et remplace sans paiement de Prelevement a la source et deposee en
        // substitution d'une declaration pourvue d'un bloc Versement pour le Prelevement a la source, il est
        // obligatoire de declarer un bloc de Versement [...] a zero » (p. 157, lignes 195-199).
        match remplacee_versait_pas {
            Some(v) => v,
            None => {
                return Err(refus_avec(socle::mots!(
                    "Annule et remplace de {} sans prélèvement à la source à reverser : si la déclaration remplacée \
portait un versement DGFiP, celle-ci doit en porter un à 0.00 (S21.G00.20.005, norme p. 157). La DSN remplacée n'a \
pas pu être relue (le fichier du dernier dépôt accepté) : on ne devine pas. Rien n'est écrit.",
                    mois
                ), Lieu { chemin: Some(format!("{}/", documents::DossierDuMois::Sorties.chemin(mois))), ..Lieu::default() }))
            }
        }
    } else {
        // Rien a reverser : aucune rubrique ne l'exige, et le bloc Versement « doit etre renseigne seulement a
        // l'echeance de paiement » (chapitre 2, §2.2.2.6, p. 56, ligne 1900 du texte).
        false
    };
    if !ecrire {
        return Ok(Vec::new());
    }
    let mut f = Fichier::nouveau();
    f.add(droit::rubrique!("S21.G00.20.001"), DGFIP);
    f.add(droit::rubrique!("S21.G00.20.002"), DGFIP_PAS);
    f.add_case(droit::rubrique!("S21.G00.20.003"), &banque.bic, &droit::fiche::LaBanque, droit::fiche::CaseBanque::Bic)?;
    f.add_case(droit::rubrique!("S21.G00.20.004"), &banque.iban, &droit::fiche::LaBanque, droit::fiche::CaseBanque::Iban)?;
    f.add(droit::rubrique!("S21.G00.20.005"), norme::montant(montant));
    f.add(droit::rubrique!("S21.G00.20.006"), periode.debut().jjmmaaaa());
    f.add(droit::rubrique!("S21.G00.20.007"), periode.fin().jjmmaaaa());
    f.add(droit::rubrique!("S21.G00.20.010"), "05");
    Ok(f.lignes)
}

/// Le solde de la taxe d'apprentissage d'avril.
pub struct SoldeTa {
    pub annee: Annee,
    pub assiette: Montant,
    pub montant: Montant,
}

/// CE QUI A ETE DECLARE D'UN MOIS : pour chaque engagement valide de `mois`, dans l'ordre de l'ecran, la paie que la
/// derniere DSN qui a declare ce mois a portee (`engagement::etats::paie_declaree`, regle 4 : ce qui est declare se lit
/// dans la version sur laquelle la DSN est partie), ou sa paie ecrite si aucune DSN ne l'a encore declaree. Un
/// engagement en saisie n'y est pas : rien ne part de lui. Tous les etablissements : celui qu'on lit se garde a un seul
/// endroit, apres la garde du doublon (`engagement::etats::paies_du_mois_de`).
pub fn paies_declarees_du_mois(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, mois: Mois, departs: &engagement::departs::Departs) -> R<Vec<Paie>> {
    // Un mois sans saisie n'a rien declare.
    let declarees = |data: engagement::saisie::VueDuMois| -> R<Vec<Paie>> {
        let ctx_m = ctx.du_mois(mois)?;
        let mut out = Vec::new();
        for (i, e) in engagement::saisie::RangDansLeMois::de_chacun(&engagement::etats::tels_qu_ecrits(ctx, mois, departs)?) {
            let Some(v) = e.valide() else { continue };
            let p = match engagement::etats::paie_declaree(&ctx_m, compagnie, v.objet(), departs, mois)? {
                Some(p) => p,
                None => v.paie(ctx, compagnie, &data, i)?,
            };
            out.push(p);
        }
        Ok(out)
    };
    // Une carte validee du mois qui ne se lit pas : ce qui est declare ne se dit pas sans elle.
    let stock = engagement::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?;
    stock.toutes_les_validees_se_lisent(&ctx.lu, mois)?;
    Ok(stock.vue_du_mois(mois)?.map(declarees).transpose()?.into_iter().flatten().collect())
}

/// LES ASSIETTES DES CTP `codes` que le bordereau Urssaf de `mois` porte pour l'etablissement `nic` sur les paies
/// `paies`, une par code, tirees par la fonction qui ecrit le bordereau de la DSN (`lignes_bordereau`) : la taxe
/// d'apprentissage (992, 993) que lisent le solde d'avril et la contribution supplementaire de mars (`csa`).
fn assiettes_des_ctp(ctx: &Contexte, paies: &[Paie], mois: Mois, nic: &Nic, codes: &[CodeCtp], exoneres: &engagement::taxe_apprentissage::MoisExoneresDeTaxe) -> R<Vec<Montant>> {
    if paies.is_empty() {
        return Ok(vec![Montant::ZERO; codes.len()]);
    }
    let ctx = &ctx.du_mois(mois)?;
    let ent = &ctx.entreprise;
    let orgs = mur::organismes(ctx)?;
    let bar = bar_du(ctx, &orgs, nic, mois, exoneres)?;
    let refs: Vec<&Paie> = paies.iter().flat_map(|p| p.elementaires()).collect();
    let lignes = lignes_bordereau(&refs, &orgs, ent, nic, &bar, None, None, None, mois, &Seuils::du_mois(ctx, mois)?)?;
    Ok(codes.iter().map(|c| lignes.iter().filter(|l| l.code == *c).filter_map(|l| l.assiette).fold(Montant::ZERO, |a, m| a + m)).collect())
}

/// UN MOIS DES PAIES DE L'ANNEE D'UN ETABLISSEMENT (`paies_de_l_annee`) : ses paies d'ici, ses paies reprises
/// (`engagement::etats::RepriseDeLAnnee`) et ses paies mises de cote (une paie d'ici qui ne se calcule pas, une reprise
/// que la paie d'ici paie aussi).
pub struct MoisDeLAnnee {
    pub mois: Mois,
    pub validees: Vec<Paie>,
    pub reprises: Vec<engagement::etats::RepriseDeLAnnee>,
    pub de_cote: Vec<engagement::etats::PaieDeCote>,
}

/// LES PAIES DE L'ANNEE `annee` DE L'ETABLISSEMENT `nic`, mois par mois, ce que lisent les montants de l'annee d'une DSN
/// (le bloc 44 de decembre, le solde de la taxe d'apprentissage d'avril, la contribution supplementaire a l'apprentissage
/// de mars) : d'un mois saisi, ses paies declarees (`paies_declarees_du_mois`, regle 4), ou, pour `en_cours`, les paies
/// que la DSN en cours declare ; et, de chaque mois, celles que l'ancien logiciel a versees, assemblees par le seul
/// chemin qui les lit (`engagement::etats::paies_du_mois_de` : une paie jamais comptee deux fois, puis l'etablissement),
/// chacune telle que ces montants la lisent (`RepriseDeLAnnee` : ses chiffres et son contrat, sans sa paie rangee).
/// Chaque mois rend ses paies, ses reprises et ses paies mises de cote ; un mois sans rien n'est pas rendu.
pub fn paies_de_l_annee(
    ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, annee: Annee, nic: &Nic, en_cours: Option<(Mois, &[Paie])>, departs: &engagement::departs::Departs,
) -> R<Vec<MoisDeLAnnee>> {
    let mut out = Vec::new();
    for m in annee.les_mois() {
        // Toutes les paies d'ici du mois, de tous les etablissements : la garde du doublon les lit toutes, puis
        // `paies_du_mois_de` garde celles de `nic`.
        let declarees = |m: Mois| -> R<Vec<Paie>> {
            if !engagement::stock::Stock::du_dossier(&ctx.racine, &ctx.lu.catalogues)?.a_une_saisie(m)? {
                return Ok(Vec::new());
            }
            paies_declarees_du_mois(ctx, compagnie, m, departs).map_err(|e| e.reformuler(|e| format!("{} : {}", m, e)))
        };
        let ici = match en_cours {
            // Le mois de la DSN en cours : ce qu'elle declare pour `nic`, et ce que les autres etablissements ont declare.
            Some((mois, paies)) if mois == m => {
                let mut ici = paies.to_vec();
                let autres = declarees(m)?;
                if !autres.is_empty() {
                    let ent = ctx.du_mois(m)?.entreprise;
                    for p in autres {
                        if !bareme::salarie_de_l_etablissement(&ent, &p.salarie, nic)? {
                            ici.push(p);
                        }
                    }
                }
                ici
            }
            _ => declarees(m)?,
        };
        let (validees, reprises, de_cote) = engagement::etats::paies_du_mois_de(ctx, m, Some(nic), (ici, Vec::new()), &|i, p| {
            Ok(Ok(engagement::etats::RepriseDeLAnnee::lue(ctx, m, i, p)?))
        })?;
        if !validees.is_empty() || !reprises.is_empty() || !de_cote.is_empty() {
            out.push(MoisDeLAnnee { mois: m, validees, reprises, de_cote });
        }
    }
    Ok(out)
}

/// Les assiettes des CTP de la taxe d'apprentissage `codes` (992, 993) que les DSN de l'annee `annee` declarent pour
/// l'etablissement `nic`, une par code, sur les paies de l'annee (`paies_de_l_annee`) :
/// - d'une paie validee ici, celle que son bordereau porte (`assiettes_des_ctp`) ;
/// - d'une paie reprise de l'ancien logiciel (`RepriseDeLAnnee`, rangee ou dont la nature reste a dire), par une seule
///   regle (`assiette_ta_d_une_reprise`), sous le CTP que la table d'equivalence de l'Urssaf rattache a la cotisation 130
///   de la base 03 : 992 hors Alsace-Moselle, 993 pour un etablissement du Bas-Rhin, du Haut-Rhin ou de la Moselle
///   (`atelier/reference/sources/chomage-permanents/urssaf-equivalence-dida-20260611.csv`, l. 289 et 1756 ;
///   `bareme::alsace_moselle`).
/// Celle qu'une paie d'ici paie aussi ne compte pas, la paie d'ici fait foi.
pub fn assiettes_de_l_annee(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, annee: Annee, nic: &Nic, codes: &[CodeCtp], departs: &engagement::departs::Departs) -> R<Vec<Montant>> {
    let mut total = vec![Montant::ZERO; codes.len()];
    // Le socle de l'annee, lu une fois, et la majoration de chaque (nature, caisse) qu'une reprise lit.
    let mut socle_an: Option<std::sync::Arc<Pile>> = None;
    let mut majorations: Vec<((droit::natures::NatureDeContrat, bool), socle::grandeurs::Coefficient)> = Vec::new();
    let exoneres = engagement::taxe_apprentissage::MoisExoneresDeTaxe::nouveau(ctx);
    for MoisDeLAnnee { mois, validees, reprises, de_cote: _ } in paies_de_l_annee(ctx, compagnie, annee, nic, None, departs)? {
        for (t, a) in total.iter_mut().zip(assiettes_des_ctp(ctx, &validees, mois, nic, codes, &exoneres)?) {
            *t += a;
        }
        // Les reprises de `nic` : la zone de l'etablissement `nic` choisit le CTP, comme son bordereau
        // (`lignes_bordereau`).
        let mut assiettes: Vec<Montant> = Vec::new();
        for r in &reprises {
            // Un mois qui ne la doit pas (exonere, ou une association avant mars 2026) n'en declare aucune assiette, et le solde
            // n'en compte pas.
            if r.chiffres.assiette_taxe_apprentissage.is_none() && exoneres.non_due(mois)? {
                continue;
            }
            assiettes.push(assiette_ta_d_une_reprise(ctx, r, &mut socle_an, &mut majorations)?);
        }
        if !assiettes.is_empty() {
            let ent = ctx.du_mois(mois)?.entreprise;
            let [hors_zone, zone] = &droit::regles::regles()?.codes_du_bordereau.de_la_taxe_d_apprentissage();
            let ctp = if bareme::etablissement_en_alsace_moselle(&ent, Some(nic)) { zone } else { hors_zone };
            for a in assiettes {
                for (t, _) in total.iter_mut().zip(codes).filter(|(_, c)| *c == ctp) {
                    *t += a;
                }
            }
        }
    }
    Ok(total)
}

/// L'ASSIETTE DE LA TAXE D'APPRENTISSAGE D'UNE PAIE REPRISE `r`, la seule regle : celle que sa DSN deposee declare
/// (81.003 de la cotisation 130 : `ChiffresDUneReprise::assiette_taxe_apprentissage`) ; sinon, comme le bordereau d'ici
/// la tire d'une paie (`lignes_bordereau`, `TaPrincipale` et `TaAlsaceMoselle` : la base « brut majore 110 % » du
/// calcul), son assiette de securite sociale (`ChiffresDUneReprise::assiette_securite_sociale`) majoree de la
/// majoration des congés de son contrat, que sa nature et la caisse des Conges Spectacles decident
/// (`droit::bareme::majoration_de_l_apprentissage`, sur le socle de l'annee ; `RepriseDeLAnnee::caisse_conges` ;
/// `atelier/reference/sources/majoration-caisses-conges/`). Rien d'autre ne se lit : ni sa paie rangee, ni le bareme de
/// la compagnie (son taux AT/MP, ses adhesions), ni la contribution CPF-CDD de son contrat. Ce qui manque refuse en
/// nommant le geste qui le donne : le brut (`engagement::importe::OU_DONNER_LE_BRUT`), la nature
/// (`engagement::importe::OU_DIRE_LE_CONTRAT`). `socle_an` et `majorations` : lus une fois au premier besoin.
fn assiette_ta_d_une_reprise(
    ctx: &Contexte, r: &engagement::etats::RepriseDeLAnnee, socle_an: &mut Option<std::sync::Arc<Pile>>,
    majorations: &mut Vec<((droit::natures::NatureDeContrat, bool), socle::grandeurs::Coefficient)>,
) -> R<Montant> {
    if let Some(a) = r.chiffres.assiette_taxe_apprentissage {
        return Ok(a);
    }
    let mois = r.mois.libelle(socle::mois::Graphie::Accentuee);
    let Some(assiette) = r.chiffres.assiette_securite_sociale() else {
        return Err(socle::refus!(
            "Taxe d'apprentissage de {} : la paie de {} de {}, reprise de l'ancien logiciel, ne dit ni l'assiette de sa \
taxe d'apprentissage ni son salaire brut ; l'assiette de l'année ne se compte pas sans elle. Donner son salaire brut : {}. \
Rien n'est écrit.",
            r.mois.annee(),
            mois,
            r.qui,
            engagement::importe::OU_DONNER_LE_BRUT
        ));
    };
    let Some(nature) = r.nature else {
        return Err(socle::refus!(
            "Taxe d'apprentissage de {} : la paie reprise de {} de {} attend la nature de son contrat. Dire la nature de son \
contrat : {}. Rien n'est écrit.",
            r.mois.annee(),
            mois,
            r.qui,
            engagement::importe::OU_DIRE_LE_CONTRAT
        ));
    };
    let nat = nature.proprietes()?;
    let caisse = r.caisse_conges(ctx, &nat)?;
    let majoration = match majorations.iter().find(|(k, _)| *k == (nature, caisse)) {
        Some((_, m)) => *m,
        None => {
            let socle = match socle_an {
                Some(s) => s,
                None => socle_an.insert(ctx.socle_au(&r.mois.premier_jour())??),
            };
            let m = bareme::majoration_de_l_apprentissage(socle, &nat, caisse)?;
            majorations.push(((nature, caisse), m));
            m
        }
    };
    Ok((assiette * majoration).au_centime())
}

fn solde_taxe_apprentissage(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, mois: Mois, orgs: &Organismes, bar: &Pile, nic: &Nic, departs: &engagement::departs::Departs) -> R<Option<SoldeTa>> {
    if mois.de_l_annee() != droit::regles::regles()?.declarations_de_l_annee.solde_de_la_taxe_d_apprentissage.mois {
        return Ok(None);
    }
    // Le solde se prend sur l'assiette de la taxe hors d'Alsace-Moselle.
    let de_la_taxe = droit::regles::regles()?.codes_du_bordereau.taxe_d_apprentissage.code.clone();
    if !orgs.ctp_urssaf().iter().any(|c| c.code == de_la_taxe) {
        return Ok(None);
    }
    let annee = mois.annee().precedente()?;
    // Pas de solde d'une taxe que la fiche dit non due pour l'annee (R12, `assujettissement::taxe_apprentissage_non_due`).
    if droit::apprentissage::taxe_apprentissage_non_due(&ctx.entreprise, annee)? {
        return Ok(None);
    }
    let assiette = assiettes_de_l_annee(ctx, compagnie, annee, nic, &[de_la_taxe], departs)?[0];
    if assiette.est_nul() {
        return Ok(None);
    }
    let montant = bar.solde_taxe_apprentissage.montant(assiette);
    Ok(Some(SoldeTa { annee, assiette, montant }))
}

// ------------------------------------------------------- les controles

/// CCH-13 et SIG-23, verifies ici plutot qu'au point de depot ; et CCH-12 de S21.G00.78.005 : une base 31 « doit
/// contenir un identifiant existant en S21.G00.70.012 pour un contrat de travail dont le "Numéro de contrat –
/// S21.G00.40.009" est présent » (`atelier/reference/norme-dsn/texte/bloc-S21.G00.78.txt`, l. 419-422), et cet
/// identifiant est celui de l'adhesion sous laquelle sa cotisation se declare (`citees` : ce que `Fichier::citer` a
/// note de chaque base 31 ecrite).
fn verifier_affiliations(texte: &str, citees: &[(usize, Option<NumeroContrat>, IdentifiantDAffiliation, ReferenceDAdhesion)]) -> R<()> {
    // Un contrat du fichier : (le rang de son individu, son 40.009). Le numero est celui d'un salarie (CCH-12) et le
    // 70.012 se compte par individu : deux individus peuvent porter le meme numero et le meme identifiant. Le rang
    // compte les S21.G00.30.002 lus jusque-la, comme `Fichier::citer` ceux qu'il a ecrits ; le numero est `None` avant
    // le premier 40.009 de l'individu.
    let mut affiliations: BTreeSet<((usize, Option<NumeroContrat>), IdentifiantDAffiliation)> = BTreeSet::new();
    // L'adhesion (70.013) de chaque affiliation (contrat, 70.012), et l'affiliation dont on attend la reference.
    let mut references: HashMap<((usize, Option<NumeroContrat>), IdentifiantDAffiliation), ReferenceDAdhesion> = HashMap::new();
    let mut en_cours: Option<((usize, Option<NumeroContrat>), IdentifiantDAffiliation)> = None;
    const REFERENCE_70: RubriqueDeLaNorme = droit::rubrique!("S21.G00.70.013");
    // La base 31 qui ne cite aucune affiliation (sans 78.005) : `None`.
    let mut bases: BTreeSet<((usize, Option<NumeroContrat>), Option<IdentifiantDAffiliation>)> = BTreeSet::new();
    let mut vus: HashSet<(Option<IdentifiantDAffiliation>, String, String, String)> = HashSet::new();
    let mut doublons: BTreeSet<Option<IdentifiantDAffiliation>> = BTreeSet::new();
    let mut individu: usize = 0;
    let mut contrat: Option<NumeroContrat> = None;
    // La base 31 en cours : 78.002, 78.003, 78.005, et son contrat (78.006, sinon le dernier 40.009).
    let mut courant: Option<(String, String, Option<IdentifiantDAffiliation>, Option<NumeroContrat>)> = None;
    const NOM: RubriqueDeLaNorme = Fichier::NOM;
    const NUMERO_CONTRAT: RubriqueDeLaNorme = droit::rubrique!("S21.G00.40.009");
    const VERSEMENT: RubriqueDeLaNorme = droit::rubrique!("S21.G00.50.001");
    const AFFILIATION_70: RubriqueDeLaNorme = droit::rubrique!("S21.G00.70.012");
    const CODE_78: RubriqueDeLaNorme = droit::rubrique!("S21.G00.78.001");
    const DEBUT_78: RubriqueDeLaNorme = droit::rubrique!("S21.G00.78.002");
    const FIN_78: RubriqueDeLaNorme = droit::rubrique!("S21.G00.78.003");
    const AFFILIATION_78: RubriqueDeLaNorme = droit::rubrique!("S21.G00.78.005");
    const CONTRAT_78: RubriqueDeLaNorme = droit::rubrique!("S21.G00.78.006");
    const MONTANT_81: RubriqueDeLaNorme = droit::rubrique!("S21.G00.81.004");
    for ligne in texte.lines() {
        let (rubrique, valeur) = ligne_ecrite(ligne);
        match rubrique {
            Some(NOM) => {
                vus.clear();
                individu += 1;
                contrat = None;
            }
            Some(NUMERO_CONTRAT) => contrat = Some(NumeroContrat::lire(&valeur)?),
            // SIG-23 compare « au sein d'un même bloc « Versement individu - S21.G00.50 » » : chaque versement a les siennes.
            Some(VERSEMENT) => vus.clear(),
            Some(AFFILIATION_70) => {
                let cle = ((individu, contrat.clone()), IdentifiantDAffiliation::lire(&valeur)?);
                affiliations.insert(cle.clone());
                en_cours = Some(cle);
            }
            Some(REFERENCE_70) => {
                if let Some(cle) = en_cours.take() {
                    references.insert(cle, ReferenceDAdhesion::lire(&valeur)?);
                }
            }
            Some(CODE_78) => {
                // Sans 78.006 (contrat unique, p. 298), la base se rattache au contrat de l'individu : le dernier 40.009.
                courant = if BaseAssujettie::du_code(&valeur) == Some(BaseAssujettie::PrevoyanceSanteRetraite) { Some((String::new(), String::new(), None, contrat.clone())) } else { None };
            }
            _ => {
                if let Some(c) = courant.as_mut() {
                    match rubrique {
                        Some(DEBUT_78) => c.0 = valeur,
                        Some(FIN_78) => c.1 = valeur,
                        Some(AFFILIATION_78) => c.2 = Some(IdentifiantDAffiliation::lire(&valeur)?),
                        Some(CONTRAT_78) => c.3 = Some(NumeroContrat::lire(&valeur)?),
                        Some(MONTANT_81) => {
                            bases.insert(((individu, c.3.clone()), c.2.clone()));
                            let signe = if valeur.starts_with('-') { "-" } else { "+" };
                            let cle = (c.2.clone(), c.0.clone(), c.1.clone(), signe.to_string());
                            if vus.contains(&cle) {
                                doublons.insert(c.2.clone());
                            }
                            vus.insert(cle);
                            courant = None;
                        }
                        _ => {}
                    }
                }
            }
        }
    }
    let defaut = |detail: String| {
        refus_avec(socle::du_logiciel!("Une base de prévoyance cite une affiliation qui n'est pas la sienne."), Lieu { detail: Some(detail), ..Lieu::default() })
            .reclasser(socle::echec::Classe::DefautDuLogiciel)
    };
    for (contrat, id) in bases.iter().filter_map(|(c, a)| a.clone().map(|a| (c.clone(), a))) {
        if !affiliations.contains(&(contrat.clone(), id.clone())) {
            return Err(defaut(format!(
                "Une base 31 cite l'affiliation {} (S21.G00.78.005), qu'aucun bloc 70 du contrat {} ne déclare (S21.G00.70.012, CCH-12).",
                id,
                contrat_dit(&contrat)
            )));
        }
    }
    for (individu, contrat, id, attendue) in citees {
        let contrat = (*individu, contrat.clone());
        let ecrite = references.get(&(contrat.clone(), id.clone()));
        if ecrite != Some(attendue) {
            let dit = match ecrite {
                Some(r) => format!("dont le bloc 70 déclare l'adhésion {} (S21.G00.70.013)", r),
                None => "qu'aucun bloc 70 du contrat ne déclare (S21.G00.70.012, CCH-12)".to_string(),
            };
            return Err(defaut(format!(
                "Une base 31 du contrat {} se déclare sous l'adhésion {} et cite l'affiliation {} (S21.G00.78.005), {}.",
                contrat_dit(&contrat),
                attendue,
                id,
                dit
            )));
        }
    }
    if !doublons.is_empty() {
        return Err(refus_avec(socle::du_logiciel!("Le barème de l'année déclare deux fois une même affiliation de prévoyance."), Lieu { detail: Some(format!(
            "Affiliation(s) prévoyance déclarées DEUX FOIS en base 31 pour un même versement, même période et même \
signe : {} (S21.G00.78.001/SIG-23).\n  Ce n'est admis que sur un contrat de mission (S21.G00.40.007 = 03). Les \
`cotisations_dsn` du barème en déclarent deux pour la même affiliation.",
            doublons.iter().map(citee_par_la_base).collect::<Vec<_>>().join(", ")
        )), ..Lieu::default() }));
    }
    let mut manquantes: Vec<String> = affiliations
        .iter()
        .filter(|(c, a)| !bases.contains(&(c.clone(), Some(a.clone()))))
        .map(|(c, a)| format!("{} (contrat {})", a, contrat_dit(c)))
        .collect();
    manquantes.sort();
    if !manquantes.is_empty() {
        let mut dites: Vec<String> = bases.iter().map(|(_, a)| citee_par_la_base(a)).collect();
        dites.sort();
        return Err(refus_avec(socle::du_logiciel!("Le barème de l'année ne déclare pas la base de chaque affiliation de prévoyance."), Lieu { detail: Some(format!(
            "Affiliation(s) prévoyance sans base assujettie de code 31 : {} (S21.G00.78.001/CCH-13).\n  Le bloc 70 \
déclare {} affiliation(s) et le barème ne donne de cotisation 31 que pour {}. La plate-forme refuse la déclaration \
entière.\n  Une base 31 par affiliation, même à 0.00, et sous chacune une et une seule cotisation 81 de code 059 \
(CCH-15) : c'est aux `cotisations_dsn` du barème de les dire.",
            manquantes.join(", "),
            if affiliations.is_empty() { "aucune".to_string() } else { affiliations.len().to_string() },
            if dites.is_empty() { "aucune".to_string() } else { dites.join(", ") }
        )), ..Lieu::default() }));
    }
    Ok(())
}

/// Un contrat du fichier tel que le detail d'un refus le nomme : son 40.009 (rien avant le premier) et le rang de son
/// individu, puisque deux individus peuvent porter le meme numero.
fn contrat_dit((individu, numero): &(usize, Option<NumeroContrat>)) -> String {
    format!("{} de l'individu n° {}", numero.iter().map(NumeroContrat::to_string).collect::<String>(), individu)
}

/// L'affiliation qu'une base 31 cite, telle que le fichier l'ecrit en 78.005 : une base qui n'en cite aucune (78.005
/// absente, `None`) n'y ecrit rien.
fn citee_par_la_base(a: &Option<IdentifiantDAffiliation>) -> String {
    match a {
        Some(a) => a.to_string(),
        None => String::new(),
    }
}

// ----------------------------------------------------------- la generation

/// UN ORDRE DE PAIEMENT (bloc S21.G00.20) tel que la DSN l'ecrit : a qui (20.001), combien (20.005), pour quelle periode
/// (20.006, 20.007), pour quand (20.011), et le credit que la somme due laisse (`bordereau::credit` : ce que la compagnie
/// a verse en trop et que l'ordre ne reprend pas, ce qu'il reprend deja, l'Urssaf seulement ; `None` sans credit).
///
/// Ordre de paiement : bloc S21.G00.20 : à qui, combien, pour quelle période, pour quand, et le crédit que sa somme due
/// laisse, `documents::bordereau::Credit`. Ce qu'une somme due fait verser et laisse en crédit est un calcul,
/// `documents::bordereau::AVerser` ; l'ordre en clair que la boîte du dépôt montre,
/// `declarations::ordres_paiement::OrdreEnClair`, une réponse.
#[derive(Clone, Debug)]
pub struct OrdreDePaiement {
    pub organisme: IdentifiantDOrganisme,
    pub reference: Option<String>,
    pub montant: Montant,
    pub periode: Periode,
    pub date_paiement: Option<Jour>,
    pub destinataire: Destinataire,
    pub credit: Option<bordereau::Credit>,
}

/// UN BORDEREAU URSSAF (blocs S21.G00.22 et 23) tel que la DSN l'ecrit : la periode qu'il couvre (22.003, 22.004), son
/// total (22.005) et ses lignes 23. Le premier est celui du mois declare ; les suivants, ceux des mois que ses
/// corrections regularisent.
#[derive(Clone, Debug)]
pub struct BordereauEcrit {
    pub periode: Periode,
    pub total: Montant,
    pub lignes: Vec<LigneBordereau>,
}

/// Une DSN fabriquee : son texte, ses ordres de paiement dans l'ordre du fichier, ses bordereaux Urssaf, et ce que son
/// en-tete porte, que le journal des pieces ecrites note avec elle (`dsn_ecrite::TraceDeLaDsn`).
pub struct Fabriquee {
    pub texte: String,
    pub ordres: Vec<OrdreDePaiement>,
    pub bordereaux: Vec<BordereauEcrit>,
    pub trace: crate::dsn_ecrite::TraceDeLaDsn,
}

fn echeance_mois_suivant(mois: Mois, jour: u32) -> Jour {
    let suivant = mois.suivant();
    // Un jour que le mois n'a pas (le 31) : son dernier jour.
    match suivant.jour(jour) {
        Some(j) => j,
        None => suivant.dernier_jour(),
    }
}

/// LE BAREME D'UN MOIS POUR UN ETABLISSEMENT : le bareme empile pour la compagnie `lue` (`Contexte::bareme_lu`)
/// surcharge par ce que cette meme fiche dit de l'etablissement (`bareme::surcharger` : son taux AT/MP, son versement
/// mobilite). Dans la DSN, la seule facon de l'obtenir (regle 8 : chaque etablissement a son taux AT/MP) : le bordereau
/// courant, le bordereau regularise et le nominatif (`bar_du`) passent par elle. (La pile d'un salarie,
/// `bareme::bareme_applique`, surcharge de meme par l'etablissement du salarie.)
fn bareme_du_nic(ctx: &Contexte, lue: &bareme::EntrepriseLue, nic: &Nic, mois: Mois) -> R<Pile> {
    let pile = bareme::surcharger((*ctx.bareme_lu(&mois.premier_jour(), lue)?).clone(), &lue.fiche, nic)?;
    // Un etablissement dont la fiche ne dit aucune ligne AT/MP : la DSN ne declare rien sans elle (`surcharger` la note).
    match (&pile.taux_atmp, &pile.taux_atmp_manque) {
        (None, Some(manque)) => Err(manque.clone()),
        _ => Ok(pile),
    }
}

/// LES MOIS QUE `corrections` CORRIGENT D'UN CONTRAT DEJA DECLARE, dans l'ordre du calendrier, chacun avec son bloc 40
/// d'avant et d'apres, periode par periode, ecrits du meme bareme (`changements_contrat::MoisCorrige`). Un contrat ajoute apres la limite n'a
/// rien declare : il n'a rien a corriger.
fn mois_corriges(corrections: &[&Regularisation], ent: &ChampsEntreprise, orgs: &Organismes, bar_de: &mut dyn FnMut(Mois) -> R<std::sync::Arc<BaremeDuMois>>) -> R<Vec<crate::changements_contrat::MoisCorrige>> {
    let mut out = Vec::new();
    for r in corrections.iter().filter(|r| !r.ajoute()) {
        let bar = bar_de(r.mois)?;
        let bloc = |p: &Paie| -> R<Vec<(RubriqueDeLaNorme, String)>> {
            let mut f = Fichier::en_norme(crate::norme::de_la_mensuelle(r.mois)?);
            bloc_contrat(&mut f, p, ent, orgs, RangDuContrat::PREMIER, &CompagnieDuContrat::du_mois(&bar, places_par_contrat(&bar)?), FinDeclaree::Tue, &[], NatureDeLaDeclaration::Mensuelle, emplois_multiples(p, &[]))?;
            Ok(f.lignes.into_iter().filter(|(k, _)| k.du_meme_bloc(crate::changements_contrat::DEBUT_CONTRAT)).collect())
        };
        let periodes = |p: &Paie| -> R<crate::changements_contrat::PeriodesDuContrat> {
            match p.periodes.as_slice() {
                [] => Ok(vec![(r.mois.premier_jour(), bloc(p)?)]),
                coupee => coupee.iter().map(|q| Ok((q.engagement.periode_payee()?.debut(), bloc(q)?))).collect(),
            }
        };
        out.push(crate::changements_contrat::MoisCorrige { mois: r.mois, apres: bloc(&r.apres)?, declarees: periodes(&r.avant)?, corrigees: periodes(&r.apres)? });
    }
    out.sort_by_key(|m| m.mois);
    Ok(out)
}

/// LE BLOC 40 DECLARE du contrat de `p` (regle 4 : il se lit, il ne se recalcule pas), pour le bloc Changements contrat
/// de la mensuelle de `mois` : la DSN du mois le plus recent avant `mois` qui est partie pour son engagement, et la paie
/// de ce mois telle que la version sur laquelle elle est partie l'a ecrite (`engagement::etats::paie_declaree`) ; son
/// bloc 40 s'ecrit comme il s'est ecrit ce mois-la, de la fiche du salarie telle que ce calcul l'a lue. `etats` : les
/// engagements de `mois` ; `None` : rien de declare.
fn bloc_40_declare(ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, p: &Paie, mois: Mois, etats: &[engagement::etats::Etat], departs: &engagement::departs::Departs, orgs: &Organismes, exoneres: &engagement::taxe_apprentissage::MoisExoneresDeTaxe) -> R<Option<crate::changements_contrat::Declare>> {
    // Un contrat sans numero n'a rien declare : le numero est la cle de ce qui est parti.
    let Some(numero) = p.engagement.numero.clone() else { return Ok(None) };
    let cle = cle_salarie(p);
    let sienne = |e: &engagement::etats::Etat| {
        e.objet().carte().salarie.as_ref() == Some(&cle) && e.objet().carte().numero.as_ref() == Some(&numero)
    };
    let Some(v) = etats.iter().filter(|e| sienne(e)).find_map(engagement::etats::Etat::valide) else { return Ok(None) };
    let premier_mois = p.engagement.contrat().debut().mois_civil();
    let mut m = mois.precedent();
    while m >= premier_mois {
        // La compagnie telle qu'a la fin du mois declare (l'entreprise, ses etablissements) ; la fiche, celle que la paie declaree a lue.
        let ctx_m = Contexte::de(ctx.lu.clone(), ctx.aujourdhui, m.dernier_jour());
        if let Some(declaree) = engagement::etats::paie_declaree(&ctx_m, compagnie, v.objet(), departs, m)? {
            // Les autres contrats du salarie declares ce mois-la : le code emplois multiples (40.036) s'ecrit avec eux.
            let mut autres = Vec::new();
            for e in engagement::etats::tels_qu_ecrits(ctx, m, departs)? {
                let Some(w) = e.valide() else { continue };
                if w.objet().place == v.objet().place {
                    continue;
                }
                if let Some(q) = engagement::etats::paie_declaree(&ctx_m, compagnie, w.objet(), departs, m)? {
                    autres.push(q);
                }
            }
            let nic = bareme::etablissement_de(&ctx_m.entreprise, &declaree.salarie)?;
            let bar = bar_du(&ctx_m, orgs, &nic, m, exoneres)?;
            let mut ent = ctx_m.entreprise.clone();
            ent.licence_spectacle = ctx.licence(&m.premier_jour());
            let ent_e = bareme::fiche_de_l_etablissement(&ent, &nic)?;
            let mut f = Fichier::en_norme(crate::norme::de_la_mensuelle(m)?);
            let refs: Vec<&Paie> = autres.iter().collect();
            bloc_contrat(&mut f, &declaree, &ent_e, orgs, RangDuContrat::PREMIER, &CompagnieDuContrat::du_mois(&bar, places_par_contrat(&bar)?), FinDeclaree::Tue, &[], NatureDeLaDeclaration::Mensuelle, emplois_multiples(&declaree, &refs))?;
            let bloc: Vec<(RubriqueDeLaNorme, String)> =
                f.lignes.into_iter().filter(|(k, _)| k.du_meme_bloc(crate::changements_contrat::DEBUT_CONTRAT)).collect();
            return Ok(Some(crate::changements_contrat::Declare { mois: m, siret: droit::fiche::Siret::de(ctx_m.entreprise.siren.exigee(&ctx_m.entreprise, droit::fiche::CaseEntreprise::Siret)?, &nic), nic, bloc }));
        }
        m = m.precedent();
    }
    Ok(None)
}

/// Le bareme d'un mois pour l'etablissement, avec ses contributions. Une seule fiche : celle du contexte du mois
/// (`Contexte::du_mois`, lue au dernier jour), que le reste de la DSN de ce mois lit (bloc 11, son NIC, le bordereau) ;
/// la pile (son empilement, son etablissement) et la CASC la lisent toutes deux. Les taux dates se lisent au premier
/// du mois. `exoneres` : les mois sans taxe d'apprentissage, decides une fois par geste.
pub fn bar_du(ctx: &Contexte, orgs: &Organismes, nic: &Nic, m: Mois, exoneres: &engagement::taxe_apprentissage::MoisExoneresDeTaxe) -> R<BaremeDuMois> {
    let lue = ctx.entreprise_lue(&m.dernier_jour())?;
    let pile = bareme_du_nic(ctx, &lue, nic, m)?;
    let mut bar = BaremeDuMois::nouveau(pile, lue);
    bar.contributions_du_mois = contributions_dsn(ctx, orgs, m, &bar)?;
    bar.taxe_apprentissage_exoneree = exoneres.exoneree(m)?;
    Ok(bar)
}

fn ordre_salaries(paies: &[Paie]) -> Vec<IdSalarie> {
    let mut vus: Vec<IdSalarie> = Vec::new();
    for p in paies {
        let c = cle_salarie(p);
        if !vus.contains(&c) {
            vus.push(c);
        }
    }
    vus
}

/// CE QUE LA DSN EXIGE DES FICHES (`exige_par` de `champs-base.json`, la liste que « Pour demarrer » lit) : tout ce qui
/// manque, d'un coup, avant d'ecrire ; le numero d'adherent Conges Spectacles, seulement quand un contrat est declare a la
/// caisse (`caisse_conges`). La DSN mensuelle et l'amorcage (`amorcage::generer`) declarent le meme individu.
pub fn exiges<'a>(ent: &ChampsEntreprise, salaries: impl Iterator<Item = &'a droit::fiche::SalarieDuContrat>, caisse_conges: bool) -> R<()> {
    let mut vues: Vec<&droit::fiche::SalarieDuContrat> = Vec::new();
    for s in salaries {
        if !vues.iter().any(|v| v.id == s.id) {
            vues.push(s);
        }
    }
    let nomme = |s: &droit::fiche::SalarieDuContrat| match s.nomme() {
        Some(n) => n,
        None => s.id.to_string(),
    };
    let mut fiches = vec![(droit::cases_des_fiches::FicheAJuger::Entreprise(ent), droit::fiche::OuRemplir::Entreprise)];
    for s in &vues {
        fiches.push((droit::cases_des_fiches::FicheAJuger::Salarie(&s.champs), droit::fiche::OuRemplir::Salarie { cle: s.id.clone(), nom: nomme(s) }));
    }
    let sauf: Vec<droit::fiche::CaseDeFiche> = if caisse_conges { Vec::new() } else { vec![documents::conges_spectacles::CLE_ADHERENT.into()] };
    match droit::cases_des_fiches::refus_des_manques(droit::cases_des_fiches::ActeExigeant::Dsn, &fiches, &sauf)? {
        Some(m) => Err(m),
        None => Ok(()),
    }
}

/// La DSN mensuelle de `mois` : toutes les paies du mois de cet etablissement.
///
/// Ce que la norme et les depots de test nous ont appris. Les parametres sont `o.etablissement`, `arrets`,
/// `regs`, `o.mode`, `o.remplace`, `o.ordre`.
///
/// `paies` : toutes les paies du mois.
///
/// `etablissement` : le NIC de l'etablissement que CETTE declaration porte. Une compagnie qui en a
/// plusieurs depose une DSN par etablissement : le bloc 11, le lieu de
/// travail (40.019), le taux AT/MP et le versement mobilite sont les siens,
/// et `paies` ne contient que ses salaries -- un salarie d'un autre
/// etablissement est refuse. Le bloc 06 reste celui de l'entreprise (le
/// siege), et l'OETH ne part qu'avec le principal (D5212-8). Sans
/// `etablissement`, c'est le principal.
///
/// `arrets` : les arrets de travail (`signalement.Arret`) qui ont une periode
/// commune avec ce mois. La DSN mensuelle doit les REPORTER, meme quand un
/// signalement les a deja annonces : cahier technique 2026.1 §2.5.2, << il
/// est necessaire de reporter les informations d'un signalement dans la DSN
/// mensuelle consecutive [...] afin que l'evenement signale soit pris en
/// compte dans le traitement d'un evenement futur >>. Et bloc 60 : << en cas
/// de suspension supra-mensuelle, la suspension doit etre declaree dans
/// TOUTES les DSN mensuelles dont le mois principal declare presente une
/// periode commune avec la suspension >>. Un arret non reporte, c'est une
/// mensuelle qui contredit le signalement -- et c'est elle qui fait
/// l'historique de vie professionnelle du salarie.
///
/// `regularisations` : les corrections de mois DEPOSES dont l'echeance est
/// passee, a porter par CETTE declaration (chacune : mois d'origine, paie AVANT telle que deposee, paie
/// APRES corrigee). Cahier technique 2026.1 §2.2.2.5 : « une fois passee
/// la date d'exigibilite, les corrections doivent etre portees par une DSN
/// mensuelle ulterieure », par les memes blocs DATES DE LA PERIODE
/// D'ORIGINE, et « une unique modalite de regularisation » pour toute la
/// declaration. La modalite retenue est l'ANNULATION-REMPLACEMENT : pour
/// chaque correction, les blocs de la paie d'avant en negatif, puis ceux
/// de la paie d'apres en positif -- deux ecritures que n'importe qui peut
/// relire, la ou une difference ne se verifie qu'en refaisant le calcul.
/// Voir `bloc_regularisation` et `lignes_regularisees` ci-dessous.
///
/// Le prelevement d'une paie est celui qu'elle a ecrit a la validation (`Paie::pas`), celui du versement d'une
/// correction celui que l'engagement rend (`engagement::etats::prelevement_de_la_correction`) : la DSN n'en calcule
/// aucun. Seul le versement nul d'un mois sans paie porte le taux qui vaut pour le salarie, lu ici :
/// les taux recus de sa fiche (`pas::taux_dgfip`), tant que son taux est VALIDE ; faute d'un taux valide, la
/// grille de taux par defaut de l'article 204 H du CGI (`pas_du_versement`, ci-dessous).
///
/// Le mode `Test` met S10.G00.00.005 a '01' : controles executes et bilan rendu,
/// donnees transmises aux organismes pour analyse mais NON CONSERVEES. Un
/// fichier code '02' est traite comme reel, quoi qu'on en dise par ailleurs.
///
/// ANNULE ET REMPLACE. `type_declaration='03'` et un `ordre` superieur a
/// celui de la declaration remplacee. C'est TOUT ce qu'il faut : la
/// plate-forme retrouve la declaration a remplacer par son mois, sa fraction
/// et son SIREN.
///
/// LA RUBRIQUE S20.G00.05.006 EST INTERDITE ICI. C'est ecrit noir sur blanc
/// dans le « tableau des usages » du cahier technique 2026.1, p. 362-363 :
/// par colonne, pour cette rubrique, on lit « I C C C C I C », et la premiere
/// colonne est « 01 - DSN mensuelle ». I = interdite. Elle n'est
/// conditionnelle que pour les signalements (arret de travail, reprise, fin
/// de contrat, amorcage) et la DPAE.
/// Le cahier technique la decrit comme « l'identifiant de la derniere
/// declaration, relative au meme EVENEMENT, validee par le point de depot ».
/// « Evenement » est le vocabulaire des SIGNALEMENTS (fin de contrat, arret
/// de travail), pas celui d'une DSN mensuelle. Nous avons lu la definition
/// trop vite, rempli la rubrique, et depose en test. Reponse de la
/// plate-forme, deux anomalies bloquantes :
///
/// ```text
/// CST-04      Presence de la rubrique interdite S20.G00.05.006.
/// B1-208-08   'annule et remplace' ou 'annule' sans normale prealable.
/// ```
///
/// D'ou `remplace` : on peut le passer, mais uniquement pour un signalement,
/// et le moteur n'en emet pas encore. Il est donc REFUSE pour une mensuelle.
/// Le jour ou un signalement sera ecrit, cette porte est deja la -- et le
/// commentaire dit pourquoi elle etait fermee.
///
/// LE NUMERO D'ORDRE EST LE SEUL RATTACHEMENT -- etabli en
/// deposant en test, et lisible dans une troisieme anomalie :
///
/// ```text
/// B1-208-11   'annule et remplace' d'ordre 2026092 inferieur (ou egal)
///             au dernier ordre accepte 2026092.
/// ```
///
/// La plate-forme construit donc un rang « AAAAMM + ordre » a partir du MOIS
/// DE CONSTITUTION, et elle exige qu'un annule-et-remplace soit STRICTEMENT
/// superieur au dernier rang accepte pour cet etablissement. C'est ce rang,
/// et lui seul, qui designe la declaration remplacee : il n'y a rien d'autre
/// a fournir, et c'est pour ca que S20.G00.05.006 est interdite.
///
/// Consequence pratique : `ordre` ne se met pas a 2 par habitude. Il se
/// choisit au-dessus du dernier ordre ACCEPTE du mois civil en cours, qui se
/// lit sur le certificat de conformite du depot precedent (la releve des retours).
///
/// IL REMPLACE, IL N'AJOUTE PAS -- Y COMPRIS LES ORDRES DE TELEPAIEMENT.
/// Le cahier technique 2026.1, p. 15 : « lorsque la derniere DSN mensuelle transmise pour une date
/// d'exigibilite donnee est de type "Annule et remplace integral", elle doit
/// porter les elements de cotisations destines aux organismes de recouvrement,
/// MEME SI ces elements ont deja ete transmis dans une DSN mensuelle relative
/// a la meme date d'exigibilite. » C'est la DERNIERE qui vaut. Exiger qu'elle
/// re-porte ce qui a deja ete transmis n'aurait aucun sens si l'on
/// additionnait. Le mecanisme le confirme : le telepaiement s'execute a la
/// DATE D'EXIGIBILITE, pas au depot -- l'ordre precedent n'a jamais ete
/// execute, il est remplace en attente.
///
/// ET SON ECHEANCE N'EST PAS CELLE D'UNE DSN NORMALE -- cahier technique,
/// p. 13. Une DSN « normale » se depose jusqu'au jour de l'echeance (5 ou 15)
/// a midi ; un annule-et-remplace, lui, « au plus tard la veille a minuit ».
/// Au-dela, la rectification se porte dans les paies des mois suivants
/// (`moteur corriger`). Le moteur connait l'echeance de l'etablissement
/// (`Contexte::echeance_dsn` : le 5 a cinquante salaries, le 15 sinon --
/// critere infere, la norme ne le donne pas, fiche N7 § 1.4.2) et sa veille
/// (`routes::etapes::Moteur::limite`) : passe cette veille, il le dit
/// (`etapes::Moteur::hors_delai`), et la personne decide de l'envoyer. Ce n'est pas ici, dans
/// `generer`, qui ecrit ce qu'on lui donne, mais avant lui.
///
/// ET EN TEST, UN ANNULE-ET-REMPLACE SE PREPARE PAR UNE REPETITION. Le meme
/// jour, la premiere tentative avait rendu :
///
/// ```text
/// B1-208-08   'annule et remplace' ou 'annule' sans normale prealable.
/// ```
///
/// alors que la declaration d'aout existait bel et bien, deposee le 03/09 et
/// certifiee conforme. L'anomalie a disparu des qu'une declaration NORMALE a
/// ete deposee EN TEST juste avant. Le mode test a sa propre base : il ne
/// voit pas les declarations reelles. On teste donc un annule-et-remplace
/// comme on le deposera : la normale en test d'abord, puis l'annule-et-
/// remplace en test (la repetition). Il passe alors les memes controles
/// qu'en reel, rattachement compris : le test vaut le reel. Ce que le test ne controle pas, c'est
/// le montant.
pub fn fabriquer(
    ctx: &Contexte, compagnie: &VariablesDeLaCompagnie, paies: &[Paie], mois: Mois, regs: &[Regularisation], arrets: &[Arret], o: &Options, departs: &engagement::departs::Departs,
) -> R<Fabriquee> {
    let ctx = &ctx.du_mois(mois)?;
    let ent0 = &ctx.entreprise;
    // D'abord : une case qui ne se lit plus se dit ainsi, pas comme une case vide.
    ctx.exiger_lisible(
        droit::fiche::CeQueRegleUneCase::UnEcrit,
        paies.iter().chain(regs.iter().map(|r| &r.apres)).map(|p| p.engagement.contrat().debut()).min(),
        paies.iter().map(|p| &p.salarie.id).chain(regs.iter().map(|r| &r.apres.salarie.id)),
        paies.iter().chain(regs.iter().map(|r| &r.apres)).filter_map(|p| p.spectacle.as_ref()).map(|s| &s.cle),
    )?;
    let principal_nic = ent0.nic.exigee(&ent0, droit::fiche::CaseEntreprise::Siret)?;
    let nic = match &o.etablissement {
        Some(n) => n.clone(),
        None => principal_nic.clone(),
    };
    let principal = nic == *principal_nic;
    if !principal && ent0.etablissement(&nic).is_none() {
        return Err(refus!("Établissement {} inconnu de la fiche Employeur (connus : {}).", nic, ent0.nics()?.iter().map(Nic::to_string).collect::<Vec<_>>().join(", ")));
    }
    let mut egares = BTreeSet::new();
    for s in paies.iter().map(|p| &p.salarie).chain(regs.iter().map(|r| &r.apres.salarie)) {
        if bareme::etablissement_de(ent0, s)? != nic {
            egares.insert(s.id.to_string());
        }
    }
    if !egares.is_empty() {
        let n = egares.len();
        return Err(socle::echec::cle(socle::mots!(
            "DSN de l'établissement {} : {} n'y appartien{} pas (l'établissement de sa fiche). Une DSN par \
établissement, chacun avec ses salariés. Rien n'est écrit.",
            nic,
            egares.into_iter().collect::<Vec<_>>().join(", "),
            if n > 1 { "nent" } else { "t" }
        ), "etablissement"));
    }
    let caisse = paies.iter().map(Paie::declaree_a_la_caisse_des_conges).collect::<socle::echec::R<Vec<bool>>>()?.contains(&true);
    exiges(ent0, paies.iter().map(|p| &p.salarie).chain(regs.iter().map(|r| &r.apres.salarie)), caisse)?;
    // Les etablissements, celui de cette DSN d'abord : un contrat declare ailleurs a change d'etablissement (bloc 41).
    let nics_courant_d_abord: Vec<Nic> = std::iter::once(nic.clone()).chain(ent0.nics()?.into_iter().filter(|n| *n != nic)).collect();
    // Ce qui est parti, et les engagements du mois : le bloc 40 declare de chaque contrat se lit dans sa version (`bloc_40_declare`).
    let etats_du_mois = engagement::etats::tels_qu_ecrits(ctx, mois, departs)?;
    let orgs = mur::organismes(ctx)?;
    let debut_mois = mois.premier_jour();
    // La version de la norme suit le mois principal declare (`droit::norme_dsn`) ; un
    // mois que la donnee ne couvre pas refuse ici, avant tout calcul. Un annule-et-remplace prend celle de son mois.
    let norme = crate::norme::de_la_mensuelle(mois)?;
    let fin_m = mois.dernier_jour();
    let periode_du_mois = Periode::du_mois(mois);
    let mut bars: HashMap<Mois, std::sync::Arc<BaremeDuMois>> = HashMap::new();
    let exoneres = engagement::taxe_apprentissage::MoisExoneresDeTaxe::nouveau(ctx);
    let mut bar_de = |m: Mois| -> R<std::sync::Arc<BaremeDuMois>> {
        if let Some(b) = bars.get(&m) {
            return Ok(b.clone());
        }
        let b = std::sync::Arc::new(bar_du(ctx, &orgs, &nic, m, &exoneres)?);
        bars.insert(m, b.clone());
        Ok(b)
    };
    let bar = bar_de(mois)?;
    let mut ent = ent0.clone();
    ent.licence_spectacle = ctx.licence(&debut_mois);
    let ent_e = bareme::fiche_de_l_etablissement(&ent, &nic)?;

    let mut arrets_du_mois = Vec::new();
    for a in arrets {
        if a.a_reporter(mois, departs)? {
            arrets_du_mois.push(a);
        }
    }
    // Un arret d'un mois anterieur se reporte sous son contrat, que la DSN declare ce mois-ci ou corrige (sa
    // regularisation) ; un arret du mois sans son contrat n'aurait pas de place.
    let mut orphelins: Vec<&&Arret> = Vec::new();
    for a in &arrets_du_mois {
        let mut porte = false;
        for p in paies.iter().chain(regs.iter().map(|r| &r.apres)) {
            porte |= a.du_contrat(p)?;
        }
        if !porte {
            orphelins.push(a);
        }
    }
    if !orphelins.is_empty() {
        let liste_o: Vec<String> = orphelins
            .iter()
            .map(|a| {
                let s = &a.saisi;
                let fin = match s.reprise {
                    Some(r) => r,
                    None => s.fin_previsionnelle,
                };
                let numero = engagement::numeros::numero_dit(s.contrat_numero.as_ref(), "", "", "sans numéro");
                format!("{} contrat {} ({} -> {})", s.salarie, numero, s.dernier_jour_travaille.iso(), fin.iso())
            })
            .collect();
        return Err(refus!(
            "Arrêt de travail à reporter dans la DSN de {}, mais son contrat n'est pas déclaré ce mois-ci : {}. Le \
bloc « Arrêt de travail - S21.G00.60 » se déclare SOUS le contrat suspendu. Reprendre le contrat dans la saisie du \
mois (il y figure sans cachet), ou corriger les dates de l'arrêt. Rien n'est écrit.",
            mois,
            liste_o.join(", ")
        ));
    }
    let mut manquants: Vec<String> = Vec::new();
    for p in paies {
        if p.remuneration.iter().any(|l| l.arret_de_travail) && arrets_du_contrat(&arrets_du_mois, p)?.is_empty() {
            manquants.push(format!("{} contrat {}", cle_salarie(p), p.engagement.numero_declare()?));
        }
    }
    if !manquants.is_empty() {
        return Err(refus!(
            "Absence pour arrêt de travail dans la paie de {}, mais aucun arrêt saisi en face : {}. La ligne retire \
le salaire des heures non travaillées ; c'est le bloc « Arrêt de travail - S21.G00.60 » qui ouvre les indemnités \
journalières, et il se construit depuis l'arrêt, pas depuis la ligne. Saisir l'arrêt dans les imprévus du salarié, ou \
retirer la ligne. Rien n'est écrit.",
            mois,
            manquants.join(", ")
        ));
    }
    // LA SUSPENSION D'UN CONTRAT QUE CE MOIS NE DECLARE PAS : le bloc 65 se declare SOUS le contrat suspendu,
    // dans chaque DSN dont le mois croise la suspension (bloc S21.G00.65, cahier technique DSN 2026.1, p. 281,
    // `atelier/reference/norme-dsn/texte/bloc-S21.G00.65.txt`) ; il se tire du magasin des imprevus pour le contrat de
    // chaque paie (`imprevus::suspensions_du_mois`). Une suspension de cet etablissement dont le contrat manque ne serait
    // declaree nulle part : refus, comme pour l'arret.
    let mut suspendus_absents = Vec::new();
    for imp in engagement::imprevus::du_mois(&ctx.racine, mois, Some(engagement::imprevus::GenreDImprevu::Suspension))? {
        let fiche = engagement::imprevus::fiche_du_salarie(ctx, &imp)?;
        if bareme::etablissement_de(ent0, &fiche)? != nic {
            continue;
        }
        let mut declare = false;
        for p in paies {
            if engagement::imprevus::du_contrat(&imp, &cle_salarie(p), p.engagement.numero.as_ref(), &p.engagement.contrat().debut())? {
                declare = true;
            }
        }
        if let (false, engagement::imprevus::Imprevu::Suspension(s)) = (declare, &imp) {
            suspendus_absents.push(format!(
                "{} contrat{} (suspension {} du {} au {})",
                s.salarie,
                s.contrat_numero.iter().map(|n| format!(" {}", n)).collect::<String>(),
                s.motif,
                s.debut.iso(),
                s.fin.iso()
            ));
        }
    }
    // LA SUSPENSION REPORTEE (`suspensions_reportees`) se declare sous son contrat, que la DSN le declare ce mois-ci ou le
    // corrige, comme l'arret reporte ; sans lui, le meme refus.
    let mut reportees = Vec::new();
    for s in suspensions_reportees(ctx, mois, departs)? {
        let fiche = engagement::imprevus::fiche_du_salarie(ctx, &s)?;
        if bareme::etablissement_de(ent0, &fiche)? != nic {
            continue;
        }
        let mut porte = false;
        for p in paies.iter().chain(regs.iter().map(|r| &r.apres)) {
            porte |= engagement::imprevus::du_contrat(&s, &cle_salarie(p), p.engagement.numero.as_ref(), &p.engagement.contrat().debut())?;
        }
        if !porte {
            suspendus_absents.push(format!(
                "{} contrat{} (suspension {} du {} au {})",
                s.salarie,
                s.contrat_numero.iter().map(|n| format!(" {}", n)).collect::<String>(),
                s.motif,
                s.debut.iso(),
                s.fin.iso()
            ));
        }
        reportees.push(s);
    }
    if !suspendus_absents.is_empty() {
        return Err(refus!(
            "Une absence se déclare dans la DSN de {}, mais son contrat n'y est pas : {}. Reprenez le contrat dans la saisie \
du mois, ou corrigez les dates de l'absence. Rien n'est écrit.",
            mois,
            suspendus_absents.join(", ")
        ));
    }
    let sans_individu = paies.is_empty() && regs.is_empty();
    let constitution = match o.date_constitution {
        Some(d) => d,
        // La date de constitution (S20.G00.05.007) est le JOUR OU LE FICHIER SE FABRIQUE, comme celle des
        // signalements et de la FCTU : une DSN produite le 07/10 est « constituee le 07/10 ».
        None => aujourdhui()?,
    };
    let type_declaration = match (sans_individu, o.type_declaration) {
        (true, TypeDeLaDeclaration::Normale) => TypeDeLaDeclaration::NormaleSansIndividu,
        (true, TypeDeLaDeclaration::AnnuleEtRemplace) => TypeDeLaDeclaration::AnnuleEtRemplaceSansIndividu,
        (_, t) => t,
    };
    if o.remplace.is_some() {
        return Err(socle::refus!("Une DSN mensuelle ne dit pas quelle déclaration elle remplace (S20.G00.05.006) : elle se remplace par son type et \
son numéro d'ordre.").selon(&droit::avis::textes()?.declaration_remplacee));
    }
    if type_declaration.remplace() && o.ordre <= NumeroDOrdre::PREMIER {
        return Err(refus!(
            "Un annule et remplace doit porter un numéro d'ordre STRICTEMENT supérieur au dernier ordre accepté du \
mois civil en cours (reçu ordre={}). La plate-forme rend B1-208-11 sinon ; le dernier ordre accepté se lit sur le \
certificat de conformité du dépôt précédent.",
            o.ordre
        ));
    }

    let mut pas_par_salarie: HashMap<IdSalarie, Option<TauxRecu>> = HashMap::new();
    // Le taux qui vaut pour le salarie, lu pour le versement nul d'un mois sans paie (`bloc_versement`) : un mois qui
    // verse un rappel de salaire porte son prelevement (`Paie::pas`).
    for cle in paies.iter().filter(|p| p.sans_paie()).map(cle_salarie) {
        if !pas_par_salarie.contains_key(&cle) {
            let t = pas::taux_dgfip(ctx, &cle, None, Some(mois))?;
            pas_par_salarie.insert(cle, t);
        }
    }
    let urssaf = droit::urssaf::identifiant(&ent, &ent_e)?;
    let mut f = Fichier::en_norme(norme).d_un_etablissement(urssaf.clone());

    f.add(droit::rubrique!("S10.G00.00.001"), LOGICIEL);
    f.add(droit::rubrique!("S10.G00.00.002"), LOGICIEL);
    f.add(droit::rubrique!("S10.G00.00.003"), VERSION);
    f.add(droit::rubrique!("S10.G00.00.005"), o.mode.code_de_la_norme());
    f.ecrire_la_version()?;
    f.add(droit::rubrique!("S10.G00.00.007"), "01");
    f.add(droit::rubrique!("S10.G00.00.008"), if sans_individu { "02" } else { "01" });
    f.add_case(droit::rubrique!("S10.G00.01.001"), &ent.siren, &ent, droit::fiche::CaseEntreprise::Siret)?;
    f.add_case(droit::rubrique!("S10.G00.01.002"), &ent.nic, &ent, droit::fiche::CaseEntreprise::Siret)?;
    f.add_case(droit::rubrique!("S10.G00.01.003"), &ent.raison_sociale, &ent, droit::fiche::CaseEntreprise::RaisonSociale)?;
    f.add_case(droit::rubrique!("S10.G00.01.004"), &ent.adresse, &ent, droit::fiche::CaseEntreprise::Adresse)?;
    f.add_case(droit::rubrique!("S10.G00.01.005"), &ent.code_postal, &ent, droit::fiche::CaseEntreprise::CodePostal)?;
    f.add_case(droit::rubrique!("S10.G00.01.006"), &ent.commune, &ent, droit::fiche::CaseEntreprise::Commune)?;
    f.add_complement(droit::rubrique!("S10.G00.01.009"), &ent.complement_adresse);
    contact_emetteur(&mut f, &ent)?;

    f.ecrire_code(NatureDeLaDeclaration::Mensuelle)?;
    f.ecrire_code(type_declaration)?;
    f.add(droit::rubrique!("S20.G00.05.003"), o.fraction);
    f.add(droit::rubrique!("S20.G00.05.004"), o.ordre);
    f.add(droit::rubrique!("S20.G00.05.005"), debut_mois.jjmmaaaa());
    f.add(droit::rubrique!("S20.G00.05.007"), constitution.jjmmaaaa());
    f.add(droit::rubrique!("S20.G00.05.008"), "01");
    f.add(droit::rubrique!("S20.G00.05.010"), "01");
    crate::dsn::contact_chez_le_declare(&mut f, &ent)?;
    contact_sante_travail(&mut f, &ent_e)?;
    if sans_individu {
        for code in orgs.absence_de_rattachement() {
            f.add(droit::rubrique!("S20.G00.08.001"), code.as_str());
        }
    }

    f.add_case(droit::rubrique!("S21.G00.06.001"), &ent.siren, &ent, droit::fiche::CaseEntreprise::Siret)?;
    f.add_case(droit::rubrique!("S21.G00.06.002"), &ent.nic, &ent, droit::fiche::CaseEntreprise::Siret)?;
    // Le code APEN (06.003) et le code APET (11.002) : obligatoires en P26V01, retires de la norme P27V01 (cahier
    // 2027.1.1, p. 142 et 145 ; usages p. 371 ). Le tableau des usages de la version du fichier en decide.
    if usage_admet(&f, droit::rubrique!("S21.G00.06.003"), NatureDeLaDeclaration::Mensuelle)? {
        f.add_case(droit::rubrique!("S21.G00.06.003"), &ent.naf, &ent, droit::fiche::CaseEntreprise::Naf)?;
    }
    f.add_case(droit::rubrique!("S21.G00.06.004"), &ent.adresse, &ent, droit::fiche::CaseEntreprise::Adresse)?;
    f.add_case(droit::rubrique!("S21.G00.06.005"), &ent.code_postal, &ent, droit::fiche::CaseEntreprise::CodePostal)?;
    f.add_case(droit::rubrique!("S21.G00.06.006"), &ent.commune, &ent, droit::fiche::CaseEntreprise::Commune)?;
    f.add_complement(droit::rubrique!("S21.G00.06.007"), &ent.complement_adresse);
    let doeth = if principal { crate::oeth::declaration(ctx, mois)? } else { None };
    // La contribution supplementaire a l'apprentissage, sur l'etablissement principal seul (fiches 2588 et 2963 :
    // « sur un seul établissement »).
    let csa = if principal { crate::csa::declaration(ctx, compagnie, mois, departs)? } else { None };
    if let Some(d) = &doeth {
        if let Some(a) = d.accord.as_deref().filter(|a| !a.is_empty()) {
            f.add(droit::rubrique!("S21.G00.13.001"), a);
            f.add(droit::rubrique!("S21.G00.13.004"), d.millesime);
        }
        for (type_boeth, nombre) in &d.externes {
            f.add(droit::rubrique!("S21.G00.13.002"), type_boeth);
            f.add(droit::rubrique!("S21.G00.13.003"), norme::quantite(*nombre));
            f.add(droit::rubrique!("S21.G00.13.004"), d.millesime);
        }
    }
    for (rubrique, case, cle) in [
        (droit::rubrique!("S21.G00.11.001"), &ent_e.nic.en_texte(), droit::fiche::CaseEntreprise::Siret),
        (droit::rubrique!("S21.G00.11.002"), &ent_e.naf.en_texte(), droit::fiche::CaseEntreprise::Naf),
        (droit::rubrique!("S21.G00.11.003"), &ent_e.adresse.en_texte(), droit::fiche::CaseEntreprise::Adresse),
        (droit::rubrique!("S21.G00.11.004"), &ent_e.code_postal.en_texte(), droit::fiche::CaseEntreprise::CodePostal),
        (droit::rubrique!("S21.G00.11.005"), &ent_e.commune.en_texte(), droit::fiche::CaseEntreprise::Commune),
        (droit::rubrique!("S21.G00.11.022"), &ent_e.idcc.en_texte(), droit::fiche::CaseEntreprise::Idcc),
    ] {
        if rubrique == droit::rubrique!("S21.G00.11.002") && !usage_admet(&f, droit::rubrique!("S21.G00.11.002"), NatureDeLaDeclaration::Mensuelle)? {
            continue;
        }
        f.add_case(rubrique, case, &ent_e, cle)?;
        if rubrique == droit::rubrique!("S21.G00.11.005") {
            f.add_complement(droit::rubrique!("S21.G00.11.006"), &ent_e.complement_adresse);
        }
    }
    if let Some(spst) = spst_ecrit(&f, &ent_e)? {
        f.add(droit::rubrique!("S21.G00.11.025"), spst);
    }
    let du_mois = Periode::du_mois(mois);
    let mut couvertes: HashSet<ReferenceDAdhesion> = HashSet::new();
    // Les adhesions qu'au moins une affiliation du fichier reference : celles des salaries affilies ce mois-la
    // (`rattachements`), pas toutes celles de leur nature (CCH-13 et CCH-14 de 15.004, p. 151).
    for p in paies {
        let refs = affiliations(&orgs, &*p.engagement.nat()?, &bar.contributions_du_mois, &p.engagement.periode_payee()?)?;
        couvertes.extend(rattachements(p, &orgs, &bar.entreprise.fiche, refs)?.into_iter().map(|a| a.reference));
    }
    for r in regs {
        let b = bar_de(r.mois)?;
        let refs = affiliations(&orgs, &*r.apres.engagement.nat()?, &b.contributions_du_mois, &r.apres.engagement.periode_payee()?)?;
        couvertes.extend(rattachements(&r.apres, &orgs, &b.entreprise.fiche, refs)?.into_iter().map(|a| a.reference));
    }
    for a in &orgs.adhesions_prevoyance {
        let reference = a.reference.clone();
        if !couvertes.contains(&reference) && !orgs.adhesion_en_vigueur(&reference, &du_mois) {
            continue;
        }
        f.add(droit::rubrique!("S21.G00.15.001"), &a.libelle);
        f.add(droit::rubrique!("S21.G00.15.002"), &a.delegataire);
        f.add(droit::rubrique!("S21.G00.15.004"), if sans_individu || !couvertes.contains(&reference) { "02" } else { "01" });
        f.add(droit::rubrique!("S21.G00.15.005"), &a.reference);
    }

    let solde_ta = solde_taxe_apprentissage(ctx, compagnie, mois, &orgs, &bar, &nic, departs)?;
    if let Some(s) = &solde_ta {
        f.add(droit::rubrique!("S21.G00.82.001"), norme::montant(s.montant));
        f.ecrire_code(droit::cotisation_etablissement::CotisationDEtablissement::SoldeTaxeDApprentissage)?;
        f.add(droit::rubrique!("S21.G00.82.003"), format!("0101{}", s.annee));
        f.add(droit::rubrique!("S21.G00.82.004"), format!("3112{}", s.annee));
        f.add(droit::rubrique!("S21.G00.82.005"), &urssaf);
    }
    // L'EXONERATION D'UN EMPLOYEUR D'APPRENTI : le code 074, d'un montant nul, pour le mois, a l'Urssaf (guide Urssaf du
    // 12/03/2026, l. 1679-1735, le tableau du bloc 82).
    if bar.taxe_apprentissage_exoneree {
        f.add(droit::rubrique!("S21.G00.82.001"), norme::montant(Montant::ZERO));
        f.ecrire_code(droit::cotisation_etablissement::CotisationDEtablissement::ExonerationTaxeDApprentissage)?;
        f.add(droit::rubrique!("S21.G00.82.003"), mois.premier_jour().jjmmaaaa());
        f.add(droit::rubrique!("S21.G00.82.004"), mois.dernier_jour().jjmmaaaa());
        f.add(droit::rubrique!("S21.G00.82.005"), &urssaf);
    }
    let versements = orgs.versements();
    if let Some(d) = &doeth {
        for (code, montant) in d.blocs_82() {
            f.add(droit::rubrique!("S21.G00.82.001"), norme::montant(montant));
            f.ecrire_code(code)?;
            f.add(droit::rubrique!("S21.G00.82.003"), format!("0101{}", d.millesime));
            f.add(droit::rubrique!("S21.G00.82.004"), format!("3112{}", d.millesime));
            f.add(droit::rubrique!("S21.G00.82.005"), &urssaf);
        }
    }
    if let Some(c) = &csa {
        let (code, montant) = c.bloc_82();
        f.add(droit::rubrique!("S21.G00.82.001"), norme::montant(montant));
        f.ecrire_code(code)?;
        f.add(droit::rubrique!("S21.G00.82.003"), format!("0101{}", c.millesime));
        f.add(droit::rubrique!("S21.G00.82.004"), format!("3112{}", c.millesime));
        f.add(droit::rubrique!("S21.G00.82.005"), &urssaf);
    }

    let mut totaux = Vec::new();
    // Les totaux et le bordereau cumulent ce que le nominatif declare : les periodes elementaires d'un mois decoupe.
    let refs: Vec<&Paie> = paies.iter().flat_map(|p| p.elementaires()).collect();
    cumuler_totaux(&mut totaux, &refs, &bar)?;
    let mut origines: Vec<Mois> = Vec::new();
    let mut par_origine: HashMap<Mois, Vec<(CleDeTotalisation, Montant)>> = HashMap::new();
    for r in regs {
        // La paie corrigee sous son mois ; les rappels de salaire qu'elle verse (`bloc_regularisation`) sous le mois que
        // chacun corrige, a son bareme ; ce qui a ete declare, part par part, sous le mois de chacune (`PartDeclaree`) :
        // le nominatif annule et redeclare chaque bloc a ses dates, l'agrege porte la meme difference mois par mois.
        let bar_o = bar_de(r.mois)?;
        if !origines.contains(&r.mois) {
            origines.push(r.mois);
        }
        cumuler_totaux(par_origine.entry(r.mois).or_default(), &r.apres.elementaires(), &bar_o)?;
        for x in &r.apres.rappels {
            let bar_x = bar_de(x.mois_rappele)?;
            if !origines.contains(&x.mois_rappele) {
                origines.push(x.mois_rappele);
            }
            cumuler_totaux(par_origine.entry(x.mois_rappele).or_default(), &[&x.en_paie(&r.apres)], &bar_x)?;
        }
        for part in PartDeclaree::de(r)? {
            let bar_p = bar_de(part.mois)?;
            if !origines.contains(&part.mois) {
                origines.push(part.mois);
            }
            cumuler_le_declare(par_origine.entry(part.mois).or_default(), r, &part, &bar_p, &orgs, Signe::Moins)?;
        }
    }
    // LES RAPPELS DE SALAIRE VERSES CE MOIS se declarent en correction du mois qu'ils corrigent : leur difference
    // (`RappelCotise::en_paie`), sans rien de declare (`lignes_regularisees`).
    let rappels: Vec<(Mois, Paie)> = paies.iter().flat_map(|p| p.rappels.iter().map(move |r| (r.mois_rappele, r.en_paie(p)))).collect();
    for (m, q) in &rappels {
        let bar_o = bar_de(*m)?;
        if !origines.contains(m) {
            origines.push(*m);
        }
        cumuler_totaux(par_origine.entry(*m).or_default(), &[q], &bar_o)?;
    }
    let rappels_de = |m: Mois| -> Vec<&Paie> { rappels.iter().filter(|(r, _)| *r == m).map(|(_, q)| q).collect() };
    let mut totaux_avec_regs = totaux.clone();
    for m in &origines {
        for (k, v) in &par_origine[m] {
            ajouter(&mut totaux_avec_regs, *k, *v);
        }
    }

    let echeance_dsn = ctx.echeance_dsn()?;
    // Les deux versements dont la DSN ecrit la date : France Travail, a l'echeance de la DSN ; Audiens Sante Prevoyance, au
    // jour qu'Audiens dit (`Versement::jour_de_paiement`).
    let versements_dits = &orgs.base.versements;
    let echeances: HashMap<OrganismeDeLaDsn, Jour> = std::iter::once((versements_dits.france_travail.organisme.clone(), echeance_mois_suivant(mois, echeance_dsn)))
        .chain(versements_dits.prevoyance.jour_de_paiement.map(|j| (versements_dits.prevoyance.organisme.clone(), echeance_mois_suivant(mois, j.a_ecrire()))))
        .collect();
    let lignes_23 = lignes_bordereau(&refs, &orgs, ent0, &nic, &bar, solde_ta.as_ref(), doeth.as_ref(), csa.as_ref(), mois, &Seuils::du_mois(ctx, mois)?)?;
    let mut lignes_o = Vec::new();
    let mut montants_o = Vec::new();
    for &m in &origines {
        // Le bareme du mois d'origine pour CET etablissement, comme celui du bordereau courant (`bar`) : point 25.
        let bar_o = bar_de(m)?;
        let l = lignes_regularisees(&orgs, ent0, regs, &rappels_de(m), m, &bar_o, &Seuils::du_mois(ctx, m)?)?;
        montants_o.push((m, bordereau::montant(&l, &m.premier_jour())?));
        lignes_o.push((m, l));
    }
    // LE TROP-VERSE A L'URSSAF (les bordereaux negatifs des mois corriges) se reprend sur le versement du mois, dans la
    // limite de son bordereau ; le reste demeure a l'Urssaf (`bordereau::reprise_urssaf`, guide Urssaf § 6.4).
    let credit = -montants_o.iter().filter(|(_, m)| *m < Montant::ZERO).fold(Montant::ZERO, |s, (_, m)| s + *m);
    let mt_urssaf = bordereau::montant(&lignes_23, &debut_mois)?;
    let (verse_urssaf, deduit_urssaf) = bordereau::reprise_urssaf(mt_urssaf, credit);
    let banque = banque_du_prelevement(&ent)?;
    // Le versement DGFiP s'ecrit ici, en tete des blocs 20, quand les individus ont dit ce qu'ils retiennent.
    let place_dgfip = f.lignes.len();
    // Les ordres de paiement, dans l'ordre du fichier ; ceux des organismes complementaires a leur place, ecrits apres
    // les individus.
    let mut ordres: Vec<Option<OrdreDePaiement>> = Vec::new();
    let mut places_ordres_oc: Vec<(IdentifiantDOrganisme, usize)> = Vec::new();
    // Un organisme complementaire : celui d'une adhesion prevoyance (S21.G00.15.002 = S21.G00.20.001).
    let organismes_complementaires: HashSet<IdentifiantDOrganisme> =
        orgs.adhesions_prevoyance.iter().map(|a| a.delegataire.clone()).collect();
    let mut places_oc: Vec<(usize, &Versement)> = Vec::new();
    for v in versements {
        if sans_individu && !orgs.est_urssaf(v) {
            continue;
        }
        let siret = v.organisme.dans_la_dsn(&urssaf).clone();
        if organismes_complementaires.contains(&siret) {
            // Le versement d'un organisme complementaire s'ecrit ici, ses composants lus dans les individus ecrits.
            places_oc.push((f.lignes.len(), v));
            places_ordres_oc.push((siret.clone(), ordres.len()));
            ordres.push(None);
            continue;
        }
        let (montant, destinataire, reste, deduit) = if orgs.est_urssaf(v) {
            (verse_urssaf.montant, Destinataire::Urssaf, credit.max(Montant::ZERO) - deduit_urssaf, deduit_urssaf)
        } else {
            let m = montant_versement(&orgs, v, &totaux_avec_regs);
            if m.est_nul() {
                continue;
            }
            // Une correction a la baisse peut faire la somme negative : le versement est alors a zero, le credit reste
            // declare dans les cotisations individuelles (`bordereau::a_verser`).
            let a = bordereau::a_verser(m);
            (a.montant, Destinataire::Autre, a.credit, Montant::ZERO)
        };
        ordres.push(Some(OrdreDePaiement {
            organisme: siret.clone(),
            reference: reference_versement(v, &ent)?,
            montant,
            periode: periode_du_mois,
            date_paiement: echeances.get(&v.organisme).copied(),
            destinataire,
            credit: bordereau::credit(destinataire, reste, deduit)?,
        }));
        f.add(droit::rubrique!("S21.G00.20.001"), &siret);
        if let Some(r) = reference_versement(v, &ent)? {
            f.add(droit::rubrique!("S21.G00.20.002"), r);
        }
        f.add_case(droit::rubrique!("S21.G00.20.003"), &banque.bic, &droit::fiche::LaBanque, droit::fiche::CaseBanque::Bic)?;
        f.add_case(droit::rubrique!("S21.G00.20.004"), &banque.iban, &droit::fiche::LaBanque, droit::fiche::CaseBanque::Iban)?;
        f.add(droit::rubrique!("S21.G00.20.005"), norme::montant(montant));
        f.add(droit::rubrique!("S21.G00.20.006"), debut_mois.jjmmaaaa());
        f.add(droit::rubrique!("S21.G00.20.007"), fin_m.jjmmaaaa());
        f.add(droit::rubrique!("S21.G00.20.010"), "05");
        if let Some(j) = echeances.get(&v.organisme) {
            f.add(droit::rubrique!("S21.G00.20.011"), j.jjmmaaaa());
        }
    }
    for (mois_o, mt_o) in &montants_o {
        if *mt_o < Montant::ZERO {
            continue;
        }
        let d_o = mois_o.premier_jour();
        ordres.push(Some(OrdreDePaiement {
            organisme: urssaf.clone(),
            reference: None,
            montant: *mt_o,
            periode: Periode::du_mois(*mois_o),
            date_paiement: echeances.get(&OrganismeDeLaDsn::Urssaf).copied(),
            destinataire: Destinataire::Urssaf,
            credit: None,
        }));
        f.add(droit::rubrique!("S21.G00.20.001"), &urssaf);
        f.add_case(droit::rubrique!("S21.G00.20.003"), &banque.bic, &droit::fiche::LaBanque, droit::fiche::CaseBanque::Bic)?;
        f.add_case(droit::rubrique!("S21.G00.20.004"), &banque.iban, &droit::fiche::LaBanque, droit::fiche::CaseBanque::Iban)?;
        f.add(droit::rubrique!("S21.G00.20.005"), norme::montant(*mt_o));
        f.add(droit::rubrique!("S21.G00.20.006"), d_o.jjmmaaaa());
        f.add(droit::rubrique!("S21.G00.20.007"), d_o.mois_civil().dernier_jour().jjmmaaaa());
        f.add(droit::rubrique!("S21.G00.20.010"), "05");
        if let Some(j) = echeances.get(&OrganismeDeLaDsn::Urssaf) {
            f.add(droit::rubrique!("S21.G00.20.011"), j.jjmmaaaa());
        }
    }

    f.add(droit::rubrique!("S21.G00.22.001"), &urssaf);
    f.add(droit::rubrique!("S21.G00.22.003"), debut_mois.jjmmaaaa());
    f.add(droit::rubrique!("S21.G00.22.004"), fin_m.jjmmaaaa());
    f.add(droit::rubrique!("S21.G00.22.005"), norme::montant(mt_urssaf));
    ecrire_lignes_23(&mut f, &lignes_23)?;
    let mut bordereaux = vec![BordereauEcrit { periode: periode_du_mois, total: mt_urssaf, lignes: lignes_23.clone() }];
    for ((mois_o, lignes), (_, montant)) in lignes_o.iter().zip(&montants_o) {
        let d_o = mois_o.premier_jour();
        f.add(droit::rubrique!("S21.G00.22.001"), &urssaf);
        f.add(droit::rubrique!("S21.G00.22.003"), d_o.jjmmaaaa());
        f.add(droit::rubrique!("S21.G00.22.004"), d_o.mois_civil().dernier_jour().jjmmaaaa());
        f.add(droit::rubrique!("S21.G00.22.005"), norme::montant(*montant));
        ecrire_lignes_23(&mut f, lignes)?;
        bordereaux.push(BordereauEcrit { periode: Periode::du_mois(*mois_o), total: *montant, lignes: lignes.clone() });
    }
    // L'assujettissement fiscal : une fois l'an, dans la DSN de decembre, apres les bordereaux et avant les
    // individus (arborescence de la norme, p. 118, `chapitre-8-arborescences.txt` : 20, 55, 22, 23, 44, 30) ;
    // `assujettissement.rs` dit d'ou vient chaque code.
    for b in crate::assujettissement::blocs(ctx, compagnie, ent0, &ent_e, &orgs, &bar, &nic, mois, paies, departs)? {
        f.add(droit::rubrique!("S21.G00.44.001"), b.code);
        if let Some(m) = b.montant {
            f.add(droit::rubrique!("S21.G00.44.002"), norme::montant(m));
        }
        f.add(droit::rubrique!("S21.G00.44.003"), mois.annee());
        if let Some(m) = &b.motif {
            f.add(droit::rubrique!("S21.G00.44.004"), m);
        }
    }

    let mut ordre = ordre_salaries(paies);
    for r in regs {
        let c = cle_salarie(&r.apres);
        if !ordre.contains(&c) {
            ordre.push(c);
        }
    }
    // LES CONTRATS DE CHAQUE PERIODE DE PAIE, pour les emplois multiples (`40.036`) : ceux de la declaration et ceux de
    // ses engagements valides (`contrats_du_mois`) ; pour un contrat regularise, ceux de son mois d'origine.
    let du_mois = contrats_du_mois(ctx, compagnie, mois, departs)?;
    let periode: Vec<&Paie> = paies.iter().chain(du_mois.iter()).collect();
    let mut des_mois_regularises: HashMap<Mois, Vec<Paie>> = HashMap::new();
    for r in regs {
        if !des_mois_regularises.contains_key(&r.mois) {
            des_mois_regularises.insert(r.mois, contrats_du_mois(ctx, compagnie, r.mois, departs)?);
        }
    }
    let mut declarations = crate::changements_individu::Declarations::avant(ctx, compagnie, mois, departs)?;
    for cle in &ordre {
        let lot: Vec<&Paie> = paies.iter().filter(|p| &cle_salarie(p) == cle).collect();
        let corrections: Vec<&Regularisation> = regs.iter().filter(|r| &cle_salarie(&r.apres) == cle).collect();
        let fiche = match lot.first() {
            Some(p) => &p.salarie,
            None => &corrections[0].apres.salarie,
        };
        // LES IDENTIFIANTS DU MOIS DECLARE : NIR, nom, prenoms et date de naissance tels qu'au dernier jour du
        // mois, pour qu'un changement date apres lui n'entre pas dans sa DSN (`changements_individu::identite_du_mois`).
        let brute = ctx.salarie_brut(&fiche.id);
        let ident = crate::changements_individu::identite_du_mois(fiche, brute, &fin_m)?;
        let mut formation = None;
        for e in lot.iter().map(|p| &p.engagement).chain(corrections.iter().map(|r| &r.apres.engagement)) {
            formation = formation.or(e.formation_en_cours()?);
        }
        bloc_individu(&mut f, NatureDeLaDeclaration::Mensuelle, &ident, true, formation)?;
        // L'identite DECLAREE, relue dans la derniere paie declaree qui le porte : son NTT, s'il etait declare sans NIR
        // (`ntt::poser_ntt`).
        let declaree = declarations.derniere(&ident, brute)?;
        crate::ntt::poser_ntt(&mut f, &ent_e, &ident, declaree.as_ref())?;
        // LE BLOC 31 : ce qui differe de l'identite declaree, a l'ancienne valeur, date par l'historique de la fiche ; un
        // changement que la fiche ne date pas refuse.
        crate::changements_individu::ecrire(&mut f, &ident, brute, declaree.as_ref(), mois, &fin_m)?;
        let taux_pas = pas_par_salarie.get(cle).cloned().flatten();

        // Les rangs des contrats sous l'individu : le premier, puis chacun le suivant du precedent ; les contrats payes ce
        // mois d'abord, puis ceux qu'une regularisation ajoute.
        let mut prochain_rang = RangDuContrat::PREMIER;
        let mut rangs_du_lot: Vec<RangDuContrat> = Vec::new();
        for _ in &lot {
            rangs_du_lot.push(prochain_rang);
            prochain_rang = prochain_rang.suivant();
        }
        // Les places de chaque contrat sous l'individu, au bareme du mois declare (`BaremeDuContrat`) : les memes pour
        // ceux qu'une regularisation ajoute, lus a leur propre bareme.
        let places = places_par_contrat(&bar)?;
        for (p, rang) in lot.iter().zip(&rangs_du_lot) {
            let siens: Vec<&Arret> = arrets_du_contrat(&arrets_du_mois, p)?;
            let debut_bloc = f.lignes.len();
            let suspensions = suspensions_declarees(p, &reportees)?;
            blocs_du_contrat(&mut f, p, &ent_e, &orgs, *rang, &CompagnieDuContrat::du_mois(&bar, places), FinDeclaree::dite(compagnie, p)?, &siens, NatureDeLaDeclaration::Mensuelle, None, emplois_multiples(p, &periode), &suspensions)?;
            // Ce qui a change depuis la derniere DSN deposee du contrat, et ce que ses regularisations corrigent des mois
            // deja declares : les blocs S21.G00.41, sous son bloc 40.
            let siennes: Vec<&Regularisation> = corrections.iter().copied().filter(|r| r.apres.engagement.numero == p.engagement.numero).collect();
            let declare = bloc_40_declare(ctx, compagnie, p, mois, &etats_du_mois, departs, &orgs, &exoneres)?;
            let corriges = mois_corriges(&siennes, &ent_e, &orgs, &mut bar_de)?;
            crate::changements_contrat::poser(&mut f, debut_bloc, ctx, p, mois, &nics_courant_d_abord, declare.as_ref(), &corriges)?;
            // Les adhesions des mois que ses regularisations corrigent, que ce mois ne rattache plus au contrat.
            // Celles des mois que ses rappels de salaire corrigent, de meme (`rappels_du_versement`).
            if !siennes.is_empty() || !p.rappels.is_empty() {
                let mut des_mois = affiliations_des_mois_regularises(&siennes, &orgs, &mut bar_de)?;
                let siens = |r: &engagement::rappel::RappelCotise| r.contrat.is_none() || r.contrat == p.engagement.numero;
                des_mois.extend(affiliations_des_mois_rappeles(p, &siens, &orgs, &mut bar_de)?);
                affilier_aux_mois_regularises(&mut f, p.engagement.numero_declare()?, *rang, places, des_mois)?;
            }
        }
        // UN CONTRAT FINI DONT LA CARTE D'UN AUTRE CONTRAT DU MOIS VERSE DES RAPPELS DE SALAIRE : son bloc 40, au rang suivant,
        // ou ces rappels se rattachent (S21.G00.51.010, 78.006) et ou se posent leurs affiliations, et sa fin, redeclaree
        // (`blocs_du_contrat`, fiche net-entreprises 3381, exemple 4).
        let mut rappeles: Vec<engagement::numeros::NumeroContrat> = Vec::new();
        for p in &lot {
            for n in p.rappels.iter().filter_map(|r| r.contrat.as_ref()) {
                if !rappeles.contains(n) && !lot.iter().any(|q| q.engagement.numero.as_ref() == Some(n)) {
                    rappeles.push(n.clone());
                }
            }
        }
        for n in &rappeles {
            let q = engagement::etats::contrat_fini_du_mois(ctx, compagnie, &fiche.id, n, mois)?;
            let rg = prochain_rang;
            prochain_rang = prochain_rang.suivant();
            blocs_du_contrat(&mut f, &q, &ent_e, &orgs, rg, &CompagnieDuContrat::du_mois(&bar, places), FinDeclaree::dite(compagnie, &q)?, &[], NatureDeLaDeclaration::Mensuelle, None, emplois_multiples(&q, &periode), &[])?;
            let mut des_mois = Vec::new();
            for p in &lot {
                des_mois.extend(affiliations_des_mois_rappeles(p, &|r| r.contrat.as_ref() == Some(n), &orgs, &mut bar_de)?);
            }
            affilier_aux_mois_regularises(&mut f, q.engagement.numero_declare()?, rg, places, des_mois)?;
        }
        // Une regularisation d'un contrat paye ce mois cite les affiliations de son bloc 40 ; un contrat que seule une
        // regularisation porte a le sien, au rang suivant.
        let mut ajoutes: Vec<(&Regularisation, RangDuContrat)> = Vec::new();
        for r in &corrections {
            let deja = lot.iter().any(|p| p.engagement.numero == r.apres.engagement.numero);
            // UN CONTRAT SUR PLUSIEURS MOIS corrige pour plusieurs mois : un seul bloc 40 sous l'individu,
            // pose par la premiere de ses corrections ; chaque mois garde son versement, rattache a ce mois (cahier
            // technique DSN 2026.1, §2.2.2.5 : « valorisees mois civil par mois civil »).
            let meme_contrat = ajoutes.iter().any(|(a, _)| a.apres.engagement.numero == r.apres.engagement.numero);
            match (deja, meme_contrat) {
                (true, _) | (false, true) => {}
                (false, false) => {
                    let rg = prochain_rang;
                    prochain_rang = prochain_rang.suivant();
                    ajoutes.push((r, rg));
                    // Le bloc 40 est celui du contrat tel qu'il est corrige, lu dans la correction de son dernier mois :
                    // c'est elle qui sait s'il finit (bloc 62).
                    let groupe: Vec<&Regularisation> =
                        corrections.iter().copied().filter(|x| x.apres.engagement.numero == r.apres.engagement.numero).collect();
                    let dernier = groupe.iter().copied().fold(*r, |a, x| if x.mois > a.mois { x } else { a });
                    let b = bar_de(dernier.mois)?;
                    let autres: Vec<&Paie> =
                        regs.iter().filter(|x| x.mois == dernier.mois).map(|x| &x.apres).chain(des_mois_regularises[&dernier.mois].iter()).collect();
                    // UNE FIN CORRIGEE : « une correction de fin de contrat s'opere par l'emission d'un bloc
                    // " Fin du contrat - S21.G00.62 " dans la DSN mensuelle suivante portant les informations correctes
                    // qui ecraseront celles precedemment declarees » (fiche net-entreprises 1722,
                    // `atelier/reference/sources/net-entreprises-base-connaissances/`). UN CONTRAT AJOUTE apres la limite
                    // se declare en entier : sa fin aussi, comme celle de tout contrat termine (bloc 62, « Evenement de fin du
                    // contrat de travail », `norme-dsn/texte/bloc-S21.G00.62.txt`). `bloc_contrat` ne l'ecrit que si le contrat finit dans le mois
                    // de la correction qui le pose.
                    let fin = match groupe.iter().any(|x| x.ajoute() || x.apres.engagement.contrat().fin() != x.avant.engagement.contrat().fin()) {
                        true => FinDeclaree::dite(compagnie, &dernier.apres)?,
                        false => FinDeclaree::Tue,
                    };
                    let debut_bloc = f.lignes.len();
                    let siens: Vec<&Arret> = arrets_du_contrat(&arrets_du_mois, &dernier.apres)?;
                    let suspensions = suspensions_declarees(&dernier.apres, &reportees)?;
                    blocs_du_contrat(&mut f, &dernier.apres, &ent_e, &orgs, rg, &CompagnieDuContrat::du_mois(&b, places), fin, &siens, NatureDeLaDeclaration::Mensuelle, None, emplois_multiples(&dernier.apres, &autres), &suspensions)?;
                    // UNE MODALITE CORRIGEE (l'emploi, le statut, la nature...) : un bloc 41 a la valeur juste, sous le bloc 40.
                    crate::changements_contrat::poser_les_corrections(&mut f, debut_bloc, &mois_corriges(&groupe, &ent_e, &orgs, &mut bar_de)?)?;
                    // UNE DATE DE DEBUT CORRIGEE : l'ancienne, lue dans ce qui a ete declare, sous le bloc 40 (fiche 1952) --
                    // une fois, depuis la correction du dernier mois qui a declare le contrat.
                    let declarant = groupe.iter().copied().filter(|x| !x.ajoute()).fold(None, |a: Option<&Regularisation>, x| match a {
                        Some(a) if a.mois >= x.mois => Some(a),
                        _ => Some(x),
                    });
                    if let Some(d) = declarant {
                        crate::changements_contrat::ancienne_date_de_debut(&mut f.lignes, debut_bloc, d, &dernier.apres.engagement.contrat().debut(), fin_m)?;
                    }
                    // Les adhesions de ses autres mois corriges, que le bareme du dernier ne rattache plus au contrat.
                    let des_mois = affiliations_des_mois_regularises(&groupe, &orgs, &mut bar_de)?;
                    affilier_aux_mois_regularises(&mut f, dernier.apres.engagement.numero_declare()?, rg, places, des_mois)?;
                }
            }
        }
        // Un seul bloc 40 sous l'individu (les contrats du mois, plus ceux qu'une regularisation ajoute) : 78.006 ne
        // s'ecrit pas sur ses bases (p. 298). Les lignes d'annulation recopient le depose tel quel.
        f.contrat_unique = lot.len() + rappeles.len() + ajoutes.len() == 1;
        // Les numeros de versement de l'individu : le premier, puis chacun le suivant du precedent.
        let mut dernier: Option<NumeroDeVersement> = None;
        let mut numero_suivant = || -> R<NumeroDeVersement> {
            let n = match dernier {
                None => NumeroDeVersement::PREMIER,
                Some(d) => d.suivant()?,
            };
            dernier = Some(n);
            Ok(n)
        };
        for p in &lot {
            // Un contrat paye ce mois, un versement ; ses bases citent les affiliations de son bloc 70.
            bloc_versement(&mut f, p, &bar, &mut bar_de, &orgs, numero_suivant()?, taux_pas.as_ref())?;
        }
        // POINT 18 : une regularisation d'un contrat aussi paye ce mois cite les affiliations de ce contrat, mais n'a pas
        // son numero de versement -- deux blocs 50 au meme numero sous un individu, la CCH-11 du bloc 50 l'interdit
        // (p. 243). Les versements du mois portent 01 a n, ses regularisations n+1 et suivants.
        for r in &corrections {
            let b = bar_de(r.mois)?;
            let numero = numero_suivant()?;
            let pas_c = engagement::etats::prelevement_de_la_correction(ctx, &r.apres, r.declare.net_imposable, r.declare.taux_pas.as_ref(), mois)?;
            bloc_regularisation(&mut f, r, &b, &mut bar_de, &orgs, numero, &pas_c, fin_m)?;
        }
        f.contrat_unique = false;
        let anciennete = anciennete_du_mois(fiche, cle, &fin_m)?;
        for p in &lot {
            bloc_anciennete(&mut f, p, anciennete)?;
        }
        for (r, _) in &ajoutes {
            bloc_anciennete(&mut f, &r.apres, anciennete)?;
        }
    }

    // Les versements aux organismes complementaires, leurs composants lus dans le nominatif ecrit.
    let composants = composants_de_versement(&f.lignes)?;
    let somme_composants = composants.iter().fold(Montant::ZERO, |s, c| s + c.montant);
    let somme_059 = match lire(&totaux_avec_regs, CodeCotisation81::PrevoyanceAssuranceMutuelle.into()) {
        Some(s) => s,
        None => Montant::ZERO,
    };
    if somme_composants != somme_059 {
        return Err(refus!(
            "Les cotisations 059 du mois ({}, régularisations comprises) et les composants de versement que le \
nominatif rattache à une adhésion ({}) ne font pas la même somme : une base de prévoyance n'est pas rattachée à son \
affiliation (S21.G00.78.005). Rien n'est écrit.",
            socle::texte::euros(somme_059),
            socle::texte::euros(somme_composants)
        ));
    }
    if let Some(c) = composants.iter().find(|c| !places_oc.iter().any(|(_, v)| *v.organisme.dans_la_dsn(&urssaf) == c.organisme)) {
        if !sans_individu {
            return Err(refus!(
                concat!("Des cotisations sont déclarées sous l'adhésion {} de l'organisme {} (S21.G00.15.002), et le logiciel ne \
sait pas payer cet organisme : la table livrée des versements n'en a aucun à {}, et le \
bloc S21.G00.20 qui les paie ne se devine pas. Si ce code d'organisme a été saisi dans ", droit::page!(Organismes), ", le vérifier sur le certificat d'adhésion. Rien n'est écrit."),
                c.code, c.organisme, c.organisme
            ));
        }
    }
    for (place, v) in places_oc.iter().rev() {
        let siret = v.organisme.dans_la_dsn(&urssaf).clone();
        let siens: Vec<&Composant> = composants.iter().filter(|c| c.organisme == siret).collect();
        let bloc = versement_complementaire(v, &siret, &ent, banque, &siens, &periode_du_mois, echeances.get(&v.organisme).copied())?;
        if !bloc.is_empty() {
            let a = a_verser_aux_composants(&siens);
            if let Some((_, i)) = places_ordres_oc.iter().find(|(s, _)| *s == siret) {
                ordres[*i] = Some(OrdreDePaiement {
                    organisme: siret.clone(),
                    reference: reference_versement(v, &ent)?,
                    montant: a.montant,
                    periode: periode_du_mois,
                    date_paiement: echeances.get(&v.organisme).copied(),
                    destinataire: Destinataire::Complementaire,
                    credit: bordereau::credit(Destinataire::Complementaire, a.credit, Montant::ZERO)?,
                });
            }
        }
        f.lignes.splice(*place..*place, bloc);
    }

    let du = pas_retenu(&f.lignes)?;
    let remplace = type_declaration.remplace();
    let dgfip = versement_dgfip(du, mois, &periode_du_mois, banque, remplace, o.remplacee_versait_pas)?;
    if !dgfip.is_empty() {
        let montant = a_verser_a_la_dgfip(du)?;
        let reste = if montant.est_nul() { (-du).max(Montant::ZERO) } else { Montant::ZERO };
        let credit = bordereau::credit(Destinataire::Dgfip, reste, Montant::ZERO)?;
        ordres.insert(0, Some(OrdreDePaiement { organisme: DGFIP, reference: Some(DGFIP_PAS.to_string()), montant, periode: periode_du_mois, date_paiement: None, destinataire: Destinataire::Dgfip, credit }));
    }
    f.lignes.splice(place_dgfip..place_dgfip, dgfip);

    let n = f.lignes.len() + 2;
    f.add(droit::rubrique!("S90.G00.90.001"), n);
    f.add(droit::rubrique!("S90.G00.90.002"), "1");
    let texte = f.texte();
    verifier_affiliations(&texte, &f.citees)?;
    crate::usages::verifier_fichier(&texte)?;
    crate::formats::verifier_fichier(&texte)?;
    crate::ntt::verifier_fichier(&texte)?;
    let trace = crate::dsn_ecrite::TraceDeLaDsn {
        nature: NatureDeLaDeclaration::Mensuelle,
        envoi: o.mode,
        type_declaration,
        ordre: o.ordre,
        declare: socle::mois::MoisOuJour::Mois(mois),
        constitution,
        etablissement: nic,
    };
    Ok(Fabriquee { texte, ordres: ordres.into_iter().flatten().collect(), bordereaux, trace })
}

/// Le texte en latin-1, comme `dsn.ecrire` l'ecrit.
pub fn en_latin1(texte: &str) -> R<Vec<u8>> {
    texte
        .chars()
        .map(|c| if (c as u32) < 256 { Ok(c as u8) } else { Err(socle::echec::a_la_cle("Un texte de la DSN porte un caractère que la norme n'admet pas : le retirer de la fiche qui le porte.", "caractere", c)) })
        .collect()
}

pub fn ecrire(texte: &str, chemin: &Path) -> R<()> {
    if let Some(d) = chemin.parent() {
        std::fs::create_dir_all(d).map_err(|e| socle::echec::du_disque(&d, &e))?;
    }
    std::fs::write(chemin, en_latin1(texte)?).map_err(|e| socle::echec::du_disque(&chemin, &e))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Le jour que le test ecrit (`AAAA-MM-JJ`), lu par sa forme.
    fn j(ecrit: &str) -> Jour {
        socle::forme::lire_texte(&format!("\"{}\"", ecrit), "le jour du test").unwrap()
    }

    /// Le mois que le test ecrit (`AAAA-MM`), lu par sa forme.
    fn m(ecrit: &str) -> Mois {
        socle::forme::lire_texte(&format!("\"{}\"", ecrit), "le mois du test").unwrap()
    }

    // La CASC-SVP de la 3090 (`atelier/reference/sources/casc-svp-fiche-codification-dsn-202606.txt`).

    // `atelier/reference/sources/casc-svp-fiche-codification-dsn-202606.txt`.

    // S21.G00.20.002 de France Travail (`atelier/reference/sources/francetravail-100-dsn/net-entreprises-fiche-3344-intermittents-20251113.html`).
    #[test]
    fn le_dossier_france_travail_de_la_fiche_part_dans_la_dsn() {
        let base = droit::organismes::base().unwrap();
        let fiche = ChampsEntreprise { france_travail_dossier_recouvrement: Some("CS00000001".into()), ..Default::default() };
        let ft = &base.versements.france_travail;
        assert_eq!(reference_versement(ft, &fiche).unwrap().as_deref(), Some("CS00000001"));
        assert_eq!(reference_versement(ft, &ChampsEntreprise::default()).unwrap(), None);
        assert_eq!(reference_versement(&base.versements.urssaf, &fiche).unwrap(), None);
    }

    // Le tableau des usages (`atelier/reference/norme-dsn/dsn-cahier-technique-2026.1-usages.txt`).

    // `atelier/reference/norme-dsn/texte/bloc-S21.G00.50.txt`, `bloc-S21.G00.56.txt` et la fiche DSN 1931 (`pas_retenu`).
    #[test]
    fn le_pas_retenu_compte_les_50_009_et_les_regularisations_d_indu() {
        let l = [l("S21.G00.50.009", "187.18"), l("S21.G00.50.013", "2000.00"), l("S21.G00.50.009", "12.40"), l("S21.G00.56.007", "-30.08")];
        assert_eq!(pas_retenu(&l).unwrap(), socle::grandeurs::lu::norme::<Montant>("169.50").unwrap());
    }

    // `atelier/reference/sources/net-entreprises-base-connaissances/net-entreprises-fiche1931-situations-creditrices-versement-20250323.txt`.
    #[test]
    fn le_versement_dgfip_s_arrondit_a_l_euro_et_verse_zero_pour_un_pas_negatif() {
        let banque: droit::fiche::Banque = socle::forme::lire_texte(r#"{"bic": "BANQFRPPXXX", "iban": "FR7630001007941234567890185"}"#, "banque").unwrap();
        let juillet = m("2026-07");
        let montant = |du: &str| -> Option<String> {
            let l = versement_dgfip(socle::grandeurs::lu::norme(du).unwrap(), juillet, &Periode::du_mois(juillet), &banque, false, None).unwrap();
            l.iter().find(|(k, _)| *k == droit::rubrique!("S21.G00.20.005")).map(|(_, v)| format!("'{}'", v))
        };
        assert_eq!(montant("187.18"), Some("'187.00'".into()));
        assert_eq!(montant("187.50"), Some("'188.00'".into()));
        assert_eq!(montant("169.49"), Some("'169.00'".into()));
        // Moins de 50 centimes : rien a reverser, rien a ecrire sur une DSN normale.
        assert_eq!(montant("0.40"), None);
        // Un PAS negatif : un versement a 0.00, que la fiche net-entreprises 1931 admet « par commodite » (l. 13).
        assert_eq!(montant("-3.10"), Some("'0.00'".into()));
    }

    // ------------------------------------------------------------ les composants du versement (bloc 55)

    fn l(k: &str, v: &str) -> (RubriqueDeLaNorme, String) {
        (RubriqueDeLaNorme::lire(k).unwrap(), v.to_string())
    }

    /// Un individu, une adhesion, une base 31 rattachee : le minimum que `composants_de_versement` lit.
    fn fichier_55(debut: &str, fin: &str, aff: &str, avec_15: bool) -> Vec<(RubriqueDeLaNorme, String)> {
        let mut f = Vec::new();
        if avec_15 {
            f.extend([l("S21.G00.15.001", "CONTRAT A"), l("S21.G00.15.002", "P0983"), l("S21.G00.15.004", "01"), l("S21.G00.15.005", "100")]);
        }
        f.extend([
            l("S21.G00.30.001", "1"),
            l("S21.G00.30.002", "MARTIN"),
            l("S21.G00.40.009", "MA1.26.01"),
            l("S21.G00.70.012", "202"),
            l("S21.G00.70.013", "100"),
            l("S21.G00.78.001", "31"),
            l("S21.G00.78.002", debut),
            l("S21.G00.78.003", fin),
            l("S21.G00.78.004", "0.00"),
            l("S21.G00.78.005", aff),
            l("S21.G00.81.001", "059"),
            l("S21.G00.81.004", "12.50"),
            l("S21.G00.78.001", "31"),
            l("S21.G00.78.002", debut),
            l("S21.G00.78.003", fin),
            l("S21.G00.78.005", aff),
            l("S21.G00.81.001", "059"),
            l("S21.G00.81.004", "-2.50"),
        ]);
        f
    }

    /// 55.004 : « une periode civile complete [...] contenant la ou les periodes cotisees » (cahier technique 2026.1,
    /// `bloc-S21.G00.55.txt`, p. 260, l. 85-87).
    #[test]
    fn la_periode_d_affectation_contient_les_periodes_cotisees() {
        let c = composants_de_versement(&fichier_55("01042026", "30042026", "202", true)).unwrap();
        assert_eq!(c.len(), 1, "deux bases du meme contrat et de la meme periode : un composant");
        assert_eq!((c[0].code.as_str(), c[0].organisme.as_str(), c[0].periode.to_string().as_str(), c[0].montant), ("CONTRAT A", "P0983", "2026T02", socle::grandeurs::lu::norme::<Montant>("10.00").unwrap()));
        assert_eq!(composants_de_versement(&fichier_55("15032026", "10042026", "202", true)).unwrap()[0].periode.to_string(), "2026S01");
        assert_eq!(composants_de_versement(&fichier_55("15062026", "10072026", "202", true)).unwrap()[0].periode.to_string(), "2026A00");
        assert!(composants_de_versement(&fichier_55("15122025", "10012026", "202", true)).is_err(), "aucune periode civile ne contient deux annees");
    }

    // ------------------------------------------------------------ l'arret de travail

    fn arret(reprise: Option<Jour>, fin_previsionnelle: Jour) -> Arret {
        Arret {
            saisi: engagement::imprevus::ArretSaisi {
                salarie: IdSalarie::lire("Audinot").unwrap(),
                contrat_debut: j("2025-09-01"),
                contrat_numero: Some(engagement::numeros::NumeroContrat::lire("AU.25.01").unwrap()),
                motif: droit::arrets::MotifDArret::Maladie,
                dernier_jour_travaille: j("2026-06-20"),
                debut: j("2026-06-21"),
                fin_previsionnelle,
                subrogation: Some(droit::arrets::SubrogationDeLArret::Non),
                periode_de_subrogation: None,
                reprise,
                reprise_motif: reprise.map(|_| droit::arrets::MotifDeReprise::Normale),
                date_accident: None,
                jours_deja_indemnises: None,
                ij_brute: None,
                ij_nette: None,
                ij_brute_majoree: None,
                ij_nette_majoree: None,
                prolongations: Vec::new(),
                reprises: Vec::new(),
                saisi_le: socle::paris::Moment::a_paris(j("2026-06-21"), const { socle::paris::HeureDuJour::a(10, 0) }).unwrap(),
                qui: "interface".into(),
                note: None,
            },
        }
    }

    /// La suspension se declare dans les DSN dont le mois principal a une periode commune avec elle (bloc S21.G00.60,
    /// cahier technique DSN 2026.1, p. 265) ; la reprise est le « premier jour travaille et paye suite a l'arret de
    /// travail » (S21.G00.60.010, p. 269) : le dernier jour d'arret est la veille.
    #[test]
    fn un_arret_repris_le_premier_du_mois_ne_couvre_pas_ce_mois() {
        let (juin, juillet) = (Periode::du_mois(m("2026-06")), Periode::du_mois(m("2026-07")));
        let repris_le_1er = arret(Some(j("2026-07-01")), j("2026-07-03"));
        assert!(repris_le_1er.couvre(&juin).unwrap());
        assert!(!repris_le_1er.couvre(&juillet).unwrap(), "aucun jour d'arret en juillet");
        assert!(arret(Some(j("2026-07-02")), j("2026-07-03")).couvre(&juillet).unwrap(), "le 1er juillet est arrete");
        assert!(arret(None, j("2026-07-01")).couvre(&juillet).unwrap(), "la fin previsionnelle est un jour d'arret");
        assert!(!arret(None, j("2026-06-30")).couvre(&juillet).unwrap());
    }
}
