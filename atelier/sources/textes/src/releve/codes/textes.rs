//! CE QU'EST CHAQUE TEXTE DE LOI (`TEXTES`) : son nom, son identifiant chez la DILA, le dossier de son releve. Aucun article
//! ne se liste ici : ceux qui se suivent sont ceux que le depot garde et ceux qu'une donnee ou une page cite
//! (`ArticlesSuivis`). Un texte ajoute fait relire l'archive globale pour lui seul (`completer`).

use droit::dila::IdDila;

/// Un texte de la base LEGI : un code (son LEGITEXT) ou un texte non codifie (son JORFTEXT, range de la meme facon dans
/// le chemin du fichier), et le dossier des sources ou son releve se depose.
pub struct Texte {
    pub cle: &'static str,
    pub legitext: IdDila,
    pub nom: &'static str,
    pub dossier: &'static str,
    pub titre: &'static str,
}

pub static TEXTES: &[Texte] = &[
    // ------------------------------------------------------------------
    Texte {
        cle: "travail",
        legitext: IdDila::du_moteur("LEGITEXT000006072050"),
        // Son nom et son dossier sont ceux que le moteur lit d'une source qui cite un de ses articles.
        nom: droit::dila::CodeDeLoi::Travail.nom(),
        dossier: droit::dila::CodeDeLoi::Travail.dossier(),
        titre: "Code du travail -- ce que la paie lit",
    },
    // ------------------------------------------------------------------
    // POURQUOI CE CODE-LA : le code du travail dit
    // ce qu'une indemnite de rupture VAUT ; il ne dit pas un mot de ce
    // qu'elle SUPPORTE. Le regime social d'une indemnite de rupture
    // conventionnelle ou de retraite -- cotisations, CSG/CRDS, et la
    // contribution patronale de 30 % -- vit ici, et nulle part ailleurs.
    Texte {
        cle: "securite-sociale",
        legitext: IdDila::du_moteur("LEGITEXT000006073189"),
        // Son nom et son dossier sont ceux que le moteur lit d'une source qui cite un de ses articles.
        nom: droit::dila::CodeDeLoi::SecuriteSociale.nom(),
        dossier: droit::dila::CodeDeLoi::SecuriteSociale.dossier(),
        titre: "Code de la securite sociale -- ce que la paie lit",
    },
    // ------------------------------------------------------------------
    // L'IDENTIFIANT EST VERIFIE, PAS SUPPOSE : une sonde a
    // fait defiler l'archive globale -- 1 750 418 articles -- et a
    // releve sous quel LEGITEXT vivent ces numeros-la. C'est la
    // precaution du piege 3 de l'en-tete, appliquee AVANT de moissonner
    // plutot qu'apres : un LEGITEXT faux ne donne pas une erreur, il
    // donne un relevé vide qu'on lirait comme << ces articles n'existent
    // pas >>.
    // POURQUOI CE CODE-LA. Le versement mobilite est du par les
    // employeurs de ONZE salaries et plus etablis dans le ressort d'une
    // autorite organisatrice qui l'a institue, et son taux est fixe
    // LOCALEMENT -- il n'a pas de valeur de droit commun. Le moteur
    // REFUSE de payer un effectif de onze sans une attestation, et ce
    // refus renvoie a ces deux articles : ils se relevent ici.
    Texte {
        cle: "collectivites",
        legitext: IdDila::du_moteur("LEGITEXT000006070633"),
        nom: "Code general des collectivites territoriales",
        dossier: "code-general-des-collectivites-territoriales",
        titre: "Code general des collectivites territoriales -- le versement mobilite",
    },
    // ------------------------------------------------------------------
    // UN ARRETE, PAS UN CODE. La base LEGI range les
    // textes non codifies sous leur JORFTEXT, dans le chemin du fichier
    // comme le LEGITEXT d'un code (`TNC_en_vigueur/JORF/TEXT/.../
    // JORFTEXT000000310494/article/...`) : le meme filtre les attrape.
    // C'est lui qui fixe le plafond d'un artiste engage moins de cinq
    // jours continus : douze fois le plafond horaire par journee de
    // travail (`droit/src/plafond.rs`).
    Texte {
        cle: "artistes-1975",
        legitext: IdDila::du_moteur("JORFTEXT000000310494"),
        nom: "Arrete du 24 janvier 1975 fixant le taux des cotisations de securite sociale et d'allocations familiales dues au titre de l'emploi des artistes du spectacle",
        dossier: "arrete-1975-artistes-du-spectacle",
        titre: "Arrete du 24 janvier 1975 (artistes du spectacle) -- le plafond",
    },
    // ------------------------------------------------------------------
    // LE DELAI DES SIGNALEMENTS D'EVENEMENT. R133-14, II, du code de la securite sociale renvoie le delai de
    // la fin du contrat et de l'arret non subroge a << un arrete conjoint du ministre charge de la securite sociale et du
    // ministre charge de l'emploi, qui ne peut exceder cinq jours ouvres >>. C'est celui-ci (Legifrance, JORFTEXT000027683422) :
    // son article 1er fixe ce delai a cinq jours ouvres. Un arrete, pas un code, range sous son JORFTEXT comme celui de 1975.
    // `routes/src/obligations.rs`, et `logiciel/donnees/obligations-base.json`.
    Texte {
        cle: "evenements-dsn-2013",
        legitext: IdDila::du_moteur("JORFTEXT000027683422"),
        nom: "Arrete du 2 juillet 2013 fixant le delai de transmission des evenements dans le cadre de la declaration sociale nominative",
        dossier: "arrete-2013-delai-evenements-dsn",
        titre: "Arrete du 2 juillet 2013 (DSN) -- le delai des signalements d'evenement",
    },
    // ------------------------------------------------------------------
    // LA DEDUCTION FORFAITAIRE SPECIFIQUE. Un arrete,
    // pas un code, range sous son JORFTEXT comme celui de 1975 ; trouve
    // par une sonde de l'archive globale et des livraisons (le titre
    // << frais professionnels deductibles >>), pas suppose. Il a ABROGE et
    // remplace l'arrete du 20/12/2002 le 07/09/2025 (livraisons LEGI des
    // 08 et 09/09/2025). Son article 9 dit qui peut exercer la DFS (les
    // professions de l'article 5 de l'annexe IV du CGI dans sa redaction
    // du 31/12/2000), a quelle condition (accord collectif, CE, CSE ou DP,
    // a defaut chaque salarie), dans quelle limite (7 600 EUR par annee
    // civile), a quels taux d'annee en annee (II : le spectacle vivant
    // jusqu'a zero en 2032), ce que l'assiette garde (les remboursements
    // de frais, sauf l'annexe 2) et ce qu'elle ne peut pas entamer
    // (R242-1, al. 6). `engagement/src/calcul.rs` (`deduction_forfaitaire`,
    // `abattement_dfs`) ; les taux, `deduction_forfaitaire` des baremes.
    // Les deux annexes (les professions et leurs taux ; les frais qui
    // restent hors assiette) n'ont pas de <NUM> dans la base : ce
    // moissonneur, qui range par numero, ne les garde pas. Elles sont
    // deposees brutes a cote (atelier/reference/sources/dfs/LISEZ-MOI.md).
    // Ses articles 3 (le repas), 5 (le grand deplacement : le logement et
    // sa limite de Paris et petite couronne) et 10 (la revalorisation au
    // 1er janvier) fondent les limites des frais de tournee
    // (`engagement::frais_au_dela`, baremes `repas_deplacement` et
    // `logement_grand_deplacement`). Son article 4 (l'indemnite kilometrique, dans la limite du bareme publie par
    // l'administration fiscale) : la source de la rubrique `indemnite_kilometrique`.
    Texte {
        cle: "frais-professionnels-2025",
        legitext: IdDila::du_moteur("JORFTEXT000052198430"),
        nom: "Arrete du 4 septembre 2025 relatif aux frais professionnels deductibles pour le calcul des cotisations de securite sociale",
        dossier: "dfs/arrete-2025-frais-professionnels",
        titre: "Arrete du 4 septembre 2025 (frais professionnels) -- la deduction forfaitaire specifique",
    },
    // ------------------------------------------------------------------
    // LES MISSIONS A L'ETRANGER. Le decret du 3 juillet 2006, dont l'arrete
    // du meme jour (`arrete-2006-indemnites-de-mission/`) fixe les taux :
    // ce qu'est l'indemnite de mission (art. 3) et l'arrete qui en fixe les
    // taux a l'etranger, par pays ou par ville (art. 7). Il ne dit ni la monnaie
    // du paiement ni le taux de change. Son JORFTEXT se lit dans les liens des
    // articles de l'entrepot qui le citent (`nortexte` BUDB0620002D).
    // `droit::missions`.
    Texte {
        cle: "missions-2006",
        legitext: IdDila::du_moteur("JORFTEXT000000242359"),
        nom: "Decret n° 2006-781 du 3 juillet 2006 fixant les conditions et les modalites de reglement des frais occasionnes par les deplacements temporaires des personnels civils de l'Etat",
        dossier: "decret-2006-781-deplacements",
        titre: "Decret n° 2006-781 du 3 juillet 2006 -- l'indemnite de mission et ses taux",
    },
    // ------------------------------------------------------------------
    // LA REDUCTION GENERALE SOUS DFS. CSS L241-13, III : elle << ne
    // tient compte des deductions au titre de frais professionnels
    // calculees forfaitairement [...] que dans des limites et conditions
    // fixees par arrete >>. C'est celui-ci (article 1er dans la redaction
    // de l'arrete du 4 septembre 2025, art. 11) : la reduction calculee
    // apres l'abattement ne peut exceder 130 % de celle calculee sans.
    // `droit/src/reduction.rs` (`reduction_generale_sous_dfs`).
    Texte {
        cle: "reduction-generale-dfs-2019",
        legitext: IdDila::du_moteur("JORFTEXT000039626366"),
        nom: "Arrete du 4 decembre 2019 relatif au benefice de la reduction prevue a l'article L. 241-13 du code de la securite sociale pour les employeurs appliquant la deduction forfaitaire specifique",
        dossier: "dfs/arrete-2019-reduction-generale",
        titre: "Arrete du 4 decembre 2019 -- la reduction generale sous deduction forfaitaire specifique",
    },
    // ------------------------------------------------------------------
    // LA PARTICIPATION DES EMPLOYEURS A L'EFFORT DE CONSTRUCTION.
    // La DSN de decembre declare chaque annee si
    // l'employeur y est assujetti (bloc S21.G00.44, codes 005 et 006) :
    // c'est L313-1 de ce code qui dit qui la doit (cinquante salaries,
    // hors Etat et collectivites), et comment se compte l'effectif.
    Texte {
        cle: "construction",
        legitext: IdDila::du_moteur("LEGITEXT000006074096"),
        nom: "Code de la construction et de l'habitation",
        dossier: "code-de-la-construction-et-de-l-habitation",
        titre: "Code de la construction et de l'habitation -- la PEEC",
    },
    // ------------------------------------------------------------------
    // UNE LOI, PAS UN CODE : son article 135 a
    // reecrit L6241-1 du code du travail (version du 21/02/2026) et rend
    // redevables de la taxe d'apprentissage les associations a activites
    // non lucratives. Ce qu'on y cherche : a partir de quand.
    Texte {
        cle: "loi-de-finances-2026",
        legitext: IdDila::du_moteur("JORFTEXT000053508155"),
        nom: "Loi n° 2026-103 du 19 fevrier 2026 de finances pour 2026",
        dossier: "loi-de-finances-2026",
        titre: "Loi de finances pour 2026 -- la taxe d'apprentissage des associations",
    },
    // ------------------------------------------------------------------
    // L242-1 du code de la securite sociale RENVOIE a cet article-la pour
    // dire ce qui sort de l'assiette : le lire sans lui, c'est lire une
    // moitie de phrase.
    // 235 bis : la cotisation de 2 % de l'employeur qui n'a pas investi
    // sa participation a l'effort de construction (norme DSN, p. 58 ; bloc
    // S21.G00.44).
    Texte {
        cle: "impots",
        legitext: IdDila::du_moteur("LEGITEXT000006069577"),
        // Son nom et son dossier sont ceux que le moteur lit d'une source qui cite un de ses articles.
        nom: droit::dila::CodeDeLoi::Impots.nom(),
        dossier: droit::dila::CodeDeLoi::Impots.dossier(),
        titre: "Code general des impots -- ce que la paie lit",
    },
    // ------------------------------------------------------------------
    // LES PLAFONDS DE LA FRANCHISE EN BASE DE TVA A PARTIR DE 2027, auxquels renvoie le CGI, art. 231, 1 (`bareme.json`).
    Texte {
        cle: "impositions",
        legitext: IdDila::du_moteur("LEGITEXT000044595989"),
        nom: "Code des impositions sur les biens et services",
        dossier: "code-des-impositions-sur-les-biens-et-services",
        titre: "Code des impositions sur les biens et services -- ce que la paie lit",
    },
    // ------------------------------------------------------------------
    // LE CODE CIVIL : le droit commun auquel le contrat de travail est soumis (C. trav. L1221-1). Son LEGITEXT se lit
    // dans les liens des articles du code du travail deposes qui le citent (« Code civil - art. 2377 »).
    Texte {
        cle: "civil",
        legitext: IdDila::du_moteur("LEGITEXT000006070721"),
        nom: "Code civil",
        dossier: "code-civil",
        titre: "Code civil -- ce que la paie lit",
    },
    // ------------------------------------------------------------------
    // LA CRDS : son taux n'est dans aucun code (`bareme.json`).
    Texte {
        cle: "crds",
        legitext: IdDila::du_moteur("JORFTEXT000000190291"),
        nom: "Ordonnance n° 96-50 du 24 janvier 1996 relative au remboursement de la dette sociale",
        dossier: "ordonnance-96-50-crds",
        titre: "La CRDS -- ce que la paie lit",
    },
    // ------------------------------------------------------------------
    // LES STAGIAIRES : la gratification et la duree d'un stage (`stage-base.json`).
    Texte {
        cle: "education",
        legitext: IdDila::du_moteur("LEGITEXT000006071191"),
        nom: "Code de l'education",
        dossier: "code-de-l-education",
        titre: "Code de l'education -- ce que la paie lit",
    },
];
