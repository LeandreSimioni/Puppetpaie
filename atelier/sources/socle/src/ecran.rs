//! CE QUE LA PAGE DESSINE D'UN ETAT : sa couleur (`couleur_de_l_etat`, la charte des etats) et la pastille qui le dit
//! (`Pastille`) ; et une tournure que l'ecran partage, un nombre de choses (`compte`). Le
//! moteur les rend avec ses reponses ; la page ne les compose jamais.

/// LA COULEUR D'UN ETAT (Leandre, 23/12/2026) : fait, vert ; a faire ou en attente, bleu ; en retard, orange ; refuse ou en
/// erreur, rouge ; le reste (pas encore, trop tard, une information), gris. Une couleur n'a que ce sens, partout.
pub fn couleur_de_l_etat(etat: EtatDEcran) -> &'static str {
    match etat {
        EtatDEcran::Fait => "vert",
        EtatDEcran::AFaire | EtatDEcran::EnAttente | EtatDEcran::Remarquable => "bleu",
        EtatDEcran::EnRetard => "orange",
        EtatDEcran::Refuse => "rouge",
        EtatDEcran::Information | EtatDEcran::Rien => "gris",
    }
}

/// UN ETAT TEL QUE L'ECRAN LE COLORE (`couleur_de_l_etat`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EtatDEcran {
    Fait,
    /// Mieux que fait : le délai des tickets réglés, sous trois jours (`routes::filet::etat_du_delai`).
    Remarquable,
    AFaire,
    EnAttente,
    EnRetard,
    Refuse,
    Information,
    Rien,
}

/// LA PASTILLE D'UN ETAT, telle que la page la dessine : sa couleur (`couleur_de_l_etat`) et ses mots.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Pastille {
    pub couleur: &'static str,
    pub mots: String,
}

impl Pastille {
    pub fn de(etat: EtatDEcran, mots: &str) -> Pastille {
        Pastille { couleur: couleur_de_l_etat(etat), mots: mots.to_string() }
    }
}

/// « 1 salarié », « 3 salariés » : `n` (`texte::compte`) et le nom, au pluriel quand il le faut (un `s` de plus, ou
/// `pluriel`).
pub fn compte(n: usize, un: &str, pluriel: &str) -> String {
    format!("{} {}", crate::texte::compte(n), if n > 1 { pluriel } else { un })
}

/// UNE COLONNE D'UN TABLEAU RENDU, telle que la page la dessine : son en-tete, a droite (un nombre, un montant), discrete
/// (ce qui precise la ligne : le spectacle d'une ligne du livre, le nombre de bulletins d'un total).
///
/// Colonne d'un tableau qu'une route rend à l'écran : son en-tête, à droite pour un nombre, discrète pour ce qui
/// précise la ligne, les parties qu'elle tient dans un tableau qui se saisit, la colonne d'un fichier tel qu'il est
/// écrit, `fichier`, la marque de la colonne de ce que vise la personne : le livre de paie des Exports, les lignes du
/// bulletin d'une carte importée ; pas une colonne d'un état exporté, `documents::tableaux_export::Colonne`, que sa clé
/// d'état et son genre font.
#[derive(Debug, Clone, serde::Serialize)]
pub struct ColonneRendue {
    pub libelle: std::borrow::Cow<'static, str>,
    pub a_droite: bool,
    pub discrete: bool,
    /// Dans un tableau qui se saisit (`SaisieDuTableau`), les parties de la case que la colonne tient, dans l'ordre (la
    /// fin d'une ligne prevue) ; aucune : elle ne se saisit pas.
    #[serde(skip_serializing_if = "<[&str]>::is_empty")]
    pub parties: &'static [&'static str],
    /// La colonne de ce que vise la personne (le brut qu'il faudrait pour l'allocation visee, dans `droits-des-pieces`) ;
    /// absente : une autre.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub visee: bool,
    /// La colonne de l'etat de chaque rangee (« repris », « incohérent ») : la page dit sa cellule en pastille, de la
    /// couleur de la rangee (`RangeeRendue::couleur`) ; absente : une autre.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub pastille: bool,
    /// La colonne du fichier tel qu'il est ecrit (`du_fichier`) ; absente : une autre.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub fichier: bool,
}

impl ColonneRendue {
    /// Une colonne de texte.
    pub fn de_texte(libelle: &'static str) -> ColonneRendue {
        ColonneRendue { libelle: libelle.into(), a_droite: false, discrete: false, parties: &[], visee: false, pastille: false, fichier: false }
    }

    /// Une colonne de nombres, a droite.
    pub fn de_nombres(libelle: &'static str) -> ColonneRendue {
        ColonneRendue { libelle: libelle.into(), a_droite: true, discrete: false, parties: &[], visee: false, pastille: false, fichier: false }
    }

    /// La colonne de nombres de ce que vise la personne, dont l'en-tete se compose (« Pour 100 € / jour », la valeur que
    /// la charge dit).
    pub fn de_la_visee(libelle: String) -> ColonneRendue {
        ColonneRendue { libelle: libelle.into(), a_droite: true, discrete: false, parties: &[], visee: true, pastille: false, fichier: false }
    }

    /// Une colonne qui precise la ligne, en retrait.
    pub fn discrete(libelle: &'static str) -> ColonneRendue {
        ColonneRendue { libelle: libelle.into(), a_droite: false, discrete: true, parties: &[], visee: false, pastille: false, fichier: false }
    }

    /// La colonne de l'etat de chaque rangee, en pastille.
    pub fn de_l_etat(libelle: &'static str) -> ColonneRendue {
        ColonneRendue { libelle: libelle.into(), a_droite: false, discrete: false, parties: &[], visee: false, pastille: true, fichier: false }
    }

    /// La colonne d'un fichier tel qu'il est ecrit (une ligne d'une DSN, une zone d'une DPAE) : la page la dit en
    /// caracteres de machine, chaque caractere a sa place, les blancs qui ouvrent ou ferment une cellule rendus visibles.
    pub fn du_fichier(libelle: &'static str) -> ColonneRendue {
        ColonneRendue { libelle: libelle.into(), a_droite: false, discrete: false, parties: &[], visee: false, pastille: false, fichier: true }
    }

    /// La meme, qui tient les parties `parties` d'une rangee qui se saisit.
    pub fn tenant(self, parties: &'static [&'static str]) -> ColonneRendue {
        ColonneRendue { parties, ..self }
    }
}

/// UN TABLEAU RENDU, tel que la page le dessine et que la ligne de commande le lit : son titre (aucun : le tableau n'en a
/// pas), ses colonnes, ses rangees, chacune ses cellules deja dites, et, quand des rangees s'y saisissent, la case
/// qu'elles portent (`saisie`). Replie (`replie`), il se montre ferme sous ce qu'il dit, et s'ouvre d'un clic (le compte
/// rendu de l'import, fichier par fichier).
///
/// Tableau qu'une route rend à l'écran : son titre s'il en a un, ses colonnes, ses rangées : le livre de paie des
/// Exports, les lignes du bulletin d'une carte importée, les paies de `droits-des-pieces`.
#[derive(Debug, Clone, serde::Serialize)]
pub struct TableauRendu {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub titre: Option<&'static str>,
    pub colonnes: Vec<ColonneRendue>,
    pub rangees: Vec<RangeeRendue>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub saisie: Option<SaisieDuTableau>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub replie: Option<String>,
}

/// L'ADRESSE OU LA FENETRE SERT UN FICHIER ECRIT (`FichierEcrit`), le chemin sous la compagnie en parametre `f`.
pub const ADRESSE_D_UN_FICHIER_ECRIT: &str = "/fichier-ecrit";

/// Le bouton qui telecharge un fichier ecrit.
pub const TELECHARGER_LE_FICHIER: &str = "Télécharger le fichier";

/// L'adresse ou la fenetre sert le fichier `chemin`, ecrit sous la compagnie (`ADRESSE_D_UN_FICHIER_ECRIT`).
pub fn adresse_du_fichier_ecrit(chemin: &crate::fichiers::CheminRelatif) -> String {
    format!("{}?f={}", ADRESSE_D_UN_FICHIER_ECRIT, crate::html::pourcent(chemin.texte(), "/"))
}

/// UN FICHIER QUE LE LOGICIEL VIENT D'ECRIRE, tel que l'ecran le propose (Leandre, 13/12/2026 : « un pop-up ou on
/// telecharge le zip ou on ouvre le dossier ») : ce que la boite dit (son titre, sa phrase, ce qu'il faut savoir), le
/// fichier sous la compagnie et son nom, l'adresse ou la fenetre le sert et le bouton qui le telecharge, le dossier ou il
/// est range et le bouton qui l'ouvre.
#[derive(Debug, Clone, serde::Serialize)]
pub struct FichierEcrit {
    pub titre: String,
    pub dit: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub a_savoir: Vec<String>,
    pub chemin: crate::fichiers::CheminRelatif,
    pub nom: crate::fichiers::NomDeFichier,
    pub adresse: String,
    pub telecharger: &'static str,
    #[serde(serialize_with = "crate::fichiers::ecrire_chemin")]
    pub dossier: std::path::PathBuf,
    pub ouvrir: &'static str,
    /// Les fichiers ecrits avec lui, dans le meme dossier (`FichierJoint`) : chacun sa phrase et son bouton, dans la
    /// meme boite.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub avec: Vec<FichierJoint>,
}

impl FichierEcrit {
    /// Le fichier `fichier`, ecrit sous la compagnie `racine`, et ce que sa boite dit (`titre`, `dit`).
    pub fn de(racine: &std::path::Path, fichier: &std::path::Path, titre: String, dit: String) -> crate::echec::R<FichierEcrit> {
        let chemin = crate::fichiers::CheminRelatif::sous(racine, fichier)?;
        let dossier = fichier.parent().ok_or_else(|| crate::refus!("{} n'est dans aucun dossier.", fichier.display()))?.to_path_buf();
        Ok(FichierEcrit::au_chemin(chemin, dossier, titre, dit))
    }

    /// Le fichier de chemin `chemin` sous la compagnie, range dans le dossier `dossier` tel qu'il s'ouvre (la copie d'un
    /// mois d'une annee close, que `de` ne trouve pas sous la compagnie), et ce que sa boite dit (`titre`, `dit`).
    pub fn au_chemin(chemin: crate::fichiers::CheminRelatif, dossier: std::path::PathBuf, titre: String, dit: String) -> FichierEcrit {
        let nom = chemin.nom();
        let zip = std::path::Path::new(nom.texte()).extension().is_some_and(|e| e.eq_ignore_ascii_case("zip"));
        FichierEcrit {
            titre,
            dit,
            a_savoir: Vec::new(),
            nom,
            adresse: adresse_du_fichier_ecrit(&chemin),
            chemin,
            telecharger: if zip { "Télécharger le zip" } else { TELECHARGER_LE_FICHIER },
            dossier,
            ouvrir: "Ouvrir le dossier",
            avec: Vec::new(),
        }
    }

    /// Le meme, et ce qu'il faut savoir de lui (un message chacun, dans sa boite).
    pub fn sachant(self, a_savoir: Vec<String>) -> FichierEcrit {
        FichierEcrit { a_savoir, ..self }
    }

    /// Le meme, et le fichier `joint`, ecrit avec lui, que la meme boite propose.
    pub fn avec(mut self, joint: FichierJoint) -> FichierEcrit {
        self.avec.push(joint);
        self
    }
}


/// UN PDF A IMPRIMER (« Imprimer » des contrats, des documents) : la page le prend a son adresse et ouvre l'impression du
/// systeme ; son chemin, sous la compagnie, l'ouvre dans le programme du poste quand l'impression ne s'ouvre pas.
#[derive(Debug, Clone, serde::Serialize)]
pub struct PdfAImprimer {
    chemin: crate::fichiers::CheminRelatif,
    adresse: String,
}

impl PdfAImprimer {
    pub fn de(chemin: crate::fichiers::CheminRelatif) -> PdfAImprimer {
        PdfAImprimer { adresse: adresse_du_fichier_ecrit(&chemin), chemin }
    }
}

/// UN FICHIER ECRIT AVEC UN AUTRE, dans le meme dossier, que la boite de l'autre propose (le fichier pour la banque de
/// l'etat des virements, `FichierEcrit::avec`) : sa phrase, le fichier sous la compagnie et son nom, l'adresse ou la
/// fenetre le sert et le bouton qui le telecharge ; son dossier et son titre sont ceux de l'autre.
#[derive(Debug, Clone, serde::Serialize)]
pub struct FichierJoint {
    pub dit: String,
    pub chemin: crate::fichiers::CheminRelatif,
    pub nom: crate::fichiers::NomDeFichier,
    pub adresse: String,
    pub telecharger: &'static str,
}

impl FichierJoint {
    /// Le fichier `fichier`, ecrit sous la compagnie `racine`, sa phrase `dit` et son bouton `telecharger`.
    pub fn de(racine: &std::path::Path, fichier: &std::path::Path, dit: String, telecharger: &'static str) -> crate::echec::R<FichierJoint> {
        let chemin = crate::fichiers::CheminRelatif::sous(racine, fichier)?;
        Ok(FichierJoint { dit, nom: chemin.nom(), adresse: adresse_du_fichier_ecrit(&chemin), chemin, telecharger })
    }
}
/// LES RANGEES QUI SE SAISISSENT DANS UN TABLEAU (les lignes prevues dans le tableau des paies de `droits-des-pieces`) :
/// la case de la charge dont elles sont les rangees, et le bouton qui en retire une ; une rangee vide attend toujours en
/// bas, et se remplit pour en ajouter une. Chaque colonne dit les parties qu'elle tient (`ColonneRendue::parties`), chaque rangee son rang dans la case
/// (`RangeeRendue::saisie`) ; une rangee de la case que le tableau ne place pas (vide, ou qui ne se compte pas) se pose
/// apres ses rangees.
#[derive(Debug, Clone, serde::Serialize)]
pub struct SaisieDuTableau {
    pub case: &'static str,
    pub retirer: &'static str,
    /// L'unite qui suit la saisie de chaque partie qui en a une (« € » apres un brut), par sa cle.
    pub unites: std::collections::BTreeMap<&'static str, UniteDUnePartie>,
    /// Les rangees deja lues qui se corrigent dans le tableau (une paie lue sur une image), quand il en a
    /// (`RangeeRendue::corrige`) ; aucune : le tableau n'en a pas.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub corrige: Option<CorrectionDuTableau>,
}

/// LES RANGEES DEJA LUES QUI SE CORRIGENT DANS UN TABLEAU (les paies lues sur une image, dans le tableau des paies de
/// `droits-des-pieces`) : la case de la charge ou leurs corrections se saisissent (une rangee par rangee corrigee), le
/// bouton qui ouvre une rangee (sa correction se pose, remplie de ce qui est lu : `RangeeACorriger::valeur`) et celui
/// qui la referme (sa correction se retire, la rangee revient a ce qui est lu). Ses parties se saisissent sous les
/// colonnes qui les tiennent (`ColonneRendue::parties`).
#[derive(Debug, Clone, serde::Serialize)]
pub struct CorrectionDuTableau {
    pub case: &'static str,
    pub ouvrir: &'static str,
    pub retirer: &'static str,
    /// L'unite qui suit la saisie de chaque partie qui en a une (« € » apres un brut), par sa cle.
    pub unites: std::collections::BTreeMap<&'static str, UniteDUnePartie>,
}

/// L'UNITE QUI SUIT LA SAISIE D'UNE PARTIE dans un tableau qui se saisit, telle qu'elle s'ecrit : l'euro d'un montant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub enum UniteDUnePartie {
    #[serde(rename = "€")]
    Euro,
}

/// UNE RANGEE DEJA LUE QUI SE CORRIGE (`CorrectionDuTableau`) : son rang dans la case des corrections quand elle y est
/// deja (ses parties s'y saisissent) ; aucun : elle se lit, et s'ouvre ; la rangee de la case qu'ouvrir y pose, ce qui
/// est lu ; et les parties qu'elle saisit, ouverte : celles qui restent sous la colonne qui les tient
/// (`ColonneRendue::parties`), puis celles qui se saisissent ensemble, chacune sous son libelle, sur la largeur qui suit
/// (`en_grille`, dans leur ordre) ; une rangee ne saisit pas toujours toutes celles de la case (les jours d'une paie lue
/// sur une image seulement, dans `droits-des-pieces`).
#[derive(Debug, Clone, serde::Serialize)]
pub struct RangeeACorriger {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rang: Option<usize>,
    pub valeur: crate::ecriture::ValeurDeCase,
    pub sous_leur_colonne: &'static [&'static str],
    pub en_grille: &'static [&'static str],
}

impl TableauRendu {
    /// Un tableau sans titre.
    pub fn de(colonnes: Vec<ColonneRendue>, rangees: Vec<RangeeRendue>) -> TableauRendu {
        TableauRendu { titre: None, colonnes, rangees, saisie: None, replie: None }
    }

    /// Le meme, sous le titre `titre`.
    pub fn intitule(self, titre: &'static str) -> TableauRendu {
        TableauRendu { titre: Some(titre), ..self }
    }

    /// Le meme, ou les rangees de la case `saisie` se saisissent.
    pub fn saisissant(self, saisie: SaisieDuTableau) -> TableauRendu {
        TableauRendu { saisie: Some(saisie), ..self }
    }

    /// Des lignes, chacune ses cellules dites, une par colonne.
    pub fn de_lignes(colonnes: Vec<ColonneRendue>, lignes: impl IntoIterator<Item = Vec<Option<String>>>) -> TableauRendu {
        TableauRendu::de(colonnes, lignes.into_iter().map(|cellules| RangeeRendue::de(SorteDeRangee::Ligne, cellules)).collect())
    }
}

/// UNE RANGEE D'UN TABLEAU RENDU : ce qu'elle est (`SorteDeRangee`), ses cellules deja dites, une par colonne (une
/// cellule qui ne dit rien est `None` : la page n'y pose rien), et, dans un tableau qui se saisit, son rang dans la case
/// (`saisie` : ses parties s'y saisissent, sous les colonnes qui les tiennent ; aucun : elle ne se saisit pas).
///
/// Rangée d'un tableau qu'une route rend à l'écran : ce qu'elle est : une ligne, le sous-total d'un groupe, le total
/// général, le titre d'une partie ; ses cellules déjà dites, une par colonne ; ce que dit le « i » d'une cellule, quand
/// on l'ouvre, `infos` ; ce que dit une cellule, écrit devant elle, `legendes` ; dans un tableau qui se saisit, son
/// rang dans la case) ; la sorte d'une rangée, la même pour un état exporté : une ligne, le **détail** d'une ligne (une
/// paie sous le virement qui la compte, que la réponse de la route porte sous sa ligne, `detail`, que le PDF et le
/// classeur écrivent en gris et en retrait, et que le CSV et le TSV disent dans leur colonne « Rangée »), un
/// sous-total, le total général.
#[derive(Debug, Clone, serde::Serialize)]
pub struct RangeeRendue {
    pub sorte: SorteDeRangee,
    pub cellules: Vec<Option<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub saisie: Option<usize>,
    /// Une rangee deja lue qui se corrige (`RangeeACorriger`) ; aucune : elle ne se corrige pas.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub corrige: Option<RangeeACorriger>,
    /// La couleur de son etat, que la colonne de l'etat (`ColonneRendue::pastille`) dit en pastille ; aucune : la
    /// rangee n'a pas d'etat.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub couleur: Option<&'static str>,
    /// LE « i » DE SES CELLULES, une par colonne : ce qui fonde ce que la cellule dit (le texte qui fixe la date d'un
    /// prelevement), que la page pose dans la bulle « i » de la case ; aucun : rien a dire.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub infos: Vec<Option<String>>,
    /// LES TEXTES QUE CITE LE « i » d'une cellule, une liste par colonne : chacun s'ouvre depuis la bulle.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub lire: Vec<Vec<LienRendu>>,
    /// Le code de la rubrique que la rangee dit, quand un texte la fonde : le « i » de sa premiere cellule ouvre sous elle
    /// d'ou elle vient (`d-ou-vient-la-rubrique`), lu a ce moment-la.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rubrique: Option<String>,
    /// CE QUE DIT CHAQUE CELLULE, une par colonne : la page l'ecrit devant elle, la cellule en gras (« Date de début du
    /// contrat : **05/12/2025** ») ; aucune : la cellule se dit seule.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub legendes: Vec<Option<String>>,
}

/// UN LIEN QUI S'OUVRE A COTE, tel que l'affichage l'ecrit : ses mots et son adresse (`droit::source::TexteALire`).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LienRendu {
    pub libelle: String,
    pub adresse: String,
}

impl RangeeRendue {
    /// Une rangee qui ne se saisit pas.
    pub fn de(sorte: SorteDeRangee, cellules: Vec<Option<String>>) -> RangeeRendue {
        RangeeRendue { sorte, cellules, saisie: None, corrige: None, couleur: None, infos: Vec::new(), lire: Vec::new(), rubrique: None, legendes: Vec::new() }
    }

    /// Une ligne, la rangee `rang` de la case du tableau.
    pub fn saisie(cellules: Vec<Option<String>>, rang: usize) -> RangeeRendue {
        RangeeRendue { sorte: SorteDeRangee::Ligne, cellules, saisie: Some(rang), corrige: None, couleur: None, infos: Vec::new(), lire: Vec::new(), rubrique: None, legendes: Vec::new() }
    }

    /// Une ligne deja lue, qui se corrige (`corrige`).
    pub fn a_corriger(cellules: Vec<Option<String>>, corrige: RangeeACorriger) -> RangeeRendue {
        RangeeRendue { sorte: SorteDeRangee::Ligne, cellules, saisie: None, corrige: Some(corrige), couleur: None, infos: Vec::new(), lire: Vec::new(), rubrique: None, legendes: Vec::new() }
    }

    /// La meme, dans l'etat que dit la pastille `p` : sa couleur ; ses mots sont la cellule de la colonne de l'etat.
    pub fn en_etat(self, p: &Pastille) -> RangeeRendue {
        RangeeRendue { couleur: Some(p.couleur), ..self }
    }

    /// La meme, la cellule de la colonne `colonne` disant `dit` dans sa bulle « i ».
    pub fn avec_le_i(mut self, colonne: usize, dit: String) -> RangeeRendue {
        if self.infos.len() <= colonne {
            self.infos.resize(colonne + 1, None);
        }
        self.infos[colonne] = Some(dit);
        self
    }

    /// La meme, le « i » de la colonne `colonne` ouvrant les textes `lire`.
    pub fn qui_ouvre(mut self, colonne: usize, lire: Vec<LienRendu>) -> RangeeRendue {
        if self.lire.len() <= colonne {
            self.lire.resize(colonne + 1, Vec::new());
        }
        self.lire[colonne] = lire;
        self
    }

    /// La meme, qui dit la rubrique `code`, fondee par un texte.
    pub fn de_la_rubrique(self, code: &str) -> RangeeRendue {
        RangeeRendue { rubrique: Some(code.to_string()), ..self }
    }

    /// La meme, la cellule de la colonne `colonne` precedee de ce qu'elle dit (`legendes`).
    pub fn avec_la_legende(mut self, colonne: usize, legende: String) -> RangeeRendue {
        if self.legendes.len() <= colonne {
            self.legendes.resize(colonne + 1, None);
        }
        self.legendes[colonne] = Some(legende);
        self
    }
}

/// Ce qu'est une rangee d'un tableau : une ligne, une ligne qui en detaille une autre (une paie sous le virement qui la
/// compte : `documents::tableaux_export::Ligne::detaillee`), le sous-total d'un groupe, ou le total general (la page les
/// dit en gras) ; ou le titre de la partie qui commence (un bloc d'une DSN en clair : sa premiere cellule, en gras, sur
/// toute la largeur).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SorteDeRangee {
    Ligne,
    Detail,
    SousTotal,
    TotalGeneral,
    Partie,
}

impl SorteDeRangee {
    /// Son code, tel que le JSON l'ecrit (« ligne », « detail », « sous_total », « total_general »).
    pub fn code(self) -> &'static str {
        match self {
            SorteDeRangee::Ligne => "ligne",
            SorteDeRangee::Detail => "detail",
            SorteDeRangee::SousTotal => "sous_total",
            SorteDeRangee::TotalGeneral => "total_general",
            SorteDeRangee::Partie => "partie",
        }
    }

    /// Son nom, en mots : la colonne d'un fichier CSV qui dit la sorte de chaque rangee le porte.
    pub fn libelle(self) -> &'static str {
        match self {
            SorteDeRangee::Ligne => "Ligne",
            SorteDeRangee::Detail => "Détail",
            SorteDeRangee::SousTotal => "Sous-total",
            SorteDeRangee::TotalGeneral => "Total général",
            SorteDeRangee::Partie => "Partie",
        }
    }

    /// Une ligne du tableau, ou son detail : ni un sous-total, ni le total general.
    pub fn est_une_ligne(self) -> bool {
        matches!(self, SorteDeRangee::Ligne | SorteDeRangee::Detail)
    }
}

/// QUAND, SUR UNE CARTE FERMEE (celle d'un engagement, celle d'une paie importee) : ses jours en clair et au plus court
/// (`des_jours` ; une periode quand ils ne sont pas lus), s'ils sont epars (des jours qui ne se suivent pas, ou une
/// periode a cheval sur un autre mois), ce qu'ils sont au survol, et le mois, abrege. Sans jours (un contrat paye au
/// mois), ni `jours` ni `titre` ne s'ecrivent ; `epars` ne s'ecrit que vrai.
#[derive(Debug, Clone, serde::Serialize)]
pub struct QuandDeLaCarte {
    #[serde(skip_serializing_if = "String::is_empty")]
    pub jours: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub epars: bool,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub titre: String,
    pub mois: &'static str,
}

impl QuandDeLaCarte {
    /// Les jours de `jours` qui tombent dans `mois`, en clair : « 6 », « 21–23 », « 5–6, 9, 12–13 » (des jours qui se
    /// suivent font une plage) ; au survol, chacun en entier.
    pub fn des_jours(jours: &[crate::date::Jour], mois: crate::mois::Mois) -> crate::echec::R<QuandDeLaCarte> {
        let mut jours: Vec<crate::date::Jour> = jours.iter().filter(|j| mois.contient(j)).copied().collect();
        jours.sort();
        jours.dedup();
        let mut plages: Vec<(crate::date::Jour, crate::date::Jour)> = Vec::new();
        for j in &jours {
            match plages.last_mut() {
                Some((_, fin)) if fin.apres(crate::date::Duree::jours(1))? == *j => *fin = *j,
                _ => plages.push((*j, *j)),
            }
        }
        let en_clair = plages.iter()
            .map(|(a, b)| if a == b { a.quantieme_ecrit() } else { format!("{}–{}", a.quantieme_ecrit(), b.quantieme_ecrit()) })
            .collect::<Vec<_>>().join(", ");
        Ok(QuandDeLaCarte {
            jours: en_clair,
            epars: plages.len() > 1,
            titre: jours.iter().map(crate::date::Jour::jj_mm_aaaa).collect::<Vec<_>>().join(", "),
            mois: mois.nom(crate::mois::Graphie::Abregee),
        })
    }
}
