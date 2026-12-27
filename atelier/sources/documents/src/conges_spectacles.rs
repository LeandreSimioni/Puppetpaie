//! Le certificat d'emploi Conges Spectacles.
//!
//! Ce module ne met pas en page : il compose la DESCRIPTION (des blocs a position fixe, relevee
//! sur le certificat Frappaz) que la fabrique dessine. Les coordonnees, les libelles et les cases
//! sont ceux du certificat releve. `decouper` coupe un contrat au 31 mars, `certificats` dit
//! ce qui est du, `valeurs` ce qui va dans chaque case.

use droit::fiche::Lue as _;
use fabrique_pdf::forme as pdf;

use crate::bulletin::{chemin_net, identite_de};
use fabrique_pdf::FORMAT;
use fabrique_pdf::mesure;
use fabrique_pdf::mesure::Mesure;
use droit::contexte::EntrepriseDuDocument;
use droit::fiche::ChampsEntreprise;
use socle::date::{Jour, Periode};
use engagement::Engagement;
use engagement::numeros::NumeroDeCertificat;
use socle::grandeurs::ecrit::sans_zero::dit;
use socle::grandeurs::{courte, Cachets, Heures, Jours, Montant};
use socle::echec::{erreur, Classe, R};

// ------------------------------------------------- le numero d'adherent, et le code que la DSN en tire

/// La cle de la fiche Employeur : le numero d'adherent a la Caisse des Conges Spectacles, le SEUL numero Conges
/// Spectacles que la compagnie saisit. Il va dans la case COMPTE des certificats, dans les contrats, et la DSN
/// le declare precede de 97 (`code_dsn`).
pub const CLE_ADHERENT: droit::fiche::CaseEntreprise = droit::fiche::CaseEntreprise::CongesspectaclesAdherent;

/// LA FORME ECRITE DU NUMERO D'ADHERENT : la meme valeur, « accolés, sans espaces, ni tiret » et la lettre en capitale,
/// comme l'exemple de la fiche (970000000001A ; `audiens-fiche-specificites-conges-spectacles-20261023.txt`, l. 80-81).
/// Rien ne s'ajoute ni ne se devine : on ote les blancs et les tirets, on met en majuscules. Le seul endroit qui le fait ;
/// `routes::fiches::deriver` l'applique avant de controler et d'enregistrer la fiche, `adherent` avant de declarer.
pub fn forme_adherent(v: &str) -> String {
    v.chars().filter(|c| !c.is_whitespace() && *c != '-').flat_map(char::to_uppercase).collect()
}

/// LA FORME DU NUMERO D'ADHERENT : « le numéro d'adhérent à la caisse Congés spectacles (10 chiffres + 1 lettre) »
/// (Audiens, fiche de specificites « Parametrage DSN Conges Spectacles »,
/// `atelier/reference/sources/audiens-dsn/audiens-fiche-specificites-conges-spectacles-20261023.txt`, l. 80-81). La
/// lettre s'ecrit en capitale (l'exemple de la fiche : 970000000001A). `None` : la forme est bonne.
pub fn faute_adherent(v: &str) -> Option<String> {
    let c: Vec<char> = v.chars().collect();
    let bon = c.len() == 11 && c[..10].iter().all(char::is_ascii_digit) && c[10].is_ascii_uppercase();
    (!bon).then(|| {
        "le numéro d'adhérent Congés Spectacles s'écrit en dix chiffres suivis d'une lettre \
         (par exemple 0123450001F), tel qu'il figure sur les courriers d'Audiens"
            .to_string()
    })
}

/// Le numero d'adherent de la fiche, de la forme que dit la fiche d'Audiens (`faute_adherent`) ; sinon, refus qui dit
/// quoi saisir.
pub fn adherent(ent: &ChampsEntreprise) -> R<String> {
    let v = match ent.congesspectacles_adherent.remplie() {
        Some(v) => forme_adherent(v),
        _ => {
            return Err(droit::fiche::CaseARemplir::de_l_entreprise(droit::fiche::CaseEntreprise::CongesspectaclesAdherent).refus(
                socle::echec::Classe::Refuse,
                socle::mots!("le numéro d'adhérent Congés Spectacles manque : dix chiffres suivis d'une lettre, tel qu'il figure sur \
                 les courriers d'Audiens"),
            ))
        }
    };
    match faute_adherent(&v) {
        Some(faute) => Err(socle::refus!("fiche de l'employeur : {}", faute)),
        None => Ok(v),
    }
}

/// LE CODE CONGES SPECTACLES QUE LA DSN DECLARE (S21.G00.40.022), et le seul endroit qui l'ecrit : « 97 puis le numéro
/// d'adhérent à la caisse Congés spectacles (10 chiffres + 1 lettre). Ces 2 identifiants doivent être accolés, sans
/// espaces, ni tiret, etc… EX : 970000000001A » (Audiens, fiche de specificites « Parametrage DSN Conges Spectacles »,
/// `atelier/reference/sources/audiens-dsn/audiens-fiche-specificites-conges-spectacles-20261023.txt`, l. 80-81). La
/// norme dit la meme forme (« Indiquer "97", le numero d'affiliation et la cle », CRE-11 : les deux premiers caracteres
/// dans la table CPCP, ou 97 est la « Caisse de conges spectacles » ; `atelier/reference/norme-dsn/texte/
/// bloc-S21.G00.40.txt`, l. 921-933). Une cle `congesspectacles_affiliation` qu'une fiche porterait encore n'est pas lue.
pub fn code_dsn(ent: &ChampsEntreprise) -> R<String> {
    Ok(format!("97{}", adherent(ent)?))
}

const TIMES: &str = "tiro";
const TIMES_GRAS: &str = "tibo";
const COURIER: &str = "cour";

/// Le cadre de la signature : x0, y0, x1, y1.
const SIGNATURE_CADRE: (Mesure, Mesure, Mesure, Mesure) = (mesure!("441.84"), mesure!("775.50"), mesure!("521.84"), mesure!("809.10"));
/// La largeur de ce cadre (`SorteDImage::largeur_imprimee`) : 80 points.
pub const SIGNATURE_LARGEUR: Mesure = mesure!("80");

// Les corps du certificat.
const C7: Mesure = mesure!("7.92");
const C9: Mesure = mesure!("9.12");
const C10: Mesure = mesure!("10.08");
const C13: Mesure = mesure!("13.92");

/// (x, ligne de base, texte, police, corps) : le fond imprime.
#[rustfmt::skip]
const FOND: &[(Mesure, Mesure, &str, &str, Mesure)] = &[
    (mesure!("48.96"), mesure!("441.12"), "CERTIFICAT D'EMPLOI", TIMES_GRAS, C10),
    (mesure!("48.96"), mesure!("453.12"), "DESTINÉ AU SALARIÉ", TIMES_GRAS, C10),
    (mesure!("212.16"), mesure!("441.84"), "LES CONGES SPECTACLES", TIMES_GRAS, C13),
    (mesure!("219.36"), mesure!("453.12"), "Audiens TSA 30400 92177 Vanves Cedex", TIMES_GRAS, C10),
    (mesure!("435.12"), mesure!("441.36"), "Information des Intermittents", TIMES, C9),
    (mesure!("456.48"), mesure!("453.36"), "www.audiens.org", TIMES, C9),
    (mesure!("450.48"), mesure!("474.24"), "Tél. : 0 173 173 434", TIMES, C9),
    (mesure!("382.32"), mesure!("484.32"), "de 9h30 à 18 h : accueil sur place et téléphone", TIMES, C9),
    (mesure!("49.92"), mesure!("504.24"),
     "Si vous n'êtes pas inscrit à notre Caisse, contactez-nous à l'adresse ci-dessus mentionnée afin que nous procédions à votre immatriculation.",
     TIMES_GRAS, C7),
    (mesure!("48.00"), mesure!("513.36"),
     "Votre demande de congé doit être adressée chaque année, quinze jours au moins avant votre départ en congé, dûment complétée et signée. Votre formulaire de",
     TIMES, C7),
    (mesure!("48.00"), mesure!("522.48"),
     "demande de congé vous sera adressé automatiquement chaque début d'année en même temps que les sommes à déclarer à l'administration fiscale. Si tel n'est",
     TIMES, C7),
    (mesure!("48.00"), mesure!("531.83"),
     "pas le cas, vous pouvez le demander par courrier ou 24h/24h : sur notre site internet ou notre serveur vocal téléphonique.",
     TIMES, C7),
    (mesure!("48.00"), mesure!("540.95"),
     "La loi n°2004-801 du 6 août 2004 relative à la protection des personnes physiques à l'égard des traitements  de données à caractère personnel s'applique aux",
     TIMES, C7),
    (mesure!("48.00"), mesure!("550.07"),
     "informations portées sur ce certificat. Elle garantit un droit d'accès et de rectification auprès du service Information des Intermittents.",
     TIMES, C7),
    (mesure!("48.00"), mesure!("579.84"), "N° SIRET", TIMES, C13),
    (mesure!("253.92"), mesure!("579.84"), "COMPTE", TIMES, C13),
    (mesure!("431.04"), mesure!("579.84"), "N° CE", TIMES, C13),
    (mesure!("54.96"), mesure!("614.87"), "NIR", TIMES, C13),
    (mesure!("58.08"), mesure!("633.36"), "NOM DE NAISSANCE", TIMES, C7),
    (mesure!("58.08"), mesure!("643.44"), "NOM D'USAGE", TIMES, C7),
    (mesure!("57.84"), mesure!("653.28"), "EMPLOI", TIMES, C7),
    (mesure!("57.84"), mesure!("663.36"), "CADRE", TIMES, C7),
    (mesure!("318.96"), mesure!("633.36"), "PRENOM", TIMES, C7),
    (mesure!("318.96"), mesure!("643.44"), "PSEUDONYME", TIMES, C7),
    (mesure!("157.44"), mesure!("683.28"), " DATES DE TRAVAIL", TIMES, C10),
    (mesure!("396.96"), mesure!("683.28"), "    NB JOURS OU CACHETS", TIMES, C10),
    (mesure!("51.84"), mesure!("704.88"), "DEBUT", TIMES, C13),
    (mesure!("234.96"), mesure!("704.88"), "FIN", TIMES, C13),
    (mesure!("70.80"), mesure!("737.76"), "BASE CONGE", TIMES, C13),
    (mesure!("72.00"), mesure!("747.36"), "Arrondie à l'euro le plus proche", TIMES, C7),
    (mesure!("318.96"), mesure!("737.76"), "SALAIRE BRUT", TIMES, C13),
    (mesure!("318.96"), mesure!("747.36"), "Arrondi à l'euro le plus proche", TIMES, C7),
    (mesure!("354.96"), mesure!("759.12"), "Date :", TIMES, C10),
    (mesure!("354.00"), mesure!("771.12"), "Nom du signataire", TIMES, C10),
    (mesure!("354.96"), mesure!("782.16"), "Signature", TIMES, C10),
];

/// Les reperes d'angle, les traits de pliage et les filets : (x1, y1, x2, y2, epaisseur).
#[rustfmt::skip]
const TRAITS: &[(Mesure, Mesure, Mesure, Mesure, Mesure)] = &[
    (mesure!("40.80"), mesure!("419.28"), mesure!("63.84"), mesure!("419.28"), mesure!("3.12")),
    (mesure!("42.48"), mesure!("441.84"), mesure!("42.48"), mesure!("418.80"), mesure!("3.12")),
    (mesure!("530.88"), mesure!("419.28"), mesure!("553.92"), mesure!("419.28"), mesure!("3.12")),
    (mesure!("552.48"), mesure!("440.88"), mesure!("552.48"), mesure!("417.84"), mesure!("3.12")),
    (mesure!("40.80"), mesure!("800.40"), mesure!("63.84"), mesure!("800.40"), mesure!("3.12")),
    (mesure!("42.48"), mesure!("801.84"), mesure!("42.48"), mesure!("778.80"), mesure!("3.12")),
    (mesure!("528.96"), mesure!("800.40"), mesure!("552.00"), mesure!("800.40"), mesure!("3.12")),
    (mesure!("551.28"), mesure!("801.84"), mesure!("551.28"), mesure!("778.80"), mesure!("3.12")),
    (mesure!("18.96"), mesure!("279.84"), mesure!("38.88"), mesure!("279.84"), mesure!("0.24")),
    (mesure!("554.88"), mesure!("279.84"), mesure!("574.80"), mesure!("279.84"), mesure!("0.24")),
    (mesure!("48.96"), mesure!("678.96"), mesure!("148.80"), mesure!("678.96"), mesure!("0.24")),
    (mesure!("258.96"), mesure!("678.96"), mesure!("358.80"), mesure!("678.96"), mesure!("0.24")),
];

/// La position de chaque valeur remplie : (champ, x, ligne de base, police, corps).
#[rustfmt::skip]
const CASES: &[(&str, Mesure, Mesure, &str, Mesure)] = &[
    ("dest_nom",       mesure!("322.80"), mesure!("157.20"), TIMES_GRAS, C10),
    ("dest_adresse",   mesure!("322.80"), mesure!("173.28"), TIMES, C10),
    ("dest_commune",   mesure!("322.80"), mesure!("189.12"), TIMES, C10),
    ("dest_pays",      mesure!("322.80"), mesure!("221.28"), TIMES, C10),
    ("siret",          mesure!("123.60"), mesure!("579.60"), COURIER, C13),
    ("compte",         mesure!("338.40"), mesure!("579.60"), COURIER, C13),
    ("num_ce",         mesure!("503.52"), mesure!("579.60"), COURIER, C13),
    ("nir",            mesure!("112.80"), mesure!("614.64"), COURIER, C13),
    ("raison_sociale", mesure!("318.96"), mesure!("614.64"), COURIER, C13),
    ("nom_naissance",  mesure!("174.00"), mesure!("633.36"), TIMES, C7),
    ("nom_usage",      mesure!("174.00"), mesure!("643.44"), TIMES, C7),
    ("emploi",         mesure!("174.00"), mesure!("653.28"), TIMES, C7),
    ("cadre",          mesure!("174.00"), mesure!("663.36"), TIMES, C7),
    ("prenom",         mesure!("390.00"), mesure!("633.36"), TIMES, C7),
    ("pseudonyme",     mesure!("390.00"), mesure!("643.44"), TIMES, C7),
    ("debut",          mesure!("126.00"), mesure!("704.64"), COURIER, C13),
    ("fin",            mesure!("266.88"), mesure!("704.64"), COURIER, C13),
    ("nb_cachets",     mesure!("457.44"), mesure!("704.64"), COURIER, C13),
    ("base_conge",     mesure!("248.64"), mesure!("737.52"), COURIER, C13),
    ("salaire_brut",   mesure!("470.64"), mesure!("737.52"), COURIER, C13),
    ("date",           mesure!("441.84"), mesure!("758.16"), COURIER, C10),
    ("signataire",     mesure!("441.84"), mesure!("771.12"), COURIER, C10),
    ("agrement",       mesure!("105.12"), mesure!("781.68"), TIMES, C10),
];

/// Le bord droit a ne pas depasser, quand la case a un voisin.
const LIMITES: &[(&str, Mesure)] = &[
    ("siret", mesure!("253.92")),
    ("compte", mesure!("431.04")),
    ("num_ce", mesure!("549.00")),
    ("nir", mesure!("318.96")),
    ("raison_sociale", mesure!("549.00")),
    ("nom_naissance", mesure!("318.96")),
    ("nom_usage", mesure!("318.96")),
    ("emploi", mesure!("318.96")),
    ("cadre", mesure!("318.96")),
    ("prenom", mesure!("549.00")),
    ("pseudonyme", mesure!("549.00")),
    ("debut", mesure!("234.96")),
    ("fin", mesure!("396.96")),
    ("nb_cachets", mesure!("549.00")),
    ("base_conge", mesure!("318.96")),
    ("salaire_brut", mesure!("549.00")),
    ("date", mesure!("549.00")),
    ("signataire", mesure!("549.00")),
];

const RESPIRATION: Mesure = mesure!("3");
const NOIR: &str = "#000000";

// ----------------------------------------------------- decoupage au 31 mars

/// LE CONTRAT QU'UN CERTIFICAT COUVRE, lu dans les paies validees de chacun de ses mois, sans recalcul. « Le certificat
/// d'emploi est remis au salarié à l'issue de son contrat de travail », et son salaire est « la rémunération brute versée
/// au salarié au titre du contrat de travail effectué » (Audiens, « Congés et spectacles employeur - Mode d'emploi »,
/// article 4 du reglement du regime, `atelier/reference/sources/audiens-dsn/audiens-conges-spectacles-mode-emploi-
/// employeur-20261030.txt`, l. 187-192) : un certificat pour le contrat entier (deux s'il passe le 31 mars), qui somme
/// ses mois. `engagement` : celui de son dernier mois (ses bornes, son numero, sa nature, son taux de cachet) ;
/// `mois_payes` : chacun de ses mois payes, dans l'ordre (`routes::dossier_salarie::paie_du_contrat_entier`).
#[derive(Debug, Clone)]
pub struct ContratDuCertificat {
    pub engagement: Engagement,
    pub salarie: droit::fiche::FicheSalarie,
    pub mois_payes: Vec<MoisPaye>,
}

/// Un mois paye d'un contrat, tel que sa paie validee le porte : son dernier jour, ses dates travaillees, ses cachets,
/// ses jours, ses heures, son brut et sa base conge (l'assiette des Conges Spectacles de la paie, `Assiette::BrutCs` :
/// le brut de ses rubriques, dans la limite du plafond de la convention quand la compagnie l'applique).
#[derive(Debug, Clone)]
pub struct MoisPaye {
    pub fin: Jour,
    pub dates_travail: Vec<Jour>,
    pub cachets: Cachets,
    pub jours: Jours,
    pub heures: Option<Heures>,
    pub brut: Montant,
    pub base_conge: Montant,
}

/// L'assiette des Conges Spectacles d'une paie (ses `bases`) : le calcul la pose toujours ; absente, la paie ne se lit pas.
fn base_conge_de(bases: &std::collections::BTreeMap<droit::assiette::Assiette, engagement::calcul::BaseDeCotisation>) -> R<Montant> {
    let a = droit::assiette::Assiette::BrutCs;
    Ok(bases.get(&a).ok_or_else(|| socle::echec::paie_illisible(a.nom()))?.en_euros(a)?.au_centime())
}

/// LE BRUT ET LA BASE CONGE DES RAPPELS DE SALAIRE DE CE CONTRAT VERSES AVEC UNE PAIE (`engagement::rappel::RappelCotise`,
/// ceux dont le contrat est celui de la paie) : de la « rémunération brute versée au salarié au titre du contrat » (meme
/// texte, l. 187-192), que la DSN declare aussi en base Conges Spectacles. Un rappel d'un autre contrat n'est pas de
/// celui-ci. Une assiette que le rappel ne change pas n'y ajoute rien.
fn des_rappels(rappels: &[engagement::rappel::RappelCotise]) -> R<(Montant, Montant)> {
    somme_des_rappels(rappels.iter().filter(|r| r.contrat.is_none()))
}

fn somme_des_rappels<'a>(rappels: impl Iterator<Item = &'a engagement::rappel::RappelCotise>) -> R<(Montant, Montant)> {
    let a = droit::assiette::Assiette::BrutCs;
    let mut brut = Montant::ZERO;
    let mut base = Montant::ZERO;
    for r in rappels {
        brut += r.brut.au_centime();
        if let Some(b) = r.bases.get(&a) {
            base += b.en_euros(a)?.au_centime();
        }
    }
    Ok((brut, base))
}

impl MoisPaye {
    /// Le mois que la paie `p` paie, ses rappels de salaire du contrat compris : ce que la paie porte, rien ne se
    /// recalcule.
    pub fn de(p: &engagement::calcul::Paie) -> R<MoisPaye> {
        let e = &p.engagement;
        let (brut, base) = des_rappels(&p.rappels)?;
        Ok(MoisPaye { fin: e.fin_mois(), dates_travail: e.dates_travail.clone(), cachets: e.cachets, jours: e.jours, heures: e.heures, brut: p.brut.au_centime() + brut, base_conge: base_conge_de(&p.bases)? + base })
    }

    /// Le mois d'une paie validee, telle qu'elle est ecrite dans le fichier de son mois (`PaieEcrite::paie`), ses rappels
    /// de salaire du contrat compris.
    pub fn de_la_paie_ecrite<A>(p: &engagement::paie_ecrite::FormeDePaie<A>) -> R<MoisPaye> {
        let e = &p.engagement;
        let (brut, base) = des_rappels(&p.rappels)?;
        Ok(MoisPaye { fin: e.mois.dernier_jour(), dates_travail: e.dates_travail.clone(), cachets: e.cachets, jours: e.jours, heures: e.heures, brut: p.brut.au_centime() + brut, base_conge: base_conge_de(&p.bases)? + base })
    }

    /// LES RAPPELS DE SALAIRE DU CONTRAT `numero` QU'UNE PAIE D'UN AUTRE CONTRAT DU SALARIE VERSE CE MOIS
    /// (`RappelCotise::contrat`) : ils sont de la « rémunération brute versée au salarié au titre du contrat » `numero`
    /// (meme texte, l. 187-192), et s'ajoutent a ce mois de son certificat.
    pub fn avec_les_rappels_d_un_autre_contrat(&mut self, rappels: &[engagement::rappel::RappelCotise], numero: &engagement::numeros::NumeroContrat) -> R<()> {
        let (brut, base) = somme_des_rappels(rappels.iter().filter(|r| r.contrat.as_ref() == Some(numero)))?;
        self.brut += brut;
        self.base_conge += base;
        Ok(())
    }
}

impl ContratDuCertificat {
    /// Ses dates, du debut a la fin : un contrat sans fin n'a pas de certificat.
    fn periode(&self) -> R<Periode> {
        self.engagement.contrat().fermee().ok_or_else(|| socle::refus!("un contrat sans fin n'a pas de certificat"))
    }

    /// Le brut du contrat entier : la somme du brut de ses mois.
    pub fn brut(&self) -> Montant {
        self.mois_payes.iter().fold(Montant::ZERO, |a, m| a + m.brut)
    }

    /// Sa base conge, la somme de celles de ses mois.
    pub fn base_conge(&self) -> Montant {
        self.mois_payes.iter().fold(Montant::ZERO, |a, m| a + m.base_conge)
    }
}

/// La base conge d'une part `brut` d'un contrat de brut `brut_du_contrat` et de base conge `base_du_contrat` : la base
/// entiere quand la part est le contrat ; sinon sa part au prorata du brut. Un contrat ne se coupe au 31 mars qu'a un
/// cachet par date travaillee (`decouper`) : chaque date paie le meme montant, et la limite du plafond, qui se compte par
/// jour travaille (C. trav. D. 7121-37), lui retire la meme part ; le prorata est donc la base de ces dates.
fn base_de_la_part(brut: Montant, brut_du_contrat: Montant, base_du_contrat: Montant) -> Montant {
    if brut == brut_du_contrat {
        return base_du_contrat;
    }
    // Un contrat sans brut n'a pas de base a repartir.
    if brut_du_contrat.est_nul() {
        return base_du_contrat;
    }
    base_du_contrat.prorata(brut, brut_du_contrat).au_centime()
}

/// Le contrat, tel qu'un refus le nomme : « FA1.26.13 », ou « sans numero ».
fn nomme(numero: Option<&engagement::numeros::NumeroContrat>) -> String {
    engagement::numeros::numero_dit(numero, "", "", "sans numéro")
}

/// Les 31 mars strictement traverses par un contrat.
fn bornes_31_mars(contrat: &Periode) -> Vec<Jour> {
    contrat
        .mois()
        .into_iter()
        .filter(|m| m.de_l_annee() == socle::mois::MoisDeLAnnee::MARS)
        .map(|m| m.dernier_jour())
        .filter(|b| contrat.contient(b) && *b != contrat.fin())
        .collect()
}

/// LE NOMBRE DU CERTIFICAT CONGES SPECTACLES : sa case « NB JOURS OU CACHETS », une seule colonne pour l'un ou l'autre
/// (les certificats de la caisse) ; les cachets d'un contrat qui en paie, sinon ses jours.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NombreDuCertificat {
    Cachets(Cachets),
    Jours(Jours),
}

impl NombreDuCertificat {
    /// Celui d'un contrat de `cachets` et `jours` : ses cachets s'il en a, sinon ses jours.
    pub fn de(cachets: Cachets, jours: Jours) -> NombreDuCertificat {
        match cachets.est_nul() {
            false => NombreDuCertificat::Cachets(cachets),
            true => NombreDuCertificat::Jours(jours),
        }
    }

    /// Est-il nul ?
    pub fn est_nul(self) -> bool {
        match self {
            NombreDuCertificat::Cachets(c) => c.est_nul(),
            NombreDuCertificat::Jours(j) => j.est_nul(),
        }
    }

    /// Tel que sa case l'imprime (`2`).
    pub fn dit(self) -> String {
        match self {
            NombreDuCertificat::Cachets(c) => dit(c),
            NombreDuCertificat::Jours(j) => dit(j),
        }
    }
}

/// `decouper` : un contrat -> une ou plusieurs periodes de certificat, chacune avec ses dates travaillees et son
/// nombre.
pub fn decouper(c: &ContratDuCertificat) -> R<Vec<(Periode, Vec<Jour>, NombreDuCertificat)>> {
    let periode = c.periode()?;
    if c.engagement.nat()?.mensuelle() {
        return Ok(periodes_au_mois(periode, &c.mois_payes)?.into_iter().map(|(p, _)| p).collect());
    }
    // Les cachets, les jours et les heures du contrat entier sont la somme de ceux de chacun de ses mois.
    let mois = &c.mois_payes;
    let mut dates: Vec<Jour> = mois.iter().flat_map(|m| m.dates_travail.iter().copied()).collect();
    dates.sort();
    dates.dedup();
    let cachets = mois.iter().map(|m| m.cachets).sum::<Cachets>();
    let jours = mois.iter().map(|m| m.jours).sum::<Jours>();
    let heures = mois.iter().filter_map(|m| m.heures).reduce(|a, b| a + b);
    au_31_mars(periode, &dates, cachets, jours, heures, c.engagement.numero.as_ref())
}

/// Le contrat a l'activite de `periode`, aux dates travaillees `dates`, qui compte `cachets`, `jours` et `heures`, coupe
/// au 31 mars : une periode de certificat par exercice des conges, chacune avec ses dates et son nombre.
fn au_31_mars(periode: Periode, dates_travail: &[Jour], cachets: Cachets, jours: Jours, heures: Option<Heures>, numero: Option<&engagement::numeros::NumeroContrat>) -> R<Vec<(Periode, Vec<Jour>, NombreDuCertificat)>> {
    let bornes = bornes_31_mars(&periode);
    if bornes.is_empty() {
        return Ok(vec![(periode, dates_travail.to_vec(), NombreDuCertificat::de(cachets, jours))]);
    }
    if let Some(h) = heures.filter(|h| !h.est_nul()) {
        return Err(erreur(
            Classe::Illisible,
            socle::mots!(
                "Contrat {} à cheval sur le 31 mars ET porteur d'heures ({} h) : les heures ne sont pas datées, le moteur ne sait pas les répartir entre les deux périodes de congés. Scinder le contrat en deux engagements dans le fichier de paie.",
                nomme(numero),
                socle::grandeurs::ecrit::texte::dit(courte(h))
            ),
        ));
    }
    let n = dates_travail.len();
    if cachets != Cachets::de_dates(n) || jours != Jours::de_dates(n) {
        return Err(erreur(
            Classe::Illisible,
            socle::mots!(
                "Contrat {} à cheval sur le 31 mars : cachets déclarés {}, jours déclarés {}, dates travaillées {}. La répartition entre les deux périodes de congés serait arbitraire. Scinder le contrat en deux engagements dans le fichier de paie.",
                nomme(numero),
                dit(cachets),
                dit(jours),
                n
            ),
        ));
    }
    let mut periodes = Vec::new();
    let mut debut = periode.debut();
    let mut tous = bornes;
    tous.push(periode.fin());
    for borne in tous {
        let p = Periode::du_au(debut, borne)?;
        let dates: Vec<Jour> = dates_travail.iter().copied().filter(|x| p.contient(x)).collect();
        // Un cachet et un jour par date travaillee (verifie plus haut).
        let nb = NombreDuCertificat::de(Cachets::de_dates(dates.len()), Jours::de_dates(dates.len()));
        periodes.push((p, dates, nb));
        debut = borne.apres(socle::date::Duree::jours(1))?;
    }
    Ok(periodes)
}

// -------------------------------------------------------------- le certificat

#[derive(Debug, Clone)]
pub struct Certificat {
    /// Aucun : un aperçu, qui n'en prend pas.
    pub numero: Option<NumeroDeCertificat>,
    pub periode: Periode,
    pub nb_jours_ou_cachets: NombreDuCertificat,
    pub brut: Montant,
    pub base: Montant,
    pub emission: Jour,
}

/// `certificats` : les certificats dus au titre d'une paie, dans l'ordre des periodes ; sans premier numero, des apercus.
pub fn certificats(paie: &ContratDuCertificat, premier_numero: Option<NumeroDeCertificat>) -> R<Vec<Certificat>> {
    let e = &paie.engagement;
    let numeros = std::iter::successors(Some(premier_numero), |n| Some(n.map(NumeroDeCertificat::suivant)));
    if e.nat()?.mensuelle() {
        let mut out = Vec::new();
        for (numero, ((periode, _dates, nb), (brut, base))) in numeros.zip(periodes_au_mois(paie.periode()?, &paie.mois_payes)?) {
            out.push(Certificat {
                numero,
                periode,
                nb_jours_ou_cachets: nb,
                brut,
                base,
                emission: periode.fin(),
            });
        }
        return Ok(out);
    }
    let parts = decouper(paie)?;
    let brut_du_contrat = paie.brut();
    let base_du_contrat = paie.base_conge();
    let mut out = Vec::new();
    for (numero, (periode, dates, nb)) in numeros.zip(&parts) {
        let brut = if parts.len() == 1 {
            brut_du_contrat
        } else {
            match e.taux_cachet {
                // Un contrat a cheval sur le 31 mars : un cachet par date travaillee de la periode (`decouper`).
                Some(t) => courte(t).fois(dates.len()),
                // Aucun cachet ni jour dans la periode : rien a repartir, quel que soit le taux.
                None if nb.est_nul() => Montant::ZERO,
                None => {
                    return Err(erreur(
                        Classe::Illisible,
                        socle::mots!(
                            "Contrat {0} à cheval sur le 31 mars : du {2} au {3}, il compte des cachets ({1}), et aucun taux de cachet n'est écrit : le brut de chaque période de congés ne se répartit pas sans lui, et le logiciel ne l'invente pas. Écrire le taux sur la ligne de cachet de l'engagement.",
                            nomme(e.numero.as_ref()),
                            nb.dit(),
                            periode.debut().jj_mm_aaaa(),
                            periode.fin().jj_mm_aaaa()
                        ),
                    ))
                }
            }
        };
        out.push(Certificat {
            numero,
            periode: *periode,
            nb_jours_ou_cachets: *nb,
            brut,
            base: base_de_la_part(brut, brut_du_contrat, base_du_contrat),
            emission: periode.fin(),
        });
    }
    if parts.len() > 1 {
        let total = out.iter().fold(Montant::ZERO, |a, c| a + c.brut);
        if total != brut_du_contrat {
            let qui = match &e.numero {
                Some(n) => n.to_string(),
                None => paie.salarie.nom.ecrite(&paie.salarie, droit::fiche::CaseSalarie::Nom).map(str::to_string)?,
            };
            return Err(erreur(
                Classe::Illisible,
                socle::mots!(
                    "Découpage au 31 mars incohérent pour {} : {} répartis pour un brut de {}.",
                    qui, socle::texte::euros(total), socle::texte::euros(brut_du_contrat)
                ),
            ));
        }
    }
    Ok(out)
}


/// Les periodes d'un contrat paye au mois, et leur brut et leur base conge. « Pour les activites en cours au 31 mars, l'employeur etablit
/// deux certificats d'emploi » (Audiens, « Conges et spectacles employeur - Mode d'emploi », article 4 du reglement du
/// regime, `atelier/reference/sources/audiens-dsn/audiens-conges-spectacles-mode-emploi-employeur-20261030.txt`,
/// l. 201-206) : le 31 mars finit un mois, et chaque periode porte les jours travailles et le brut des mois qu'elle
/// couvre, sans repartition.
fn periodes_au_mois(periode: Periode, mois_payes: &[MoisPaye]) -> R<Vec<((Periode, Vec<Jour>, NombreDuCertificat), (Montant, Montant))>> {
    let fin = periode.fin();
    let mut bornes = bornes_31_mars(&periode);
    bornes.push(fin);
    let mut out = Vec::new();
    let mut debut = periode.debut();
    for borne in bornes {
        let couverts: Vec<&MoisPaye> = mois_payes.iter().filter(|m| debut <= m.fin && (m.fin <= borne || borne == fin)).collect();
        let jours = NombreDuCertificat::Jours(couverts.iter().map(|m| m.jours).sum::<Jours>());
        let somme = |f: fn(&MoisPaye) -> Montant| couverts.iter().fold(Montant::ZERO, |a, m| a + f(m));
        out.push(((Periode::du_au(debut, borne)?, Vec::new(), jours), (somme(|m| m.brut), somme(|m| m.base_conge))));
        debut = borne.apres(socle::date::Duree::jours(1))?;
    }
    Ok(out)
}

// --------------------------------------------------------------------- rendu

/// 12345678900017 -> '123456789 00017'.
fn siret_espace(siret: &str) -> String {
    let s = siret.to_string();
    let c: Vec<char> = s.chars().collect();
    if c.len() == 14 {
        format!("{} {}", c[..9].iter().collect::<String>(), c[9..].iter().collect::<String>())
    } else {
        s
    }
}

/// `valeurs` : ce qui va dans chaque case, dans l'ordre du formulaire.
fn valeurs(c: &Certificat, p: &ContratDuCertificat, ent: &ChampsEntreprise) -> R<Vec<(&'static str, String)>> {
    let s = &p.salarie;
    let sig = ent.signataire.exigee(&ent, droit::fiche::CaseEntreprise::Signataire)?;

    let adresse_defaut = s.adresse.ecrite(&s, droit::fiche::CaseSalarie::Adresse).map(str::to_string)?;
    // La forme lisible quand la fiche la porte, la forme declaree sinon.
    let lisible = |c: &Option<String>, declaree: String| match c {
        Some(l) => l.clone(),
        None => declaree,
    };
    // En France, le code postal, la commune et « France » ; a l'etranger, le code de distribution, la localite si la
    // fiche la dit, et le pays.
    let (commune, pays) = match s.residence()? {
        droit::fiche::Residence::EnFrance { code_postal } => {
            let commune_defaut = s.commune.ecrite(&s, droit::fiche::CaseSalarie::Commune).map(str::to_string)?;
            (format!("{} {}", code_postal, lisible(&s.commune_affichage, commune_defaut)), "France".to_string())
        }
        droit::fiche::Residence::ALEtranger(r) => {
            let code = r.code_distribution.as_ref().ok_or_else(|| s.sans_code_de_distribution())?;
            let localite = s.commune_affichage.as_deref().filter(|t| !t.trim().is_empty()).or(s.commune.as_deref().filter(|t| !t.trim().is_empty()));
            let ligne = [Some(code.to_string()), localite.map(str::to_string)].into_iter().flatten().collect::<Vec<_>>().join(" ");
            (ligne, r.pays.nom()?)
        }
    };
    let mut out: Vec<(&'static str, String)> = Vec::new();
    out.push(("dest_nom", format!("{} {}", s.prenom.ecrite(&s, droit::fiche::CaseSalarie::Prenom).map(str::to_string)?, s.nom.ecrite(&s, droit::fiche::CaseSalarie::Nom).map(str::to_string)?)));
    out.push(("dest_adresse", lisible(&s.adresse_affichage, adresse_defaut)));
    out.push(("dest_commune", commune));
    out.push(("dest_pays", pays));
    out.push(("siret", siret_espace(&ent.siret.ecrite(&ent, droit::fiche::CaseEntreprise::Siret).map(str::to_string)?)));
    out.push(("compte", ent.congesspectacles_adherent.ecrite(&ent, droit::fiche::CaseEntreprise::CongesspectaclesAdherent).map(str::to_string)?));
    out.push((
        "num_ce",
        match c.numero {
            Some(n) => n.to_string(),
            None => "aperçu".to_string(),
        },
    ));
    if let Some(nir) = s.nir.portee() {
        out.push((
            "nir",
            match s.nir_cle.portee() {
                Some(cle) => format!("{} {}", nir, cle),
                None => nir.to_string(),
            },
        ));
    }
    out.push(("raison_sociale", ent.raison_sociale.ecrite(&ent, droit::fiche::CaseEntreprise::RaisonSociale).map(str::to_string)?));
    out.push(("nom_naissance", s.nom.ecrite(&s, droit::fiche::CaseSalarie::Nom).map(str::to_string)?));
    // Le nom d'usage de la fiche quand elle le dit (celui que la DSN declare, S21.G00.30.003) ; sinon le nom declare, que
    // le modele du certificat de la caisse repete quand il n'y en a pas d'autre.
    let usage = match s.nom_usage.remplie() {
        Some(u) => u.to_string(),
        None => s.nom.ecrite(&s, droit::fiche::CaseSalarie::Nom).map(str::to_string)?,
    };
    out.push(("nom_usage", usage));
    out.push(("emploi", s.emploi.ecrite(&s, droit::fiche::CaseSalarie::Emploi).map(str::to_string)?));
    // Le modele du certificat de la caisse porte la zone « cadre » ; la lire comme le statut de retraite complementaire
    // (S21.G00.40.003 cadre, `bareme::est_cadre`) est une INFERENCE : la seule notion de cadre des textes deposes (fiche
    // DSN Audiens).
    out.push(("cadre", if droit::bareme::est_cadre(s) { "OUI" } else { "NON" }.to_string()));
    out.push(("prenom", s.prenom.ecrite(&s, droit::fiche::CaseSalarie::Prenom).map(str::to_string)?));
    if let Some(p) = s.pseudonyme.portee() {
        out.push(("pseudonyme", p.to_string()));
    }
    out.push(("debut", c.periode.debut().cases().join(" ")));
    out.push(("fin", c.periode.fin().cases().join(" ")));
    out.push(("nb_cachets", c.nb_jours_ou_cachets.dit()));
    // Le certificat ecrit ses montants a l'euro le plus proche (`Montant::a_l_euro`).
    out.push(("base_conge", dit(c.base.a_l_euro())));
    out.push(("salaire_brut", dit(c.brut.a_l_euro())));
    let e = c.emission;
    out.push(("date", e.jj_mm_aa()));
    out.push(("signataire", sig.nom.ecrite(&droit::fiche::LeSignataire, droit::fiche::CaseSignataire::Nom).map(str::to_string)?));
    out.push((
        "agrement",
        "N° d'agrément :".to_string(),
    ));
    Ok(out)
}

fn largeur_max(champ: &str, x: Mesure) -> Option<Mesure> {
    LIMITES.iter().find(|(c, _)| *c == champ).map(|(_, limite)| *limite - RESPIRATION - x)
}

fn texte_fixe(x: Mesure, y: Mesure, texte: &str, police: &str, corps: Mesure, largeur: Option<Mesure>) -> pdf::Bloc {
    let (nom, gras) = match police {
        TIMES => (pdf::PoliceFixe::Times, false),
        TIMES_GRAS => (pdf::PoliceFixe::Times, true),
        _ => (pdf::PoliceFixe::Courier, false),
    };
    pdf::Bloc::TexteFixe(pdf::TexteFixe {
        texte: texte.to_string(),
        x,
        y,
        taille: Some(corps),
        police: nom,
        gras,
        couleur: Some(NOIR.to_string()),
        alignement: pdf::Alignement::Gauche,
        largeur_max: largeur,
    })
}

fn blocs_certificat(c: &Certificat, p: &ContratDuCertificat, ent: &EntrepriseDuDocument) -> R<Vec<pdf::Bloc>> {
    let mut blocs: Vec<pdf::Bloc> = TRAITS
        .iter()
        .map(|(x0, y0, x1, y1, ep)| {
            pdf::Bloc::Trait(pdf::Trait {
                x1: *x0,
                y1: *y0,
                x2: *x1,
                y2: *y1,
                epaisseur: *ep,
                couleur: NOIR.to_string(),
            })
        })
        .collect();
    for (x, y, texte, police, corps) in FOND {
        blocs.push(texte_fixe(*x, *y, texte, police, *corps, None));
    }
    for (champ, texte) in valeurs(c, p, ent)? {
        if !texte.is_empty() {
            let (_, x, y, police, corps) = CASES.iter().find(|(n, ..)| *n == champ).expect("case connue");
            blocs.push(texte_fixe(*x, *y, &texte, police, *corps, largeur_max(champ, *x)));
        }
    }
    if let Some(signature) = identite_de(&ent.gabarits, "signature")? {
        let (x0, y0, x1, y1) = SIGNATURE_CADRE;
        let svg = signature.extension().is_some_and(|e| e.to_string_lossy().eq_ignore_ascii_case("svg"));
        blocs.push(pdf::Bloc::ImageFixe(pdf::ImageFixe {
            chemin: chemin_net(&signature),
            x: x0,
            y: y0,
            largeur: x1 - x0,
            hauteur: y1 - y0,
            centree: !svg,
        }));
    }
    Ok(blocs)
}

/// `description` : un document par page, sans marge ; chaque texte dit son corps et sa couleur, la police n'en est que
/// la base (10 pt, interligne 1,25, noir).
pub fn description(certs: &[(Certificat, &ContratDuCertificat)], ent: &EntrepriseDuDocument) -> R<pdf::Description> {
    let mut documents = Vec::new();
    for (c, p) in certs {
        documents.push(pdf::Document::Blocs(blocs_certificat(c, p, ent)?));
    }
    let nulle = pdf::Mesure::ZERO;
    Ok(pdf::Description {
        format: FORMAT,
        page: Some(pdf::Page {
            largeur: mesure!("595.22"),
            hauteur: mesure!("842"),
            marges: pdf::Marges { haut: nulle, droite: nulle, bas: nulle, gauche: nulle },
        }),
        police: Some(pdf::Police {
            taille: mesure!("10"),
            interligne: mesure!("1.25"),
            couleur: NOIR.to_string(),
        }),
        style: None,
        logo: None,
        titre: Some("Certificats d'emploi Congés Spectacles".to_string()),
        documents,
        entete_page: None,
        pied_page: None,
    })
}

/// La description du PDF : chaque paie vient avec le N CE qui EST le sien ; aucun : un aperçu.
pub fn description_des_contrats(paires: &[(&ContratDuCertificat, Option<NumeroDeCertificat>)], ent: &EntrepriseDuDocument) -> R<pdf::Description> {
    if ent.congesspectacles_adherent.remplie().is_none() {
        return Err(droit::fiche::CaseARemplir::de_l_entreprise(droit::fiche::CaseEntreprise::CongesspectaclesAdherent)
            .refus(Classe::Manque, socle::mots!("Il manque le numéro d'adhérent Congés Spectacles de la compagnie.")));
    }
    let mut tous: Vec<(Certificat, &ContratDuCertificat)> = Vec::new();
    for (p, premier) in paires {
        for c in certificats(p, *premier)? {
            tous.push((c, p));
        }
    }
    description(&tous, ent)
}

/// `recapitulatif` : le meme contenu en texte, ce qui va etre imprime et sous quels numeros (la trace des N CE
/// consommes).
pub fn recapitulatif(paires: &[(&ContratDuCertificat, Option<NumeroDeCertificat>)], ent: &ChampsEntreprise) -> R<String> {
    let adherent = ent.congesspectacles_adherent.ecrite(ent, droit::fiche::CaseEntreprise::CongesspectaclesAdherent)?.to_string();
    let mut lignes = vec!["Certificats d'emploi Congés Spectacles".to_string(), format!("Compte (adhérent Audiens) : {}", adherent), "-".repeat(76)];
    for (p, premier) in paires {
        for c in certificats(p, *premier)? {
            let nom = format!(
                "{} {}",
                p.salarie.nom.ecrite(&p.salarie, droit::fiche::CaseSalarie::Nom).map(str::to_string)?,
                p.salarie.prenom_affichage.ecrite(&p.salarie, droit::fiche::CaseSalarie::PrenomAffichage).map(str::to_string)?
            );
            lignes.push(format!(
                "  N CE {:<6} {:<22} {} -> {}  {:>2} jour(s)/cachet(s)  brut {:>5}  base {:>5}",
                c.numero.ok_or_else(|| socle::refus!("{} : un certificat sans numéro ne va pas au récapitulatif.", nom))?,
                nom,
                c.periode.debut().jj_mm_aaaa(),
                c.periode.fin().jj_mm_aaaa(),
                c.nb_jours_ou_cachets.dit(),
                dit(c.brut.a_l_euro()),
                dit(c.base.a_l_euro())
            ));
        }
    }
    lignes.push("-".repeat(76));
    lignes.push("À remettre au salarié à la fin de son contrat. Rien à envoyer à".to_string());
    lignes.push("Audiens : la cotisation part déjà par la DSN (S21.G00.78 type 27).".to_string());
    Ok(lignes.join("\n") + "\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Le jour que le test ecrit (`AAAA-MM-JJ`), lu par sa forme.
    fn j(ecrit: &str) -> Jour {
        socle::forme::lire_texte(&format!("\"{}\"", ecrit), "le jour du test").unwrap()
    }

    fn decouper(periode: Periode, dates: Vec<Jour>, cachets: usize, jours: usize, heures: Option<Heures>) -> R<Vec<(Periode, Vec<Jour>, NombreDuCertificat)>> {
        au_31_mars(periode, &dates, Cachets::de_dates(cachets), Jours::de_dates(jours), heures, engagement::numeros::NumeroContrat::lire("FA1.26.01").ok().as_ref())
    }

    /// L'exercice des conges va du 1er avril au 31 mars
    /// (`atelier/reference/sources/audiens-dsn/audiens-declarer-payer-conges-spectacles-20261020.md`, l. 15).
    #[test]
    fn un_contrat_a_cheval_se_coupe_au_31_mars() {
        let dates = vec![j("2026-03-30"), j("2026-03-31"), j("2026-04-01")];
        let p = decouper(Periode::du_au(j("2026-03-30"), j("2026-04-01")).unwrap(), dates, 3, 3, None).unwrap();
        assert_eq!(p.len(), 2);
        assert_eq!((p[0].0.fin(), p[1].0.debut()), (j("2026-03-31"), j("2026-04-01")));
        assert_eq!((p[0].2, p[1].2), (NombreDuCertificat::Cachets(Cachets::de_dates(2)), NombreDuCertificat::Cachets(Cachets::de_dates(1))));
    }

    #[test]
    fn des_heures_sur_le_31_mars_refusent() {
        let r = decouper(Periode::du_au(j("2026-03-30"), j("2026-04-01")).unwrap(), vec![j("2026-03-30")], 1, 1, Some(Heures::fixes(6)));
        assert!(r.unwrap_err().phrase.contains("porteur d'heures (6.0 h)"));
    }
}
