//! Les documents : ce qu'un engagement validé fait imprimer, signer ou envoyer. Chacun se fabrique au moment où il part,
//! depuis les paies écrites de l'engagement validé (`engagement::etats`) ; aucun ne recalcule une paie.
#![forbid(unsafe_code)]

pub mod aer;
pub mod avenant;
pub mod bordereau;
pub mod bulletin;
pub mod cachet;
pub mod classeur;
pub mod conges_spectacles;
pub mod contrat;
pub mod contrat_ecrit;
pub mod ecritures_comptables;
pub mod etats_compta;
pub mod ecrire_documents;
pub mod etats_paie;
pub mod etats_personnel;
pub mod fabrique;
pub mod fin_de_contrat;
pub mod marqueurs;
pub mod motif_de_virement;
pub mod virement_sepa;
pub mod fiche_questionnaire;
pub mod fiche_recapitulative;
pub mod libelles_courts;
pub mod plan_comptable;
pub mod prelevement;
pub mod recapitulatif_accident;
pub mod tableaux_export;
pub mod sorties_du_mois;
pub mod taxe_sur_les_salaires;
pub mod validation_en_clair;

/// UNE IMAGE DE L'IDENTITE DE LA COMPAGNIE : sa signature, son cachet (le tampon), son logo. Une liste du logiciel,
/// dans l'ordre ou l'ecran les montre (`TOUTES`) ; elle s'ecrit par son nom (`signature`, `cachet`, `logo`), celui du
/// fichier pose (`gabarits/identite/<nom>.png`) et de la charge qui la designe : ce nom n'est ecrit qu'une fois (`nom`),
/// que l'ecriture, la lecture et la liste fermee prennent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SorteDImage {
    Signature,
    Cachet,
    Logo,
}

impl SorteDImage {
    pub const TOUTES: [SorteDImage; 3] = [SorteDImage::Signature, SorteDImage::Cachet, SorteDImage::Logo];

    /// Son nom.
    pub fn nom(self) -> &'static str {
        match self {
            SorteDImage::Signature => "signature",
            SorteDImage::Cachet => "cachet",
            SorteDImage::Logo => "logo",
        }
    }

    /// Celle de ce nom, si c'en est une.
    pub fn du_nom(nom: &str) -> Option<SorteDImage> {
        SorteDImage::TOUTES.into_iter().find(|s| s.nom() == nom)
    }
}

impl serde::Serialize for SorteDImage {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.nom())
    }
}

/// A la porte : un nom qui n'est pas celui d'une image se refuse.
impl<'de> serde::Deserialize<'de> for SorteDImage {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let nom = String::deserialize(d)?;
        SorteDImage::du_nom(&nom).ok_or_else(|| serde::de::Error::custom(socle::liste::pas_de_la_liste("Image", &nom, &SorteDImage::TOUTES.map(SorteDImage::nom))))
    }
}

/// LES IMAGES DE L'IDENTITE SONT UNE LISTE QU'UNE CHARGE NOMME (`quoi`), par leur nom.
impl socle::liste::ListeFermee for SorteDImage {
    const TOUTES: &'static [SorteDImage] = &SorteDImage::TOUTES;

    fn code(&self) -> socle::echec::R<String> {
        Ok(self.nom().to_string())
    }

    fn libelle(&self) -> socle::echec::R<&'static str> {
        Ok(match self {
            SorteDImage::Signature => "Signature",
            SorteDImage::Cachet => "Cachet",
            SorteDImage::Logo => "Logo",
        })
    }
}

impl SorteDImage {
    /// La plus grande largeur, en points, à laquelle un document l'imprime : ce qu'il faut de pixels, et pas plus
    /// (`fabrique_pdf::alleger`). Le logo : en tête des bulletins (`bulletin::LOGO_LARGEUR`), plus large qu'en tête
    /// des contrats (`fabrique_pdf::style_contrat::LOGO_LARGEUR`). La
    /// signature : dans le contrat (`fabrique_pdf::style_contrat::SIGNATURE_LARGEUR`), le certificat Congés Spectacles
    /// (`conges_spectacles`, son cadre) et l'AER (`aer::cadre_signature` dans la case du formulaire, `aer::CASE_SIGNATURE`).
    /// Le tampon : la case cachet de l'AER (`aer::CASE_CACHET`).
    pub fn largeur_imprimee(self) -> Mesure {
        match self {
            SorteDImage::Logo => bulletin::LOGO_LARGEUR,
            SorteDImage::Signature => {
                let aer = { let r = aer::cadre_signature([Mesure::ZERO, Mesure::ZERO, aer::CASE_SIGNATURE, Mesure::UN]); r[2] - r[0] };
                fabrique_pdf::style_contrat::SIGNATURE_LARGEUR.max(conges_spectacles::SIGNATURE_LARGEUR).max(aer)
            }
            SorteDImage::Cachet => aer::CASE_CACHET,
        }
    }
}

pub use fabrique_pdf::forme::Mesure;

/// LE MODE DE REMISE D'UNE PIECE REMISE AUX SALARIES : comment un contrat (ou un avenant), ou les documents d'un mois
/// (bulletin, certificat, attestation), sont partis : imprimes (remis en main propre), ou par courriel. Ecrite
/// `imprime`, `courriel`. Une ligne du journal des envois la dit si elle en a une (`envois::journal::Ligne::remise` : la
/// signature d'un contrat, l'envoi des documents) ; le journal des declarations la montre
/// (`etats_personnel::ActeDuJournal`).
///
/// Mode de remise d'une pièce remise aux salariés : comment un contrat (ou un avenant), ou les documents d'un mois
/// (bulletin, certificat, attestation), sont partis : imprimés (remis en main propre) ou par courriel ; écrit
/// `imprime`, `courriel`. Une ligne du journal des envois dit sa remise si elle en a une (`Ligne::remise` : une demande
/// de signature, un envoi de documents : leur `remise`) ; une DSN, une DPAE, un dossier, une demande de fiche n'en ont
/// pas, et la phrase d'un envoi (`resume`) dit leur acte (`mot_de_l_acte` : « envoyé »). Dit par une seule fonction, à
/// sa place (`mot_de_la_remise`, `PlaceDeLaRemise`) : « imprimé », « envoyé » dans une phrase, « imprimé », « envoyé à
/// la signature » dans le récit de ce qui est parti. `contrats_partis_par` ne lit que les lignes acceptées : un contrat
/// parti sans remise notée est parti par un courriel coupé en route (sa ligne n'est pas acceptée, elle a servi le
/// salarié), et se dit comme un courriel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ModeDeRemise {
    Imprime,
    Courriel,
}

/// LA SORTE D'UN ENVOI AU JOURNAL DES ENVOIS, telle que la ligne l'ecrit (`quoi` : `dsn`, `contrat-signature`...) :
/// `envois::journal::Ligne::acte` la dit ; le journal des declarations la montre (`etats_personnel::ActeDuJournal`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Acte {
    Dsn,
    Dpae,
    Documents,
    ContratSignature,
    ContratContresigne,
    RegularisationCasc,
    DossierSalarie,
    FicheDemande,
}

impl Acte {
    /// Son nom, tel que la ligne l'ecrit.
    pub fn nom(self) -> &'static str {
        match self {
            Acte::Dsn => "dsn",
            Acte::Dpae => "dpae",
            Acte::Documents => "documents",
            Acte::ContratSignature => "contrat-signature",
            Acte::ContratContresigne => "contrat-contresigne",
            Acte::RegularisationCasc => "regularisation-casc",
            Acte::DossierSalarie => "dossier-salarie",
            Acte::FicheDemande => "fiche-demande",
        }
    }
}

/// UNE SORTE DE PIECE DU DOSSIER D'UN SALARIE (`dossier-salarie`, `dossier-envoyer`) : une liste du logiciel, dans
/// l'ordre ou le dossier se lit (`TOUTES`, l'ordre du type). Elle s'ecrit par son mot (`bulletins`, `contrats-signes`…),
/// que la charge dit et que le journal des envois garde du dossier parti ; un autre mot se refuse a la lecture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum CategorieDeDocument {
    Bulletins,
    Contrats,
    ContratsSignes,
    CertificatsCs,
    Attestations,
    DocumentsFin,
    Recapitulatif,
}

impl CategorieDeDocument {
    /// Toutes, dans l'ordre ou le dossier se lit.
    pub const TOUTES: [CategorieDeDocument; 7] = [
        CategorieDeDocument::Bulletins,
        CategorieDeDocument::Contrats,
        CategorieDeDocument::ContratsSignes,
        CategorieDeDocument::CertificatsCs,
        CategorieDeDocument::Attestations,
        CategorieDeDocument::DocumentsFin,
        CategorieDeDocument::Recapitulatif,
    ];

    /// Son mot, tel que la charge et le journal l'ecrivent.
    pub fn texte(self) -> &'static str {
        match self {
            CategorieDeDocument::Bulletins => "bulletins",
            CategorieDeDocument::Contrats => "contrats",
            CategorieDeDocument::ContratsSignes => "contrats-signes",
            CategorieDeDocument::CertificatsCs => "certificats-cs",
            CategorieDeDocument::Attestations => "attestations",
            CategorieDeDocument::DocumentsFin => "documents-fin",
            CategorieDeDocument::Recapitulatif => "recapitulatif",
        }
    }

    /// Son libelle, tel que la page et le courriel du dossier le disent.
    pub fn libelle(self) -> &'static str {
        match self {
            CategorieDeDocument::Bulletins => "Bulletins de paie",
            CategorieDeDocument::Contrats => "Contrats",
            CategorieDeDocument::ContratsSignes => "Contrats signés",
            CategorieDeDocument::CertificatsCs => "Certificats Congés Spectacles",
            CategorieDeDocument::Attestations => "Attestations employeur (AER, AEM)",
            CategorieDeDocument::DocumentsFin => "Documents de fin de contrat",
            CategorieDeDocument::Recapitulatif => "Fiche récapitulative",
        }
    }
}

/// LES SORTES DU DOSSIER SONT UNE LISTE QU'UNE CHARGE NOMME (`categories`), par leur mot, avec leur libelle.
impl socle::liste::ListeFermee for CategorieDeDocument {
    const TOUTES: &'static [CategorieDeDocument] = &CategorieDeDocument::TOUTES;

    fn code(&self) -> socle::echec::R<String> {
        Ok(self.texte().to_string())
    }

    fn libelle(&self) -> socle::echec::R<&'static str> {
        Ok(CategorieDeDocument::libelle(*self))
    }
}

/// LES SORTES D'UNE PIECE PRODUITE, DECLAREES AVEC LEUR PREFIXE ET LEUR RANGEMENT ENSEMBLE, une ligne chacune : chaque
/// variante est dans `TOUTES`, une fois, et a son prefixe et son rangement, par construction. Une piece d'un mois a son
/// type (`PieceDuMois`, son dossier dit sans condition), une piece gardee aussi (une sorte d'un mois rangee ailleurs).
macro_rules! sortes_de_pieces_produites {
    (
        du mois { $( $(#[$dm:meta])* $m:ident = $pm:literal, $dossier:ident; )* }
        hors du mois { $( $(#[$dh:meta])* $h:ident = $ph:literal, $hors:ident; )* }
        gardees { $( $(#[$dg:meta])* $g:ident = $sg:ident, $dossier_g:ident; )* }
    ) => {
        /// UNE SORTE DE PIECE PRODUITE : ce que le moteur ecrit dans les sorties d'un mois (`sorties/<mois>/`, son
        /// `envoi/`), dans celles des exercices (`sorties/exercices/`) ou dans les dossiers de salaries
        /// (`exports/dossiers/`), dit au debut du nom de son fichier. Une liste du logiciel, declaree avec son prefixe et
        /// son rangement (`sortes_de_pieces_produites!`) ; une seule fonction ecrit ce debut (`prefixe`), une seule le
        /// relit (`du_nom`), une seule dit ou elle se range (`rangement` ; le dossier d'une piece d'un mois,
        /// `PieceDuMois::dossier`). Aucun prefixe n'en commence un autre : un nom n'est que d'une sorte. Ce n'est pas une
        /// categorie du dossier d'un salarie (`CategorieDeDocument`) : la DPAE, la DSN, l'amorcage n'en sont pas. Un
        /// fichier de travail (un PDF temporaire) n'en est pas une, ni une piece recue d'un organisme (l'AER de France
        /// Travail, dont le nom commence aussi par `AER_` : une entree de l'archive de son retour, dans `retours/`, ou,
        /// qu'aucune fiche ne porte, un fichier de `retours/aer-a-ranger/` ; jamais dans les sorties, ou se lisent les
        /// pieces produites), ni un fichier de l'ancien logiciel (`AEM_`).
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum SorteDePieceProduite {
            $( $(#[$dm])* $m, )*
            $( $(#[$dh])* $h, )*
        }

        /// UNE PIECE D'UN MOIS : une sorte qui se range dans un dossier d'un mois (ses sorties ou leur envoi), ou une
        /// piece gardee (une sorte d'un mois qui se range ailleurs que les siennes : le bulletin d'origine garde a cote de
        /// son rectificatif). Son dossier se dit sans condition (`dossier`) ; une sorte hors d'un mois n'en est pas une.
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum PieceDuMois {
            $( $(#[$dm])* $m, )*
            $( $(#[$dg])* $g, )*
        }

        impl SorteDePieceProduite {
            /// Toutes, chacune une fois.
            pub const TOUTES: &'static [SorteDePieceProduite] = &[ $( SorteDePieceProduite::$m, )* $( SorteDePieceProduite::$h, )* ];

            /// Le debut du nom de son fichier.
            pub const fn prefixe(self) -> &'static str {
                match self {
                    $( SorteDePieceProduite::$m => $pm, )*
                    $( SorteDePieceProduite::$h => $ph, )*
                }
            }

            /// Sa piece d'un mois ; aucune pour une sorte qui se range hors d'un mois.
            pub const fn du_mois(self) -> Option<PieceDuMois> {
                match self {
                    $( SorteDePieceProduite::$m => Some(PieceDuMois::$m), )*
                    $( SorteDePieceProduite::$h => None, )*
                }
            }
        }

        impl PieceDuMois {
            /// Sa sorte : celle de son nom.
            pub const fn sorte(self) -> SorteDePieceProduite {
                match self {
                    $( PieceDuMois::$m => SorteDePieceProduite::$m, )*
                    $( PieceDuMois::$g => SorteDePieceProduite::$sg, )*
                }
            }

            /// LE DOSSIER DU MOIS ou elle se range, que son ecrivain et ses lecteurs prennent ici.
            pub const fn dossier(self) -> DossierDuMois {
                match self {
                    $( PieceDuMois::$m => DossierDuMois::$dossier, )*
                    $( PieceDuMois::$g => DossierDuMois::$dossier_g, )*
                }
            }
        }
    };
}

sortes_de_pieces_produites! {
    // Dans l'envoi du mois (`sorties/<mois>/envoi/`) : ce que le moteur prepare pour les salaries (leurs pieces, le PDF
    // qui les reunit pour l'imprimer, la preuve d'une signature) ; dans les sorties du mois (`sorties/<mois>/`) : les
    // archives du mois, les declarations, les documents de fin de contrat.
    du mois {
        /// Les bulletins d'un salarie (`Bulletin_<cle>_<Mois>.pdf`).
        Bulletin = "Bulletin_", Envoi;
        /// L'archive des bulletins du mois (`Bulletins_<Mois>.pdf`).
        Bulletins = "Bulletins_", Sorties;
        /// Les certificats Conges Spectacles d'un salarie (`CertificatCS_<cle>_<Mois>.pdf`).
        CertificatCs = "CertificatCS_", Envoi;
        /// L'archive des certificats du mois et son recapitulatif (`CertificatsCS_<Mois>.pdf`, `…_recapitulatif.txt`).
        CertificatsCs = "CertificatsCS_", Sorties;
        /// L'attestation employeur France Travail d'un salarie, rangee pour l'envoi (`AER_<cle>_<Mois>.pdf`).
        Aer = "AER_", Envoi;
        /// Le contrat, ou les contrats, d'un salarie (`Contrat_…`, `Contrats_…`).
        Contrat = "Contrat", Envoi;
        /// Un avenant (`Avenant<n>_…`).
        Avenant = "Avenant", Envoi;
        /// La DPAE d'un mois, entiere ou a la minute, et son recapitulatif (`DPAE_<Mois>….txt`).
        Dpae = "DPAE_", Sorties;
        /// La DSN mensuelle (`DSN_<Mois>….dsn`).
        Dsn = "DSN_", Sorties;
        /// Un signalement d'amorcage, et la note du lot (`Amorcage<motif>_…`).
        Amorcage = "Amorcage", Sorties;
        /// Le certificat de travail (`CertificatTravail_<cle>_<AAAAMMJJ>.pdf`).
        CertificatDeTravail = "CertificatTravail_", Sorties;
        /// Le recu pour solde de tout compte (`RecuSoldeToutCompte_<cle>_<AAAAMMJJ>.pdf`).
        RecuSoldeToutCompte = "RecuSoldeToutCompte_", Sorties;
        /// L'attestation de stage (`AttestationStage_<cle>_<AAAAMMJJ>.pdf`).
        AttestationDeStage = "AttestationStage_", Sorties;
        /// Le PDF a imprimer, qui reunit les pieces parties d'un mois (`Impression_<quoi>_<Mois>.pdf`) : la piece de personne.
        Impression = "Impression_", Envoi;
        /// La preuve d'une signature, le courriel tel qu'il est arrive (`Signature_<cle>_<code>.eml`).
        Signature = "Signature_", Envoi;
        /// Le signalement d'un arret de travail (`SignalementArret_<cle>_<AAAAMMJJ>….dsn`).
        SignalementArret = "SignalementArret_", Sorties;
        /// Le signalement d'une reprise apres un arret (`SignalementReprise_<cle>_<AAAAMMJJ>….dsn`).
        SignalementReprise = "SignalementReprise_", Sorties;
        /// Le signalement d'une fin de contrat (`SignalementFinContrat_<cle>_<AAAAMMJJ>….dsn`).
        SignalementFinContrat = "SignalementFinContrat_", Sorties;
        /// Le récapitulatif d'un accident du travail ou de trajet, à recopier dans la déclaration d'accident
        /// (`RecapitulatifAccident_<cle>_<AAAAMMJJ>.pdf`, `recapitulatif_accident`).
        RecapitulatifAccident = "RecapitulatifAccident_", Sorties;
    }
    hors du mois {
        /// Le dossier d'un salarie (`Dossier_<nom>_<periode>…`).
        Dossier = "Dossier_", DossiersDeSalaries;
        /// Le dossier qui reunit tous les salaries (`Dossiers_<periode>…`).
        Dossiers = "Dossiers_", DossiersDeSalaries;
        /// L'export comptable d'une annee, ou d'une partie (`Compta_<annee>….csv`).
        Compta = "Compta_", Exercices;
        /// L'archive d'un exercice clos (`Exercice_<annee>.zip`).
        Exercice = "Exercice_", Exercices;
        /// La reponse a une demande de fiche, le courriel tel qu'il est arrive (`Fiche_<code>.eml`).
        FicheDeSalarie = "Fiche_", FichesDeSalaries;
    }
    gardees {
        /// LE BULLETIN D'ORIGINE GARDE A COTE DE SON RECTIFICATIF (`Bulletin_<cle>_<Mois>_<N-AAAA>.pdf`) : de la sorte
        /// `Bulletin` par son nom, mais il ne part a personne (ce qui est parti se garde) : il se range dans les sorties
        /// du mois, pas dans l'envoi.
        BulletinGarde = Bulletin, Sorties;
    }
}

/// Deux sortes dont l'une commence comme l'autre ne se compilent pas : un nom serait des deux.
const _: () = {
    const fn commence(nom: &[u8], debut: &[u8]) -> bool {
        let mut i = 0;
        while i < debut.len() {
            if i >= nom.len() || nom[i] != debut[i] {
                return false;
            }
            i += 1;
        }
        true
    }
    let toutes = SorteDePieceProduite::TOUTES;
    let mut i = 0;
    while i < toutes.len() {
        let mut j = 0;
        while j < toutes.len() {
            assert!(i == j || !commence(toutes[i].prefixe().as_bytes(), toutes[j].prefixe().as_bytes()), "un prefixe en commence un autre");
            j += 1;
        }
        i += 1;
    }
};

impl SorteDePieceProduite {
    /// La sorte du fichier `nom`, et ce qui suit son prefixe ; aucune si le nom ne commence par aucun.
    pub fn du_nom(nom: &str) -> Option<(SorteDePieceProduite, &str)> {
        SorteDePieceProduite::TOUTES.iter().find_map(|s| nom.strip_prefix(s.prefixe()).map(|reste| (*s, reste)))
    }

    /// UNE DECLARATION : ce qu'un depot envoie tel quel a un organisme (une DSN, une DPAE, un signalement d'arret, de
    /// reprise ou de fin de contrat, un amorcage), avec ce qui s'ecrit a cote d'elle sous son nom (son recapitulatif).
    pub const fn est_une_declaration(self) -> bool {
        matches!(
            self,
            SorteDePieceProduite::Dsn
                | SorteDePieceProduite::Dpae
                | SorteDePieceProduite::Amorcage
                | SorteDePieceProduite::SignalementArret
                | SorteDePieceProduite::SignalementReprise
                | SorteDePieceProduite::SignalementFinContrat
        )
    }
}

/// CE QU'EST UN FICHIER QU'UNE LIGNE DU JOURNAL NOMME, dit par l'acte de la ligne, jamais par le nom seul : le fichier
/// d'un acte de depot (`Depose`) ; une piece d'un envoi (un contrat d'une demande de signature, une piece d'un envoi de
/// documents), par sa sorte (`de_l_envoi`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FichierDuJournal {
    /// LE FICHIER D'UN ACTE DE DEPOT (une DSN, un signalement, un amorcage, une DPAE), quel que soit son nom : une piece
    /// qu'un depot ecrit (elles se rangent toutes dans les sorties du mois, `sortes_de_pieces_produites!`), ou un fichier
    /// que la compagnie a pose (un `.dsn` des sorties du mois que le depot propose, ou un fichier qu'un signalement
    /// designe, a n'importe quel chemin : le journal n'en garde que le nom, et un fichier depose d'ailleurs ne se retrouve
    /// pas). Il est dans les sorties du mois.
    Depose,
    /// Une piece d'un mois que le moteur ecrit, par sa sorte.
    Piece(PieceDuMois),
    /// Un fichier qu'une ligne d'un envoi nomme et qu'aucune sorte d'un mois ne dit : il se cherche dans les sorties du
    /// mois.
    PoseParLaCompagnie,
}

impl FichierDuJournal {
    /// La piece `nom` qu'une ligne d'un envoi nomme, par sa sorte ; un nom d'aucune sorte d'un mois, un fichier pose.
    pub fn de_l_envoi(nom: &str) -> FichierDuJournal {
        match SorteDePieceProduite::du_nom(nom).and_then(|(s, _)| s.du_mois()) {
            Some(p) => FichierDuJournal::Piece(p),
            None => FichierDuJournal::PoseParLaCompagnie,
        }
    }

    /// Le dossier du mois ou il se trouve : celui de sa piece ; pour le fichier d'un depot ou un fichier pose, les
    /// sorties du mois.
    pub fn dossier(self) -> DossierDuMois {
        match self {
            FichierDuJournal::Piece(p) => p.dossier(),
            FichierDuJournal::Depose | FichierDuJournal::PoseParLaCompagnie => DossierDuMois::Sorties,
        }
    }
}


/// LE DOSSIER HORS D'UN MOIS ou se range une piece produite : les exercices (`sorties/exercices/`), les dossiers de
/// salaries (`exports/dossiers/`), les reponses aux demandes de fiche (`sorties/fiches-salaries/`). Leur chemin n'est
/// ecrit qu'ici (`sous`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DossierHorsDuMois {
    Exercices,
    DossiersDeSalaries,
    FichesDeSalaries,
}

impl DossierHorsDuMois {
    /// Ce dossier, sous la compagnie `racine`.
    pub fn sous(self, racine: &std::path::Path) -> std::path::PathBuf {
        match self {
            DossierHorsDuMois::Exercices => DossierDuMois::des_mois(racine).join("exercices"),
            DossierHorsDuMois::DossiersDeSalaries => DossierDeTravail::Exports.sous(racine).join("dossiers"),
            DossierHorsDuMois::FichesDeSalaries => DossierDuMois::des_mois(racine).join("fiches-salaries"),
        }
    }
}

/// UN DOSSIER DE TRAVAIL de la compagnie, ou le moteur ecrit ce qui n'est pas une piece produite : les apercus des
/// modeles et des papiers qui partiraient (`sorties/apercus/`), les etats exportes (`exports/`), la regularisation de la CASC-SVP
/// (`exports/casc-svp/`). Leur chemin n'est ecrit qu'ici (`sous`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DossierDeTravail {
    /// Ce qui se regarde avant de partir : l'apercu d'un modele de contrat, et le contrat ou l'avenant tel qu'il
    /// partirait (`papier-apercu`), le bulletin d'une paie validee (`apercu-du-bulletin`). Rien n'en part.
    Apercus,
    /// Les etats exportes (et le dossier de leur annee : `etats_paie::dossier_exports`).
    Exports,
    /// La regularisation de la CASC-SVP : ses CSV, ses courriels, ses gestes.
    RegularisationCasc,
}

impl DossierDeTravail {
    /// Ce dossier, sous la compagnie `racine`.
    pub fn sous(self, racine: &std::path::Path) -> std::path::PathBuf {
        match self {
            DossierDeTravail::Exports => racine.join("exports"),
            DossierDeTravail::RegularisationCasc => DossierDeTravail::Exports.sous(racine).join("casc-svp"),
            DossierDeTravail::Apercus => DossierDuMois::des_mois(racine).join("apercus"),
        }
    }
}

/// LE DOSSIER D'UN MOIS ou se range une piece produite (`PieceDuMois::dossier`) : ses sorties (`sorties/<mois>/`), ou
/// leur envoi (`sorties/<mois>/envoi/`), ou le moteur prepare ce qui part aux salaries (leurs pieces, le PDF qui les
/// reunit pour l'imprimer, la preuve d'une signature). Le nom `envoi` n'est ecrit qu'ici.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DossierDuMois {
    Sorties,
    Envoi,
}

impl DossierDuMois {
    /// Les deux, l'envoi d'abord : la ou se cherche une piece d'un mois dont on ne sait que le nom (un nom de sorte
    /// `Bulletin` est dans l'envoi, ou, garde a cote de son rectificatif, dans les sorties : `PieceDuMois::BulletinGarde`).
    pub const TOUS: [DossierDuMois; 2] = [DossierDuMois::Envoi, DossierDuMois::Sorties];

    /// Son nom sous les sorties du mois ; aucun : ce sont elles.
    const fn nom(self) -> Option<socle::fichiers::NomDeFichier> {
        match self {
            DossierDuMois::Sorties => None,
            DossierDuMois::Envoi => Some(const { socle::fichiers::NomDeFichier::du_moteur("envoi") }),
        }
    }

    /// Ce dossier, sous les sorties du mois `sorties` (`sorties/<mois>/`).
    pub fn sous(self, sorties: &std::path::Path) -> std::path::PathBuf {
        match self.nom() {
            Some(n) => sorties.join(n.texte()),
            None => sorties.to_path_buf(),
        }
    }

    /// Le dossier qui tient les sorties de chaque mois, relatif a la compagnie : le nom `sorties` n'est ecrit qu'ici.
    pub const DES_MOIS: socle::fichiers::NomDeFichier = socle::fichiers::NomDeFichier::du_moteur("sorties");

    /// Ce dossier du mois `mois`, relatif a la compagnie (`sorties/<mois>`, ou son `envoi`).
    pub fn chemin(self, mois: socle::mois::Mois) -> socle::fichiers::CheminRelatif {
        let sorties = socle::fichiers::CheminRelatif::from(DossierDuMois::DES_MOIS).joint(&socle::fichiers::NomDeFichier::from(mois));
        match self.nom() {
            Some(n) => sorties.joint(&n),
            None => sorties,
        }
    }

    /// Ce dossier du mois `mois`, sous la compagnie `racine`.
    pub fn dans(self, racine: &std::path::Path, mois: socle::mois::Mois) -> std::path::PathBuf {
        self.chemin(mois).dans(racine)
    }

    /// Le dossier qui tient les sorties de chaque mois (`DES_MOIS`), sous la compagnie `racine`.
    pub fn des_mois(racine: &std::path::Path) -> std::path::PathBuf {
        racine.join(DossierDuMois::DES_MOIS)
    }
}

impl<'de> serde::Deserialize<'de> for CategorieDeDocument {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let mot = String::deserialize(d)?;
        match CategorieDeDocument::TOUTES.into_iter().find(|c| c.texte() == mot) {
            Some(c) => Ok(c),
            None => Err(serde::de::Error::custom(format!(
                "Catégorie inconnue : {}. Les catégories sont {}.",
                mot,
                CategorieDeDocument::TOUTES.map(CategorieDeDocument::texte).join(", ")
            ))),
        }
    }
}
