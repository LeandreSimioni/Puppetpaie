//! LE FICHIER DE VIREMENTS POUR LA BANQUE (Leandre, 19/12/2026 : « en plus du PDF, il y aura le fichier
//! interbancaire ») : les virements de salaires d'un etat des virements (`etats_paie::etat_des_virements`), ecrits en
//! un ordre de virement SEPA que la compagnie depose dans l'espace en ligne de sa banque, qui les execute apres sa
//! validation. Le logiciel ecrit le fichier ; il ne l'envoie a personne.
//!
//! Sa forme est le message ISO 20022 `pain.001.001.03` (« Customer Credit Transfer Initiation ») tel que le guide du
//! CFONB le decrit pour le virement SEPA (V2.6, janvier 2023, § 3.2.1, et son exemple 1, p. 101-103 :
//! `atelier/reference/sources/iban/cfonb-guide-pain001-03-09-v2.6-extraits-20261030.md`), le format XML ISO 20022 que
//! le reglement (UE) n° 260/2012 impose (annexe, 1 b) : `eurlex-reglement-260-2012-sepa-20261029.txt`). Il n'ecrit que
//! les elements que le guide marque obligatoires (M) ou requis (R) pour le virement SEPA, plus ceux que son exemple
//! porte et que le guide recommande (le niveau de service « SEPA » au niveau du lot, § 3.2.1.3 ; `ChrgBr` « SLEV »,
//! la regle d'usage SEPA le recommandant au niveau du lot) et le motif (`Ustrd`, AT-05).

use socle::echec::{refus, R};
use socle::grandeurs::Montant;
use socle::mois::Mois;
use socle::paris::Moment;
use socle::date::Jour;

/// La longueur d'un nom dans un virement SEPA : « ‘Name’ is limited to 70 characters in length » (regle d'usage SEPA
/// de l'index 1.8 du guide, que l'EPC pose de meme pour le payeur et le beneficiaire, AT-02 et AT-21).
pub const LONGUEUR_D_UN_NOM: usize = 70;

/// UN VIREMENT DU FICHIER POUR LA BANQUE : un salarie (son nom, son compte), ce qu'on lui vire, le jour ou le compte
/// de la compagnie est debite (`ReqdExctnDt`, la date de paiement de sa paie) et le motif qu'il lit.
#[derive(Debug, Clone)]
pub struct VirementPourLaBanque {
    pub nom: String,
    pub compte: droit::fiche::Banque,
    pub montant: Montant,
    pub le: Jour,
    pub motif: crate::motif_de_virement::MotifDeVirement,
}

/// LE FICHIER POUR LA BANQUE D'UN MOIS : la compagnie qui paie (son nom, son compte) et ses virements ; un lot
/// (`PmtInf`) par jour de debit, puisque la date d'execution est celle du lot (index 2.17).
///
/// Fichier de virements pour la banque d'un mois : la compagnie, son compte, ses virements ; un lot par jour de débit),
/// écrit en message `pain.001.001.03` du virement SEPA (guide du CFONB V2.6, § 3.2.1) à côté de l'état des virements ;
/// l'état montre chaque compte abrégé, ses quatre premiers et ses quatre derniers caractères
/// (`virement_sepa::iban_abrege`.
pub struct RemiseDeVirements {
    pub compagnie: String,
    pub compte: droit::fiche::Banque,
    pub mois: Mois,
    pub virements: Vec<VirementPourLaBanque>,
}

/// Le nom tel qu'un virement l'ecrit : dans le jeu latin des banques francaises (§ 1.10), par la meme epuration que le
/// motif (`motif_de_virement::epure`) ; refuse s'il passe 70 caracteres, ou s'il n'en reste rien.
fn nom_du_virement(nom: &str, qui: &str, fiche: &str) -> R<String> {
    let n = crate::motif_de_virement::epure(nom);
    if n.is_empty() {
        return Err(socle::refus!("Le nom de {} ne s'écrit pas en lettres latines : le fichier pour la banque ne peut pas le nommer.", qui));
    }
    if n.chars().count() > LONGUEUR_D_UN_NOM {
        return Err(socle::refus!("Le nom de {} passe les {} caractères qu'un virement SEPA admet : le raccourcir dans {}.", qui, LONGUEUR_D_UN_NOM, fiche));
    }
    Ok(n)
}

/// L'IBAN d'un compte, compacte (sans blancs, en majuscules), et son BIC s'il est dit ; refuse sans IBAN, ou avec un BIC
/// que le message n'admet pas. Le schema du message (`iso20022-pain.001.001.03-20261219.xsd`, `BICIdentifier`) veut
/// « [A-Z]{6,6}[A-Z2-9][A-NP-Z0-9]([A-Z0-9]{3,3}){0,1} » : plus etroit que la fiche (`socle::iban::faute_bic`, la regle
/// de la DSN), il refuse un 0 ou un 1 en septieme place et un O en huitieme.
fn iban_et_bic(compte: &droit::fiche::Banque, qui: &str, fiche: &str) -> R<(String, Option<String>)> {
    use droit::fiche::Lue;
    let iban = compte.iban.remplie().ok_or_else(|| socle::refus!("L'IBAN de {} manque ({}) : le fichier pour la banque n'est pas écrit.", qui, fiche))?;
    let bic = compte.bic.remplie().map(socle::iban::iban_compact);
    if let Some(b) = &bic {
        let c: Vec<char> = b.chars().collect();
        let lettres = c.len() >= 6 && c[..6].iter().all(char::is_ascii_uppercase);
        let agence = c.len() == 8 || (c.len() == 11 && c[8..].iter().all(|x| x.is_ascii_uppercase() || x.is_ascii_digit()));
        let septieme = c.get(6).is_some_and(|x| x.is_ascii_uppercase() || ('2'..='9').contains(x));
        let huitieme = c.get(7).is_some_and(|x| (x.is_ascii_uppercase() && *x != 'O') || x.is_ascii_digit());
        let faute = match (lettres && agence, septieme, huitieme) {
            (true, true, true) => None,
            (true, false, _) => Some("son septième caractère ne peut être ni 0 ni 1"),
            (true, true, false) => Some("son huitième caractère ne peut pas être la lettre O"),
            (false, _, _) => Some("il a 8 ou 11 caractères, les six premiers en lettres"),
        };
        if let Some(f) = faute {
            return Err(socle::refus!("Le BIC de {} ({}) ne passe pas dans un virement SEPA : {}. Le corriger dans {}.", qui, b, f, fiche));
        }
    }
    Ok((socle::iban::iban_compact(iban), bic))
}

/// L'IBAN tel que l'etat des virements le montre : compacte, ses quatre premiers et ses quatre derniers caracteres,
/// d'un seul mot pour ne pas se couper dans sa colonne (« FR76…0185 ») ; de quoi reconnaitre le compte sans l'ecrire en
/// entier sur un papier qui circule.
pub fn iban_abrege(iban: &str) -> String {
    let c: Vec<char> = socle::iban::iban_compact(iban).chars().collect();
    match c.len() {
        n if n > 8 => format!("{}…{}", c[..4].iter().collect::<String>(), c[n - 4..].iter().collect::<String>()),
        _ => c.into_iter().collect(),
    }
}

/// Un montant au centime, point decimal (§ 1.11 ; deux decimales au plus pour la somme d'un message SEPA, § 1.12).
fn montant(m: Montant) -> R<String> {
    socle::grandeurs::ecrit::centimes::texte(m.au_centime()).map_err(refus)
}

/// Ou se corrige ce que la fiche d'un salarie dit de son virement.
const SA_FICHE: &str = concat!("sa fiche (", droit::page!(Salaries), ")");

impl RemiseDeVirements {
    /// LE MESSAGE `pain.001.001.03`, cree a l'instant `cree_le` (heure de Paris, `CreDtTm`), en UTF-8. Sa reference
    /// (`MsgId`, 35 caracteres au plus) dit le mois et l'instant : « SALAIRES-202603-20260402T100000 ».
    pub fn message(&self, cree_le: Moment) -> R<String> {
        if self.virements.is_empty() {
            return Err(socle::refus!("Aucun virement à écrire : le fichier pour la banque n'est pas écrit."));
        }
        let compagnie = nom_du_virement(&self.compagnie, "la compagnie", "la fiche Employeur (nom d'usage)")?;
        let (iban_compagnie, bic_compagnie) = iban_et_bic(&self.compte, "la compagnie", "la fiche Employeur")?;
        let instant = socle::paris::ecrit::seconde::texte(cree_le);
        let aaaamm = format!("{}{}", self.mois.annee(), self.mois.mm());
        let reference = format!("SALAIRES-{}-{}", aaaamm, instant.replace(['-', ':'], ""));
        // Les lots, un par jour de debit, dans l'ordre des jours ; dans chacun, les virements dans leur ordre.
        let mut jours: Vec<Jour> = self.virements.iter().map(|v| v.le).collect();
        jours.sort();
        jours.dedup();
        let total = self.virements.iter().fold(Montant::ZERO, |s, v| s + v.montant.au_centime());
        let mut x = String::new();
        x.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
        x.push_str("<Document xmlns=\"urn:iso:std:iso:20022:tech:xsd:pain.001.001.03\">\n<CstmrCdtTrfInitn>\n");
        x.push_str(&format!(
            "<GrpHdr>\n<MsgId>{}</MsgId>\n<CreDtTm>{}</CreDtTm>\n<NbOfTxs>{}</NbOfTxs>\n<CtrlSum>{}</CtrlSum>\n<InitgPty>\n<Nm>{}</Nm>\n</InitgPty>\n</GrpHdr>\n",
            reference,
            instant,
            self.virements.len(),
            montant(total)?,
            compagnie
        ));
        let mut rang = 0usize;
        for (lot, jour) in jours.iter().enumerate() {
            let du_jour: Vec<&VirementPourLaBanque> = self.virements.iter().filter(|v| v.le == *jour).collect();
            let somme = du_jour.iter().fold(Montant::ZERO, |s, v| s + v.montant.au_centime());
            x.push_str(&format!(
                "<PmtInf>\n<PmtInfId>SALAIRES-{}-{}</PmtInfId>\n<PmtMtd>TRF</PmtMtd>\n<NbOfTxs>{}</NbOfTxs>\n<CtrlSum>{}</CtrlSum>\n",
                aaaamm,
                lot + 1,
                du_jour.len(),
                montant(somme)?
            ));
            x.push_str("<PmtTpInf>\n<SvcLvl>\n<Cd>SEPA</Cd>\n</SvcLvl>\n</PmtTpInf>\n");
            x.push_str(&format!("<ReqdExctnDt>{}</ReqdExctnDt>\n", jour.iso()));
            x.push_str(&format!("<Dbtr>\n<Nm>{}</Nm>\n</Dbtr>\n", compagnie));
            x.push_str(&format!("<DbtrAcct>\n<Id>\n<IBAN>{}</IBAN>\n</Id>\n</DbtrAcct>\n", iban_compagnie));
            // Sans BIC, l'element du PSP du payeur, obligatoire, porte « NOTPROVIDED » (§ 3.2.1.2).
            match &bic_compagnie {
                Some(bic) => x.push_str(&format!("<DbtrAgt>\n<FinInstnId>\n<BIC>{}</BIC>\n</FinInstnId>\n</DbtrAgt>\n", bic)),
                None => x.push_str("<DbtrAgt>\n<FinInstnId>\n<Othr>\n<Id>NOTPROVIDED</Id>\n</Othr>\n</FinInstnId>\n</DbtrAgt>\n"),
            }
            x.push_str("<ChrgBr>SLEV</ChrgBr>\n");
            for v in du_jour {
                rang += 1;
                let nom = nom_du_virement(&v.nom, &v.nom, SA_FICHE)?;
                let (iban, bic) = iban_et_bic(&v.compte, &v.nom, SA_FICHE)?;
                x.push_str(&format!("<CdtTrfTxInf>\n<PmtId>\n<EndToEndId>SALAIRE-{}-{}</EndToEndId>\n</PmtId>\n", aaaamm, rang));
                x.push_str(&format!("<Amt>\n<InstdAmt Ccy=\"EUR\">{}</InstdAmt>\n</Amt>\n", montant(v.montant)?));
                // Sans BIC, l'element du PSP du beneficiaire, facultatif, ne s'ecrit pas (§ 3.2.1.2).
                if let Some(bic) = bic {
                    x.push_str(&format!("<CdtrAgt>\n<FinInstnId>\n<BIC>{}</BIC>\n</FinInstnId>\n</CdtrAgt>\n", bic));
                }
                x.push_str(&format!("<Cdtr>\n<Nm>{}</Nm>\n</Cdtr>\n", nom));
                x.push_str(&format!("<CdtrAcct>\n<Id>\n<IBAN>{}</IBAN>\n</Id>\n</CdtrAcct>\n", iban));
                x.push_str(&format!("<RmtInf>\n<Ustrd>{}</Ustrd>\n</RmtInf>\n</CdtTrfTxInf>\n", v.motif.texte()));
            }
            x.push_str("</PmtInf>\n");
        }
        x.push_str("</CstmrCdtTrfInitn>\n</Document>\n");
        Ok(x)
    }
}
