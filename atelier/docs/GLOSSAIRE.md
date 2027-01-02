# Le glossaire

**Une notion, un type ; une façon d'écrire n'est pas un type** : elle se dit dans la forme du fichier qui la porte (la
DSN, le journal, la saisie, l'UTC du filet), et son lecteur rend le type de la notion. Un type neuf entre dans
ce glossaire dans le lot qui le crée ; la relecture à l'arrivée y cherche le doublon. Des notions, pas des fonctions. Les chemins sont relatifs à `atelier/sources/`.
« À unifier (#419) » : le code a encore plusieurs types pour la notion, le type nommé est la cible. « À créer
(#419) » : la notion circule encore en `String` ou entier nu.

**Typer, c'est qu'une notion porte son type de bout en bout ; envelopper n'est pas typer.** Une grandeur ne s'ouvre en
nombre nu qu'au socle, à ses portes : l'écriture ou la lecture d'un fichier ou d'une norme (`socle::grandeurs::ecrit`,
`lu`, `socle::texte`) ; hors du socle, le décimal ne se nomme pas (seul le socle prend `rust_decimal`, et `num`, `d28`,
`grandeurs::decimal`, `du_decimal` lui sont internes) et un `as` entre nombres ne se fait qu'à une porte. Le calcul se
fait par les opérations des grandeurs (`socle/src/grandeurs.rs`), et une opération qui manque s'y ajoute. Un nombre lu d'un fichier se lit tout de suite en sa grandeur. Les champs d'un `Jour` ne s'ouvrent
pas. Un état ne se code pas en booléens quand il a son type. Les formes d'un fichier, les charges et réponses d'une
route et les types techniques ne sont pas des notions : ils n'ont pas de ligne ici, mais leurs champs portent les types
des notions. **Ne sont pas des notions** : un compte (« combien de… », `usize`) ; les notes d'une forme (`NonLue`). Une
phrase dite aux gens est une `Phrase` (« phrase » ci-dessous) ; celles qui sont encore des `String` sont le dernier
chantier (#419). Ni un texte tapé dans une charge (`socle::forme::TexteDit`, jamais vide), ni le libellé court de
l'écran qu'une fiche écrit en constante (`routes::affiche::Affiche`) ne sont une phrase composée : ce sont une saisie et
un libellé, chacun sa forme.

**Une ligne par notion, courte** : son nom, son type, où il est déclaré. Ce qu'elle veut dire, ses écritures et ses pièges se
lisent au-dessus du type, dans le code.

## Les notions que le typage (#419) unifie ou crée

| notion | son type | déclaré dans |
|---|---|---|
| phrase dite aux gens | `Phrase` | `Phrase` dans `socle/src/texte.rs` |

## Le temps

| notion | son type | déclaré dans |
|---|---|---|
| instant | `Moment` | `socle/src/paris.rs` |
| instant ou jour | `InstantOuJour` | `socle/src/paris.rs` |
| jour | `Jour` | `socle/src/date.rs` |
| date tapée qui peut taire son année | `DateOuJourEtMois` | `socle/src/date.rs` |
| prise d'effet d'un texte : un jour, ou le premier de l'année qui suit un jour | `PriseDEffet` | `socle/src/valeur_de_texte.rs` |
| mois | `Mois` | `socle/src/mois.rs` |
| mois de l'année | `MoisDeLAnnee` | `socle/src/mois.rs` |
| mois ou jour | `MoisOuJour` | `socle/src/mois.rs` |
| année | `Annee` | `socle/src/mois.rs` |
| rang d'un numéro dans la suite de son année | `RangDansLAnnee` | `socle/src/mois.rs` |
| période | `Periode` | `socle/src/date.rs` |
| période demandée | `PeriodeDemandee` | `socle/src/mois.rs` |
| période ouverte | `PeriodeOuverte` | `socle/src/date.rs` |
| durée de droit | `Duree<EnJours>`, `Duree<EnMois>` | `socle/src/date.rs` |
| jour de la semaine | `JourDeLaSemaine` | `socle/src/date.rs` |
| semaine d'un calendrier | `Semaine` | `socle/src/date.rs` |
| délai en jours ouvrés, en jours ouvrables | `JoursOuvres`, `DelaiEnJoursOuvrables` | `socle/src/date.rs` |
| jour que la loi rend chômé | `JourChomeDeDroit` | `droit/src/feries.rs` |
| fête légale, le jour que son texte dit | `Fete` | `droit/src/feries.rs` |
| les délais des obligations, tels que leurs textes les disent | `DelaisDesObligations` | `droit/src/obligations.rs` |
| jour d'une fête dans l'année | `QuandDUneFete` | `socle/src/feries.rs` |
| heure du jour | `HeureDuJour` | `socle/src/paris.rs` |
| délai en heures, dimanches et jours fériés non compris | `DelaiEnHeures` | `socle/src/paris.rs` |
| délai d'une obligation | `droit::obligations::Delai`, `droit::obligations::AvecLaMensuelle` | `droit/src/obligations.rs` |
| report d'un délai au premier jour ouvrable | `droit::obligations::JourDuReport` | `droit/src/obligations.rs` |
| les textes des obligations d'un arrêt et d'une fin de contrat, et les mots d'un délai | `droit::obligations::TextesDesObligations`, `droit::obligations::DuDelai` | `droit/src/obligations.rs` |
| les textes des jours fériés | `droit::feries::TextesDesFetes` | `droit/src/feries.rs` |
| les échéances de l'année et leur dernier jour | `droit::echeancier::Echeancier`, `droit::echeancier::TextesDeLEcheancier`, `droit::echeancier::Annuelle`, `droit::echeancier::Limite` | `droit/src/echeancier.rs` |
| la somme que la loi laisse toujours à la personne | `droit::trop_percu::SommeLaissee` | `droit/src/trop_percu.rs` |
| ce qui ouvre les indemnités de maternité : un salaire, des heures ou des cachets | `droit::maternite::SeuilsDOuverture` | `droit/src/maternite.rs` |
| ancienneté dans l'entreprise | `Anciennete` | `socle/src/date.rs` |
| âge d'une personne, en années révolues | `Age` | `socle/src/date.rs` |
| durée mesurée | `std::time::Duration` | la bibliothèque standard |
| ce qu'un geste compte | `socle::compteurs::Compteur`, `socle::compteurs::Etape`, `socle::compteurs::Compteurs`, `socle::compteurs::CalculDUnePaie`, `socle::compteurs::GesteEntier` | `socle/src/compteurs.rs` |
| décalage d'un fuseau sur l'UTC | `DecalageSurUtc` | `socle/src/paris.rs` |
| date mal écrite d'une zone | `DateMalEcrite` | `socle/src/piece.rs` |

## L'argent et les quantités

| notion | son type | déclaré dans |
|---|---|---|
| montant | `Montant` | `socle/src/grandeurs.rs` |
| les notions de la paie (brut, nets, SMIC, plafond…) : leurs mots et leur type se lisent dans `compilateur/langue/mots.json` ; leur liste fermée, leur nom et leur clé, et ce qui en est une | `Notion`, `DeLaPaie`, `EnCentimes` | `socle/src/grandeurs/notions.rs` |
| les conditions de la paie (cadre, faute grave, contrat à durée indéterminée, ligne soumise…) : ce qu'une règle demande avant de valoir, quand aucune liste ne le dit ; leur liste fermée est au fichier | `Cadre`, `FauteGrave`, `DureeIndeterminee` | `socle/src/conditions.rs` |
| règle qu'un texte dit, lue à la fabrication, avec ce qu'elle reçoit et ce qu'elle rend | `Branchee` | `compilateur/src/branche.rs` |
| ce qu'un mot des textes peut nommer : une notion de la paie, ou une quantité (heures travaillées, rémunérées, d'absence, supplémentaires, complémentaires, jours ouvrables, cachets, effectif) | `TypeDUnMot`, `Quantite`, `Nommee` | `socle/src/grandeurs/notions.rs` |
| mois de salaire | `MoisDeSalaire` | `socle/src/grandeurs.rs` |
| taux | `Taux` | `socle/src/grandeurs.rs` |
| minutes | `Minutes` | `socle/src/grandeurs.rs` |
| quantité | `Heures`, `Jours`, `NombreDeMois`, `Services`, `Semaines`, `Repas`, `Kilometres`, `Unites` | `socle/src/grandeurs.rs` |
| « par », le mot des textes : de l'un pour chaque autre, qui ne se multiplie que par cet autre | `Par<A, B>` | `socle/src/grandeurs/par.rs` |
| la durée qu'un texte compte pour un mois | `droit::grammaire::mesures::EquivalentDUnMois` | `droit/src/grammaire/mesures/conges.rs` |
| heures par unité | `HeuresParUnite` | `socle/src/grandeurs.rs` |
| heures du mois | `Heures` | `socle/src/grandeurs.rs` |
| grandeur non nulle | `NonNul<G>` | `socle/src/grandeurs.rs` |
| grandeur plus grande que zéro | `StrictementPositif<G>` | `socle/src/grandeurs.rs` |
| nombre du certificat Congés Spectacles | `NombreDuCertificat` | `documents/src/conges_spectacles.rs` |
| quantité d'une ligne de paie | `QuantiteDeLigne` | `engagement/src/ligne.rs` |
| jour d'une ligne de paie qui dit ce qu'il porte | `JourDeLigne` | `engagement/src/ligne.rs` |
| taux d'une ligne de paie | `TauxDeLigne` | `engagement/src/ligne.rs` |
| rappel de salaire | `engagement::ligne::RappelDeSalaire` | `engagement/src/ligne.rs` |
| cotisations d'un rappel de salaire | `engagement::rappel::RappelCotise` | `engagement/src/rappel.rs` |
| mois rappelé | `engagement::ligne::MoisRappele` | `engagement/src/ligne.rs` |
| versement de rappels | `engagement::rappel::Versement` | `engagement/src/rappel.rs` |
| versement de rappels validé | `engagement::rappel::VersementDeRappels` | `engagement/src/rappel.rs` |
| porteur de rappels de salaire d'un mois | `engagement::paies::PorteurDeRappels` | `engagement/src/paies.rs` |
| mois qu'un rappel de salaire d'une carte peut corriger, tels que la route du mois les rend | `routes::mois::MoisARappeler` | `routes/src/mois.rs` |
| carte d'un versement de rappels | `engagement::etats::CarteDeVersement` | `engagement/src/etats.rs` |
| correction due d'un versement de rappels | `engagement::etats::VersementACorriger` | `engagement/src/etats.rs` |
| ce qu'un virement verse | `documents::etats_paie::AVerser` | `documents/src/etats_paie.rs` |
| contrat fini d'une carte de versement de rappels | `routes::etapes::ContratFini` | `routes/src/etapes.rs` |
| part de ce qu'une DSN a déclaré pour le contrat d'une correction | `declarations::dsn::PartDeclaree` | `declarations/src/dsn.rs` |
| mesure d'activité | `MesureDActivite` | `declarations/src/dsn.rs` |
| quotité d'un contrat | `QuotiteDuContrat` | `droit/src/natures.rs` |
| durée du travail imprimée | `Heures` | `socle/src/grandeurs.rs` |
| quotité et son plafond | `QuotitePlafonnee` | `droit/src/natures.rs` |
| plafond d'une quotité dans ses unités, que la norme DSN dit | `PlafondDUneUnite` | `droit/src/natures.rs` |
| paiement d'une ligne de paie | `PaiementDeLigne` | `engagement/src/ligne.rs` |
| décompte de la part du mois | `DecompteDuMois` | `droit/src/periodes.rs` |
| coefficient | `Coefficient` | `socle/src/grandeurs.rs` |
| montant unitaire | `MontantUnitaire` | `socle/src/grandeurs.rs` |
| montant en devise | `MontantEnDevise` | `socle/src/grandeurs.rs` |
| taux de change | `TauxDeChange` | `socle/src/grandeurs.rs` |
| heures en plus d'un mois, réparties par majoration | `droit::heures_en_plus::Reparties`, ses `Palier` | `droit/src/heures_en_plus.rs` |
| base d'une ligne de cotisation, valeur d'une assiette d'une paie | `BaseDeCotisation` | `calcul/src/cotisation.rs` |
| signe d'une grandeur | `Signe` | `socle/src/grandeurs.rs` |
| plafond de la sécurité sociale d'une année | `Pss` | `droit/src/plafond.rs` |
| taille d'un fichier | `Octets` | `socle/src/grandeurs.rs` |
| écart en octets dans un fichier lu | `EcartEnOctets` | `socle/src/grandeurs.rs` |
| nombre écrit | la grandeur elle-même, lue tapée à la porte | `socle/src/grandeurs.rs` |
| nombre lu | pas une notion | `socle/src/forme.rs`, `socle/src/piece.rs` |
| rang dans une grille numérotée de 1 à N | `RangDansUneGrille<N>` | `socle/src/grandeurs.rs` |
| entier d'un petit langage d'un fichier | `socle::texte::EntierEcrit` | `socle/src/texte.rs` |
| rotation d'une page d'un PDF | `fabrique_pdf::inspection::Rotation` | `fabrique-pdf/src/inspection.rs` |

## Les identifiants

| notion | son type | déclaré dans |
|---|---|---|
| NIR | `droit::fiche::Nir` | `droit/src/fiche.rs` |
| NTT | `Ntt` | `declarations/src/ntt.rs` |
| identifiant d'un individu | `IdentifiantDIndividu` | `declarations/src/ntt.rs` |
| individu que les DSN lues déclarent, d'une DSN à l'autre | `import::dsn_aem::IndividuDesDsn` | `import/src/dsn_aem.rs` |
| identité déclarée d'une personne | `IdentiteDeclaree` | `declarations/src/identite.rs` |
| date de naissance déclarée | `NaissanceDeclaree` | `declarations/src/identite.rs` |
| employeur lu d'une pièce | `EmployeurLu` | `declarations/src/identite.rs` |
| nom déclaré | `NomDeclare`, `PrenomDeclare` | `droit/src/fiche.rs` |
| nom d'usage d'un salarié | `NomDUsage` | `droit/src/fiche.rs` |
| case d'identité | `CaseDIdentite` | `declarations/src/changements_individu.rs` |
| SIREN, NIC, SIRET | `Siren`, `Nic`, `Siret` | `droit/src/fiche.rs` |
| entreprise des pièces que la compagnie dit être, quand les pièces de l'import en portent plusieurs et que rien d'autre ne le dit | `EntrepriseChoisie` | `routes/src/import.rs` |
| IBAN, BIC | `Iban`, `Bic` | `droit/src/fiche.rs` |
| numéro de contrat | `NumeroContrat` | `engagement/src/numeros.rs` |
| numéro d'engagement | `NumeroDEngagement` | `engagement/src/numero_d_engagement.rs` |
| adresse d'une carte | `AdresseDeLaCarte` | `engagement/src/stock.rs` |
| sorte d'une carte de l'écran d'un mois | `SorteDeCarte` | `engagement/src/stock.rs` |
| mois à relire, que porte à part le refus d'un geste qui désigne ce que l'écran du mois montrait et que le mois n'a plus tel quel | `engagement::stock::MoisARelire` | `engagement/src/stock.rs` |
| carte d'un mois qui ne se lit pas, dont la ligne refuse, ou dont la modification ne se lit pas | `engagement::stock::CarteRefusee` | `engagement/src/stock.rs` |
| carte telle qu'elle est écrite, que l'écran d'un mois montre | `engagement::stock::CarteMontree` | `engagement/src/stock.rs` |
| carte à refaire | `engagement::stock::ARefaire` | `engagement/src/stock.rs` |
| case perdue d'une carte, et le mois où elle se ressaisit | `engagement::stock::CasePerdue` | `engagement/src/stock.rs` |
| ce qu'une forme lue en partie a perdu | `socle::forme::Perdu` | `socle/src/forme.rs` |
| lignes d'un mois | `routes::etapes::LignesDuMois` | `routes/src/etapes.rs` |
| carte d'un mois sans ligne, avec son refus, pour elle seule | `routes::etapes::LigneRefusee` | `routes/src/etapes.rs` |
| ce que les étapes du mois lisent d'une carte en saisie, sans rien calculer | `routes::etapes::LuParLesEtapes` | `routes/src/etapes.rs` |
| DPAE à faire | `routes::etapes::EmbauchesADeclarer` | `routes/src/etapes.rs` |
| mois déclaré et corrigé depuis | `declarations::changements_contrat::MoisCorrige` | `declarations/src/changements_contrat.rs` |
| cartes importées d'un mois | `import::mois::CartesImportees` | `import/src/mois.rs` |
| mois avec les brouillons de ses cartes validées | `routes::mois::BrouillonsDuMois` | `routes/src/mois.rs` |
| ancienneté qu'une validation pose sur la fiche de son salarié | `routes::fiches::AncienneteAPoser` | `routes/src/fiches.rs` |
| cartes de l'écran d'un mois | `engagement::etats::CartesDeLEcran` | `engagement/src/etats.rs` |
| numéros de contrat déjà pris d'une année | `engagement::numeros::Pris` | `engagement/src/numeros.rs` |
| clé d'une paie versée | `CleDePaieVersee` | `engagement/src/importe.rs` |
| numéro de bulletin | `NumeroDeBulletin` | `engagement/src/numeros.rs` |
| numéro d'un certificat Congés Spectacles | `NumeroDeCertificat` | `engagement/src/numeros.rs` |
| numéro d'un avenant au contrat | `NumeroDAvenant` | `engagement/src/numeros.rs` |
| rang d'une ligne parmi celles de sa carte | `RangDeLigne` | `engagement/src/ligne.rs` |
| rang d'un engagement dans l'écran de son mois | `RangDansLeMois` | `engagement/src/saisie.rs` |
| place où un engagement est écrit | `PlaceEcrite` | `engagement/src/stock.rs` |
| rang d'une ligne dans son état | `RangDansLEtat` | `documents/src/tableaux_export.rs` |
| numéro d'une écriture comptable | `NumeroDEcriture` | `documents/src/etats_compta.rs` |
| version d'un engagement | `VersionDeLEngagement` | `engagement/src/stock.rs` |
| numéro d'objet spectacle | `NumeroObjetSpectacle` | `droit/src/fiche.rs` |
| IDCC | `Idcc` | `officiel/src/idcc.rs` |
| identifiant d'organisme | `IdentifiantDOrganisme` | `droit/src/organismes.rs` |
| référence d'un contrat chez l'organisme | `ReferenceDeContrat` | `droit/src/organismes.rs` |
| contrats saisis chez les organismes | `Saisies` | `droit/src/organismes.rs` |
| référence d'une adhésion | `ReferenceDAdhesion` | `droit/src/organismes.rs` |
| code caisse | `CodeCaisse` | `droit/src/organismes.rs` |
| salarié | `IdSalarie` | `droit/src/contexte.rs` |
| salarié désigné | `SalarieDesigne` | `droit/src/contexte.rs` |
| spectacle | `IdSpectacle` | `droit/src/contexte.rs` |
| compagnie | `IdDeCompagnie` | `compagnie/src/installation.rs` |
| dossier rattaché | `DossierRattache` | `compagnie/src/installation.rs` |
| boîte du poste | `BoiteDuPoste` | `compagnie/src/problemes.rs` |
| couleur d'une compagnie | `CouleurDeCompagnie` | `compagnie/src/installation.rs` |
| PCS-ESE, dite « Code Insee » à l'écran : celle du métier, ou celle que la compagnie lui donne | `CodePcsEse`, `MetiersCrees::codes_insee` | `droit/src/fiche.rs` |
| code emploi déclaré | `CodeEmploiFt` | `droit/src/fiche.rs` |
| matricule | `Matricule` | `droit/src/fiche.rs` |
| licence | du texte | — |
| nationalité déclarée | `CodeNationalite` | `droit/src/fiche.rs` |
| code NAF, code postal | `CodeNaf`, `CodePostal`, `CodePostalDuSalarie` | `droit/src/fiche.rs` |
| pays | `CodePays` | `socle/src/pays.rs` |
| pays de résidence hors du système postal français | `PaysHorsDuSystemePostal` | `socle/src/pays.rs` |
| adresse d'un salarié hors du système postal français | `ResidenceALEtranger`, `CodeDeDistributionALEtranger` | `droit/src/fiche.rs` |
| où habite un salarié | `Residence` | `droit/src/fiche.rs` |
| domicile fiscal d'un salarié, en France ou hors de France | `DomicileFiscal` | `droit/src/fiche.rs` |
| retenue à la source d'un salarié domicilié hors de France | `RetenueALaSource` | `droit/src/fiche.rs` |
| lieu de mission | `LieuDeMission` | `droit/src/missions.rs` |
| territoire hors métropole d'une ligne de frais | `TerritoireHorsMetropole` | `engagement/src/ligne.rs` |
| palier de l'affectation sur un même lieu de travail | `PalierDAffectation` | `engagement/src/ligne.rs` |
| entrées de la limite des frais | `EntreesDesFrais` | `engagement/src/lib.rs` |
| ce qu'une ligne de frais à limite lit hors d'elle au jour de sa limite | `AuJourDesFrais` | `engagement/src/lib.rs` |
| limites d'exonération des frais à un jour | `LimitesDesFrais` | `engagement/src/lib.rs` |
| lieu déjà écrit qui ressemble à ce qu'on tape | `LieuQuiRessemble` | `engagement/src/affectation.rs` |
| monnaie | `CodeMonnaie` | `droit/src/missions.rs` |
| ce que le salarié a eu gratuitement un jour à l'étranger | `Gratuites`, `RepasOfferts` | `droit/src/missions.rs` |
| commune | `CodeInsee` | `droit/src/fiche.rs` |
| courriel | `Courriel` | `droit/src/fiche.rs` |
| code de demande | `CodeDeDemande` | `documents/src/fiche_questionnaire.rs` |
| numéro Congés Spectacles d'un salarié, ou qu'il n'en a pas | `NumeroCongesSpectacles` | `droit/src/fiche.rs` |
| question de « Remplir ma fiche » | `Question`, `QuestionDeclaree`, `FormeDeReponse` | `documents/src/fiche_questionnaire.rs` |
| réponse « je n'en ai pas » qu'une question de « Remplir ma fiche » propose | `AucunPropose` | `documents/src/fiche_questionnaire.rs` |
| formulaire publié de « Remplir ma fiche » | `FormulairePublie` | `documents/src/fiche_questionnaire.rs` |
| communes publiées de « Remplir ma fiche » | `CommunesPubliees` | `documents/src/fiche_questionnaire.rs` |
| communes de naissance publiées de « Remplir ma fiche » | `NaissancesPubliees` | `documents/src/fiche_questionnaire.rs` |
| lien de « Remplir ma fiche » | `LienDeFiche` | `documents/src/fiche_questionnaire.rs` |
| exemple chiffré de la déduction forfaitaire | `ExempleDfs` | `documents/src/fiche_questionnaire.rs` |
| réponse à une question | `Reponse`, `ReponseLue`, `FicheDesReponses` | `documents/src/fiche_questionnaire.rs` |
| identifiant de courriel | `IdDeCourriel` | `envois/src/envoi.rs` |
| courriel envoyé | `envois::envoi::Message<Pour>` | `envois/src/envoi.rs` |
| expéditeur d'un courriel lu | `envois::courriel_lecture::Expediteur` | `envois/src/courriel_lecture.rs` |
| version du logiciel | `compagnie::maj::VersionDuLogiciel` | `compagnie/src/maj.rs` |
| version de la forme du coffre | `compagnie::coffre::VersionDuCoffre` | `compagnie/src/coffre.rs` |
| ce qu'un fichier scellé par le coffre | `compagnie::coffre::Deprotege` | `compagnie/src/coffre.rs` |
| paramètres de la dérivation du mot de passe du logiciel | `compagnie::coffre::ParametresDuCoffre` | `compagnie/src/coffre.rs` |
| qui ouvre le coffre d'une compagnie, donc le seul mot de passe du logiciel qu'elle accepte | `compagnie::demande::QuiOuvre` | `compagnie/src/demande.rs` |
| demande du mot de passe du logiciel | `compagnie::demande::DemandeDuMotDePasse` | `compagnie/src/demande.rs` |
| échec d'une mise à jour | `EchecDeMiseAJour` | `compagnie/src/maj.rs` |
| ce que l'éditeur apprend d'une mise à jour qui n'aboutit pas | `EchecPourLEditeur` | `compagnie/src/maj.rs` |
| catalogue des fictives d'une version | `CatalogueDesFictives`, `FictiveDuCatalogue` | `compagnie/src/installation.rs` |
| ce qu'un clic demande d'une fictive livrée | `DemandeDeFictive` | `compagnie/src/maj.rs` |
| avancement d'une fictive qui se télécharge | `AvancementDesFictives` | `compagnie/src/maj.rs` |
| numéro du ticket qui suit un retour chez l'éditeur | `NumeroDeTicket` | `compagnie/src/editeur.rs` |
| système | `Systeme` | `compagnie/src/maj.rs` |
| clé d'archive | `CleDArchive` | `compagnie/src/maj.rs` |
| lieu où tourne une installation | `LieuDuLogiciel` | `compagnie/src/demo.rs` |
| conditions d'utilisation, lues dans la page du site | `ConditionsDUtilisation` | `routes/src/accueil/conditions.rs` |
| version des conditions d'utilisation | `VersionDesConditions` | `routes/src/accueil/conditions.rs` |
| acceptation des conditions par une installation | `AcceptationDesConditions` | `routes/src/accueil/conditions.rs` |
| porte d'un dépôt chez un organisme | `envois::branchement::Porte` | `envois/src/branchement.rs` |
| dépôt ouvert le jour réel de la machine | `envois::branchement::AuJourDuJour` | `envois/src/branchement.rs` |
| escalier d'une route qui va à un organisme | `routes::guichet::Escalier` | `routes/src/guichet.rs` |
| ce que la porte sert d'une route | `Service` | `routes/src/lib.rs` |
| ce qu'une compagnie au monde va chercher à la boîte d'un organisme | `ALaBoite`, `Rapporte` | `envois/src/releve_retours.rs` |
| la relève en deux temps, la seule forme d'un geste qui va chercher la réponse d'un organisme | `routes::guichet::AChercher`, `ApresLaBoite` | `routes/src/guichet.rs` |
| ce que l'aller a lu de la liste d'une plate-forme | `PlageListee`, `PieceRatee` | `envois/src/releve_retours.rs` |
| numéro d'ordre d'un signalement tel qu'il arrive à la marche qui l'écrit | `OrdreDuSignalement` | `routes/src/imprevus.rs` |
| ce que l'ouverture prépare avant de montrer la compagnie, puis ce que son passage fait, décidé sur ce que sa marche lit | `Preparee`, `DecisionDuPassage`, `LesCanaux`, `RetoursAChercher`, `RetoursDesCanaux` | `routes/src/gestes/ouverture.rs` |
| un dépôt parti que sa phrase attend | `Parti` | `routes/src/depots.rs` |
| marque qu'une marche pose sur ce qu'elle décide et que les marches d'après finissent | `routes::guichet::Marque`, `Marquable`, `Registre`, `EnCours` | `routes/src/guichet.rs` |
| lettre au guichet | `routes::guichet::AuGuichet`, `DeclarationAuGuichet` | `routes/src/guichet.rs` |
| garde de l'horloge | `routes::horloge::HorlogeFictive` | `routes/src/horloge.rs` |
| ce que la marche qui poste rend | `Preparation`, `Postee`, `Agrafee` | `routes/src/gestes/depot_acte.rs` |
| ce qu'un dépôt réel peut avoir d'anormal, et que la personne a lu | `routes::gestes::depot_acte::Anormal` | `routes/src/gestes/depot_acte.rs` |
| demandes de taux de PAS qui partent l'une après l'autre | `Demandes`, `routes::gestes::depot_acte::DemandeEcrite`, `Ensuite`, `TourDuDepot` | `routes/src/gestes/depot_acte.rs` |
| lettre d'un dépôt, telle que la préparation l'a décidée | `envois::depot_acte::LettreDeDepot` | `envois/src/depot_acte.rs` |
| ce que la ligne du journal dira d'un dépôt, accepté ou refusé | `envois::depot_acte::DetailDuDepot` | `envois/src/depot_acte.rs` |
| sorte d'une copie | `SorteDeCopie` | `compagnie/src/installation.rs` |
| clé d'incident | `CleDIncident` | `compagnie/src/incidents.rs` |
| incidents qu'un envoi emporte : tous, ou les seuls graves | `Emporte` | `compagnie/src/incidents.rs` |
| canal d'un incident de la page | `CanalDeLaPage` | `compagnie/src/incidents.rs` |
| témoin de la séance d'une fenêtre | `Temoin` | `compagnie/src/fermeture.rs` |
| ce que la fenêtre sait du témoin d'une séance d'avant | `TemoinLu` | `compagnie/src/fermeture.rs` |
| ce qu'un incident déjà parti a été revu sur le poste depuis son départ, dans le délai d'un doublon compté depuis ce départ | `DepuisLeDepart` | `compagnie/src/incidents.rs` |
| la configuration du signalement d'un poste | `ConfigDiagnostic` | `compagnie/src/incidents.rs` |
| origine d'un appel | `OrigineDeLAppel` | `compagnie/src/diagnostic.rs` |
| numéro de poste | `NumeroDePoste` | `compagnie/src/incidents.rs` |
| signal de vie d'un poste | `compagnie::signal_de_vie::BilanDeVie` | `compagnie/src/signal_de_vie.rs` |
| origine de l'identité du poste | `OrigineDeLIdentite` | `compagnie/src/editeur.rs` |
| secret | `Secret` | `socle/src/secret.rs` |
| numéro de retour | `NumeroDeRetour` | `compagnie/src/editeur.rs` |
| identifiant d'un message | `IdDeMessage` | `compagnie/src/problemes.rs` |
| ce qu'une suppression de message a effacé : partout, ici seulement, ou déjà faite | `Suppression` | `compagnie/src/problemes.rs` |
| numéro d'un message de l'éditeur | `NumeroDeMessage` | `compagnie/src/editeur.rs` |
| message de l'éditeur à un poste, que la boîte de bienvenue montre tant qu'il le diffuse | `MessageDeLEditeur` | `compagnie/src/problemes.rs` |
| le chrono des problèmes réglés | `ChronoDesProblemes` | `compagnie/src/editeur.rs`, `compagnie/src/problemes.rs` |
| étiquette de caviardage | `EtiquetteDeCaviardage` | `compagnie/src/incidents.rs` |
| identifiant de la DILA | `IdDila` | `officiel/src/dila.rs` |
| identifiant d'un article de LEGI | `Legiarti` | `officiel/src/dila.rs` |
| identifiant d'un article de KALI, un article de convention | `Kaliarti` | `officiel/src/dila.rs` |
| article d'un code sur Légifrance, que la source d'une valeur cite | `ArticleDeLegifrance` | `officiel/src/dila.rs` |
| numéro d'un article de code | `ArticleDeCode` | `officiel/src/dila.rs` |
| code de loi dont une source cite un article, sous le nom de l'entrepôt LEGI | `CodeDeLoi` | `officiel/src/dila.rs` |
| livraison de la DILA | `LivraisonDila` | `textes/src/releve/entrepot_dila.rs` |
| taux qui rend un salaire net pour une indemnité journalière (accident du travail, maternité) | `TauxForfaitaire` | `droit/src/grammaire/mesures/indemnites_journalieres.rs` |
| ce qui arrive à un article de loi relevé : il change, se corrige, s'abroge | `SortDUnArticle` | `textes/src/releve/codes/sonnerie.rs` |
| articles de loi suivis : ceux que garde le relevé et ceux que cite une donnée | `ArticlesSuivis`, `ArticleDeLoi` | `textes/src/releve/codes.rs` |
| ce qu'une personne sait d'un texte cité : quand le relire, ou pourquoi il ne changera plus | `Relecture` | `textes/src/veille.rs` |
| comment ce que fonde un texte se suit d'office : ses conventions, ses pages, et ce que rien ne suit | `Veilles` | `textes/src/veille.rs` |
| phrase d'un texte déposé, et la valeur qu'elle fonde | `Citee` | `textes/src/veille.rs` |
| ce qui fonde les blocs des pages du site écrites à la main, et une page avec ses textes posés | `TextesDesPages`, `TextesDUnBloc`, `PageDuSite` | `textes/src/veille.rs` |
| trou dans les livraisons de LEGI | `TrouAvantLesServies` | `textes/src/releve/codes.rs` |
| état d'un texte de la DILA | `EtatDuTexteDila` | `officiel/src/dila.rs` |
| type d'une capture | `TypeDeCapture` | `compagnie/src/problemes.rs` |
| rubrique de la norme | `RubriqueDeLaNorme` | `droit/src/natures.rs` |
| comment une valeur écrite dans une déclaration se lit | `FormeEnClair` | `declarations/src/formats.rs` |
| bloc de la norme DSN | `BlocDeLaNorme` | `droit/src/natures.rs` |
| rangée d'une déclaration en clair | `RangeeEnClair` | `declarations/src/en_clair.rs` |
| zone du dessin d'enregistrement de la DPAE | `ZoneDuDessin` | `declarations/src/dpae.rs` |
| nom de fichier | `NomDeFichier` | `socle/src/fichiers.rs` |
| chemin relatif | `CheminRelatif` | `socle/src/fichiers.rs` |
| nom d'un fichier d'export | `documents::etats_paie::NomDExport` | `documents/src/etats_paie.rs` |
| chemin d'un texte déposé | `droit::source::CheminDepose` | `droit/src/source.rs` |
| texte qu'une source cite | `droit::source::TexteCite` | `droit/src/source.rs` |
| dossier de la sauvegarde dans le Drive | `compagnie::sauvegarde::DossierDuDrive` | `compagnie/src/sauvegarde.rs` |
| identité d'une compagnie sur le Drive | `compagnie::sauvegarde::IdentiteSurLeDrive` | `compagnie/src/sauvegarde.rs` |
| marque du dossier d'une compagnie dans le Drive | `envois::drive::MarqueDuDossier` | `envois/src/drive.rs` |
| poste nommé sur le Drive | `compagnie::sauvegarde::PosteSurLeDrive` | `compagnie/src/sauvegarde.rs` |
| main sur le Drive d'une compagnie | `compagnie::sauvegarde::LaMain` | `compagnie/src/sauvegarde.rs` |
| ce poste n'a pas la main | `compagnie::sauvegarde::SansLaMain` | `compagnie/src/sauvegarde.rs` |
| geste « Prendre la main » que le bandeau propose à côté de ce qui persiste de la sauvegarde | `routes::veille::PrendreLaMain` | `routes/src/veille.rs` |
| Drive lu, que le moteur garde pour la session de la compagnie | `routes::drive::DriveLu` | `routes/src/drive.rs` |
| ce qui tient une compagnie ouverte | `routes::enveloppe::LacherLaCompagnie` | `routes/src/enveloppe.rs` |
| récupération du Drive par « Prendre la main » quand un autre poste tient la main | `compagnie::recuperation::Recuperation` | `compagnie/src/recuperation.rs` |
| main sur le dossier du Drive qu'une reprise allée au bout garde | `compagnie::restauration::MainDeLaReprise` | `compagnie/src/restauration.rs` |
| sous-dossier du Drive | `envois::drive::SousDossier` | `envois/src/drive.rs` |
| dossier du Drive demandé par son identifiant | `envois::drive::DossierEnPlace` | `envois/src/drive.rs` |
| dossier sous la racine du Drive, tel que la vue le montre | `compagnie::sur_le_drive::DossierVu` | `compagnie/src/sur_le_drive.rs` |
| fichiers d'un dossier du Drive, par nom, homonymes compris | `envois::drive::FichiersDuDossier` | `envois/src/drive.rs` |
| corbeille du Drive, à part du client | `envois::drive::Corbeille` | `envois/src/drive.rs` |
| reprise du Drive pas finie sur ce poste | `compagnie::restauration::RepriseEnCours` | `compagnie/src/restauration.rs` |
| geste d'un écran de la reprise du Drive | `GesteDeLaReprise` | `routes/src/accueil/drive.rs` |
| geste de l'écran du Drive d'une compagnie | `GesteDuDrive` | `routes/src/drive.rs` |
| provenance du coffre d'une compagnie restaurée | `compagnie::restauration::OrigineDuCoffre` | `compagnie/src/restauration.rs` |
| ce que la page fait de la réponse d'un geste | `ApresLeGeste` | `routes/src/ecran.rs` |
| un geste qui n'a pas fini et se refait, avec son délai | `Attente` | `routes/src/ecran.rs` |
| ce qu'on attend d'un dépôt pas encore tranché | `routes::depots::AttenteDuRetour`, `routes::depots::SuiviDuRetour` | `routes/src/depots.rs` |
| déplacement du logiciel demandé, qui attend de partir | `compagnie::deplacement::Demande` | `compagnie/src/deplacement.rs` |
| ce que la vérification d'un déplacement conclut | `compagnie::deplacement::Verdict` | `compagnie/src/deplacement.rs` |
| déplacement du logiciel en cours | `compagnie::deplacement::DeplacementEnCours` | `compagnie/src/deplacement.rs` |
| étape d'un déplacement en cours | `compagnie::deplacement::Etape` | `compagnie/src/deplacement.rs` |
| charge du déplacement du logiciel | `ChargeDeplacer` | `routes/src/accueil/deplacement.rs` |
| ce que rend « rendre le logiciel portable » | `LogicielPortable` | `routes/src/accueil/deplacement.rs` |
| ce qu'un déplacement en cours est pour une installation | `compagnie::deplacement::Ici` | `compagnie/src/deplacement.rs` |
| issue d'un déplacement | `compagnie::deplacement::Issue` | `compagnie/src/deplacement.rs` |
| dernier déplacement du logiciel, ou la fin de celui qui vient de se faire | `compagnie::deplacement::Dernier` | `compagnie/src/deplacement.rs` |
| geste de la boîte « Le logiciel sur ce poste » | `VersLeDossier` | `routes/src/accueil/deplacement.rs` |
| sorte d'une erreur de Google pour un fichier demandé | `envois::drive::SorteDErreur` | `envois/src/drive.rs` |
| pourquoi une restauration s'est arrêtée en route | `compagnie::restauration::ArretDeLaRestauration` | `compagnie/src/restauration.rs` |
| verrou d'une restauration du Drive sur un dossier | `compagnie::restauration::VerrouDeRestauration` | `compagnie/src/restauration.rs` |
| entrée mise de côté au tri d'un import | `import::tri::MiseDeCote` | `import/src/tri.rs` |
| raison d'une mise de côté | `import::tri::RaisonDeMiseDeCote` | `import/src/tri.rs` |
| titre d'un contrat que PuppetPaie fabrique | `documents::contrat_ecrit::TitreDeContrat` | `documents/src/contrat_ecrit.rs` |
| clé de dépôt du banc | `routes::scenario::CleDeDepot` | `routes/src/scenario.rs` |
| fichier d'une pièce du banc | `routes::scenario::FichierDeLaPiece` | `routes/src/scenario.rs` |
| geste joué par le rejeu et ce qu'il a pris | `routes::scenario::GesteRejoue` | `routes/src/scenario.rs` |
| temps d'une sorte de geste au rejeu | `routes::scenario::TempsDUneSorte` | `routes/src/scenario.rs` |
| ce que joue un geste du scénario | `routes::scenario::CeQueJoueLeGeste` | `routes/src/scenario.rs` |
| différence entre deux formes écrites | `socle::ecriture::Difference` | `socle/src/ecriture.rs` |
| une valeur rendue sans ses cases vides | `socle::ecriture::SansLesVides` | `socle/src/ecriture.rs` |
| empreinte | `Empreinte` | `socle/src/fichiers.rs` |
| empreinte d'une saisie | `EmpreinteDeSaisie` | `socle/src/fichiers.rs` |
| empreinte courte | `EmpreinteCourte` | `socle/src/fichiers.rs` |
| empreinte MD5 | `EmpreinteMd5` | `envois/src/drive.rs` |
| identifiant de flux | `IdDeFlux` | `envois/src/retours.rs` |
| identifiant d'un envoi | `IdDEnvoi` | `envois/src/journal.rs` |
| nature d'un retour | `NatureDuRetour` | `envois/src/retours.rs` |
| identifiant d'un retour | `IdDuRetour` | `envois/src/retours.rs` |
| clé d'un retour | `CleDuRetour` | `envois/src/retours.rs` |
| format d'une pièce de retour | `FormatDuRetour` | `envois/src/retours.rs` |
| pièce de retour qui ne se lit pas | `PieceIllisible` | `envois/src/retours.rs` |
| type d'une information collective | `TypeDInformationCollective` | `envois/src/retours.rs` |
| genre d'un retour métier OC | `GenreDeRetourOc` | `envois/src/retours.rs` |
| canal des retours | `CanalDesRetours` | `envois/src/releve_retours.rs` |
| ce que Google dit de son erreur par sa raison, lue à la porte | `RaisonDeGoogle` | `envois/src/drive.rs` |
| sorte d'un refus de la boîte courriel | `SorteDeRefusDeLaBoite` | `envois/src/courriel.rs` |
| comment le logiciel s'identifie à la boîte courriel : son mot de passe, ou un jeton de Microsoft | `Identification` | `envois/src/courriel.rs` |
| ce qui ouvre la boîte courriel, tel que son client le reçoit | `CleDeLaBoite` | `envois/src/courriel.rs` |
| ce que le coffre garde pour la boîte courriel : un mot de passe, ou l'accord donné chez Microsoft | `SecretDeLaBoite` | `compagnie/src/boite.rs` |
| ce qu'un tiers (Google, Microsoft) demande pour autoriser le logiciel par le navigateur | `DemandeDAutorisation` | `envois/src/autorisation.rs` |
| un tiers (Google, Microsoft) qu'un faux remplace dans l'atelier et les essais | `TiersImite` | `envois/src/redirection.rs` |
| le code que l'accord de la personne donne, à échanger contre un jeton | `CodeRecu` | `envois/src/autorisation.rs` |
| l'application déclarée chez Microsoft, telle qu'on l'appelle | `microsoft::Application` | `envois/src/microsoft.rs` |
| les jetons d'une boîte chez Microsoft : l'accès, et le rafraîchissement neuf | `microsoft::Jetons` | `envois/src/microsoft.rs` |
| serveurs d'une boîte courriel | `Serveurs` | `envois/src/courriel.rs` |
| les serveurs qui valent pour une adresse de boîte courriel | `ServeursDeLaBoite` | `compagnie/src/boite.rs` |
| messagerie dont la page d'aide est déposée, ses serveurs et leurs ports | `Messagerie`, `ServeursDeLaPage`, `Port` | `droit/src/messageries.rs`, `socle/src/valeur_de_texte.rs` |
| une demande de la page dans un onglet du navigateur, sans serveur | `DemandeDeLOnglet` | `moteur/src/interface/onglet.rs` |
| ce que fait « choisir un dossier », un geste de la fenêtre | `moteur::interface::ChoisirUnDossier` | `moteur/src/interface/mod.rs` |
| fournisseur du modèle de l'assistant | `Fournisseur` | `envois/src/assistant.rs` |
| chez qui l'assistant demande : le fournisseur et son adresse | `Chez` | `envois/src/assistant.rs` |
| ce qui se dit dans une conversation : la personne, le modèle, le résultat d'un outil | `Pas` | `envois/src/assistant.rs` |
| une réponse du modèle, et pourquoi elle s'arrête | `Tour`, `Fin` | `envois/src/assistant.rs` |
| une route que le modèle demande | `Appel` | `envois/src/assistant.rs` |
| les réglages de l'assistant d'une compagnie | `Reglages` | `compagnie/src/assistant.rs` |
| le rond de l'assistant | `BoutonDeLAssistant` | `routes/src/assistant.rs` |
| le canal du mot de passe d'une route que l'assistant fait servir | `compagnie::demande::ParLaFenetre` | `compagnie/src/demande.rs` |
| ce qui arrête un envoi SMTP | `ArretDeLEnvoi` | `envois/src/courriel.rs` |
| ce qu'on faisait quand un organisme ou Google a mal répondu | `CeQuOnFaisait` | `envois/src/transport.rs` |
| plage d'un relevé des retours | `PlageDuReleve` | `envois/src/releve_retours.rs` |
| jusqu'où le dernier relevé complet a lu | `ReleveComplet` | `envois/src/releve_retours.rs` |
| cadence d'un service de recherche | `Cadence` | `envois/src/releve_retours.rs` |
| étape d'une ouverture et ce qu'elle a duré | `EtapeMesuree` | `routes/src/gestes/ouverture.rs` |
| plate-forme de net-entreprises | `EnvironnementNetEntreprises` | `envois/src/releve_retours.rs` |
| ce qu'une relève a à dire | `ADire` | `envois/src/suites.rs` |
| verdict | `Verdict` | `envois/src/retours.rs` |
| compte rendu d'un test de dépôt | `CompteRenduDuTest` | `envois/src/retours.rs` |
| statut d'un retour | `StatutDuRetour` | `envois/src/retours.rs` |
| catégorie d'une anomalie | `CategorieDAnomalie` | `envois/src/retours.rs` |
| type d'un rapport de dépôt | `TypeDeRapport` | `envois/src/retours.rs` |
| codes d'un compte rendu | huit listes de codes, nommées dans le détail | `envois/src/retours.rs` |
| type d'un paramètre NEOReS | `TypeDeParametreNeores` | `droit/src/contexte.rs` |
| identifiant Drive | `IdDrive` | `envois/src/drive.rs` |
| adresse | `Url` | `socle/src/adresse.rs` |
| un POST du module que l'hôte du navigateur fait vers le filet | `DemandeALHote` | `disque/src/garde_reseau.rs` |
| l'archive d'une fictive que le moteur de l'onglet demande à l'hôte du navigateur de télécharger, et le dossier où la déballer | `ATelecharger` | `compagnie/src/maj.rs` |
| un envoi parti en fond, dans la fenêtre | `EnvoiEnFond` | `routes/src/envois_en_fond.rs` |
| où un envoi parti en fond se dit, en plus du bandeau | `PlaceDeLEnvoi` | `routes/src/envois_en_fond.rs` |
| ce qu'un envoi parti en fond emporte de son étape, nommé au départ | `CeQuiPartDeLEtape` | `routes/src/envois_en_fond.rs` |
| ce que les envois en fond disent d'un mois à sa lecture | `EnvoisDuMois` | `routes/src/envois_en_fond.rs` |
| les envois partis en fond d'une compagnie, que la fenêtre garde | `EnvoisEnFond` | `routes/src/envois_en_fond.rs` |
| numéro d'un envoi parti en fond | `NumeroDEnvoi` | `routes/src/envois_en_fond.rs` |
| où en est le mois, le cadre sous lui | `OuEnEstLeMois` | `routes/src/etapes.rs` |
| étape d'un passage de la veille, telle que l'ouverture l'écrit en y entrant | `routes::gestes::ouverture::Etape` | `routes/src/gestes/ouverture.rs` |
| où en est le passage de la veille, que la page relit chaque seconde | `EtapeDeLaVeille` | `moteur/src/interface/veille.rs` |
| sauvegarde qui suit un geste | `SauvegardeQuiSuit` | `routes/src/veille.rs` |
| dépôt des mises à jour | `DepotDesMisesAJour` | `compagnie/src/maj.rs` |
| version de la norme | `VersionDeLaNorme` | `droit/src/natures.rs` |
| fraction | `Fraction` | `droit/src/natures.rs` |
| numéro d'ordre | `NumeroDOrdre` | `droit/src/natures.rs` |
| identifiant de déclaration | `IdentifiantDeDeclaration` | `droit/src/natures.rs` |
| code risque AT/MP | `CodeRisqueAt` | `droit/src/bareme.rs` |
| arrêté de tarification AT/MP d'une année : ses codes risque et leurs taux | `ArreteDeTarification` | `droit/src/grammaire/mesures/risques.rs` |
| code Urssaf de la DPAE | `CodeUrssafDpae` | `droit/src/urssaf.rs` |
| organisme que la DSN paie, tel que le barème le nomme | `OrganismeDeLaDsn` | `droit/src/organismes.rs` |
| code du service de santé au travail | `CodeMedecine` | `droit/src/fiche.rs` |
| identifiant d'un service de prévention et de santé au travail | `IdentifiantSpst` | `droit/src/fiche.rs` |
| identifiant du taux de PAS | `IdentifiantDuTauxPas` | `droit/src/pas.rs` |
| clé d'un contrat d'organisme | `CleDeContrat` | `droit/src/organismes.rs` |
| contrat d'organisme qu'un texte donne entier aux intermittents | `ContratDonne` | `droit/src/organismes.rs` |
| organisme qu'une convention nomme pour une garantie des permanents, ou son silence | `OrganismeDUnPermanent` | `droit/src/organismes.rs` |
| code d'une option de santé, tel que l'organisme l'écrit | `CodeOption` | `droit/src/organismes.rs` |
| code d'une liste de la norme DSN, qu'une nature fixe | `CodeDUneListe` | `droit/src/natures.rs` |
| accord de salaires | `AccordDeSalaires` | `droit/src/minima.rs` |
| classe d'un échec noté | `ClasseNotee` | `socle/src/echec.rs` |
| case d'une saisie qu'un refus nomme | `CaseDeLaSaisie` | `socle/src/echec.rs` |
| saisie lue en douceur | `SaisieDouce` | `socle/src/forme.rs` |
| ce qui s'écarte de la charge de `droits-des-pieces`, en phrases qui disent quoi taper, sous chaque case et chaque rangée, et le rang envoyé de chaque rangée gardée | `Ecartees` | `routes/src/accueil/droits_des_pieces.rs` |

## Le métier

| notion | son type | déclaré dans |
|---|---|---|
| engagement | `Engagement` | `engagement/src/lib.rs` |
| contrat | aucun type | — |
| contrat déclaré ou attesté | `ContratDeclare` | — |
| acte d'un contrat parti | `envois::ligne::ActeDuContrat` | `envois/src/ligne.rs` |
| ce qu'est un papier parti parmi ceux de son contrat, la seule clé qui le place | `envois::ligne::PieceDuContrat` | `envois/src/ligne.rs` |
| contrats du mois dans la boîte des contrats | `routes::contrats::ContratASigner` | `routes/src/contrats.rs` |
| papier noté signé ou pas signé | `routes::contrats::PapierVise` | `routes/src/contrats.rs` |
| papier déjà parti, réimprimé ou renvoyé tel quel | `routes::contrats::PapierRessorti` | `routes/src/contrats.rs` |
| état d'un papier à signer (à faire signer, en attente, signé) | `routes::contrats::EtatDuPapier` | `routes/src/contrats.rs` |
| les versions d'un contrat | `routes::contrats::ChargeVersions` | `routes/src/contrats.rs` |
| ce qui est parti pour la DPAE d'une embauche | `routes::partis_et_revenus::ChargeDpaePartie` | `routes/src/partis_et_revenus.rs` |
| ce qui est parti pour la DSN d'un mois | `routes::partis_et_revenus::DsnPartie` | `routes/src/partis_et_revenus.rs` |
| une lecture d'un salarié pour un mois | `routes::etapes::ChargeDuSalarieDuMois` | `routes/src/etapes.rs` |
| le journal des gestes de la compagnie | `routes::journal_des_gestes::GesteNote` | `routes/src/journal_des_gestes.rs` |
| boîte des documents à envoyer | `routes::documents::ChargeEnvoiApercu` | `routes/src/documents.rs` |
| bulletin ou certificat d'une paie validée, regardé sans rien envoyer | `routes::documents::ApercuDUnPapier` | `routes/src/documents.rs` |
| bulletin en clair d'une paie | `documents::bulletin::RangeeDuBulletin` | `documents/src/bulletin.rs` |
| le net imposable d'une paie et l'impôt qu'elle retient | `engagement::annee::Impose` | `engagement/src/annee.rs` |
| ce que les bulletins de l'année disent à l'impôt, leur cumul annuel | `engagement::cumul_du_bulletin::DitALImpot` | `engagement/src/cumul_du_bulletin.rs` |
| détail des cotisations d'une paie, celui de l'annexe du modèle complet et du bulletin en clair | `documents::bulletin::RangeeDuDetail` | `documents/src/bulletin.rs` |
| papier qui partirait, regardé avant l'envoi | `routes::contrats::ChargePapier` | `routes/src/contrats.rs` |
| état des papiers à signer d'un engagement | `engagement::etats::EtatDesPapiers` | `engagement/src/etats.rs` |
| ce qu'il reste à faire signer d'un engagement | `engagement::etats::AFaire` | `engagement/src/etats.rs` |
| papier parti à signer | `engagement::departs::Papier` | `engagement/src/departs.rs` |
| papiers dont la décision attend la réponse | `envois::etats::PapiersQuiAttendent` | `envois/src/etats.rs` |
| acte qu'une case exige | `droit::cases_des_fiches::ActeExigeant` | `droit/src/cases_des_fiches.rs` |
| marqueur | `droit::marqueurs::Marqueur` | `droit/src/marqueurs.rs` |
| modèle de contrat choisi | `IdDeModele` | `engagement/src/carte.rs` |
| champ qu’un modèle de contrat peut citer | `documents::contrat_ecrit::ChampCitable` | `documents/src/contrat_ecrit.rs` |
| carte que le calcul lit | `CarteLue`, `LectureDesCartes`, `PourLaComparaison` | `engagement/src/carte.rs`, `engagement/src/lib.rs`, `engagement/src/ecarts.rs` |
| ce qui ouvre une case d'une structure | `droit::fiche::Ouverture` | `droit/src/fiche.rs` |
| fait qui ouvre une case de la carte | `FaitQuiOuvre` | `engagement/src/carte.rs` |
| fait de la fin qu'un motif appelle | `droit::permanents::FaitDeRupture` | `droit/src/permanents.rs` |
| brut d'un mois du salaire de référence d'une indemnité de fin de contrat | `droit::permanents::BrutDuMoisDeReference` | `droit/src/permanents.rs` |
| carte d'un engagement telle que la route la rend | `routes::mois::CarteRendue` | `routes/src/mois.rs` |
| carte du mois, telle que la route `saisie` la rend | `routes::mois::CarteDuMois` | `routes/src/mois.rs` |
| ce que montre une carte ouverte du mois | `routes::mois::CarteOuverte` | `routes/src/mois.rs` |
| les cases d'une carte, chacune entière | `routes::mois::CasesDeLaCarte` | `routes/src/mois.rs` |
| ligne de paie d'une carte telle que la route la rend | `routes::mois::LigneRendue` | `routes/src/mois.rs` |
| mots de la boîte du montant visé, autour de sa case et de la liste de ce qui se vise | `routes::mois::MotsDeLaVisee` | `routes/src/mois.rs` |
| une ligne de la boîte qui date le changement d'une fiche | `routes::fiches::ecriture::LigneADater` | `routes/src/fiches/ecriture.rs` |
| faute qui empêche les lignes d'une carte de se rendre en entier, dite une fois sur la carte | `routes::mois::FauteDesLignes` | `routes/src/mois.rs` |
| ce qui se vise d'une paie | `engagement::viser::Cible` | `engagement/src/viser.rs` |
| montant qui se vise, d'où l'on part | `routes::mois::Depart` | `routes/src/mois.rs` |
| ce que la visée d'un montant a trouvé | `routes::mois::Trouve` | `routes/src/mois.rs` |
| montant que la carte montre sous ses cases | `routes::mois::MontantDeLaCarte` | `routes/src/mois.rs` |
| détail des jours du mois d'une ligne | `routes::mois::ParJour` | `routes/src/mois.rs` |
| clé d'une ligne au pied de son détail, la case telle que la route la rend | `routes::mois::CleAuPied` | `routes/src/mois.rs` |
| titre d'une colonne du détail des jours | `routes::mois::TeteDuDetail` | `routes/src/mois.rs` |
| case « Facture conservée » d'un jour, ou de tous (« Tout ») | `routes::mois::CaseDeLaFacture` | `routes/src/mois.rs` |
| facture d'un jour, son montant et sa case | `routes::mois::FactureDuJour` | `routes/src/mois.rs` |
| d'où vient une rubrique, sous le « i » de sa ligne | `routes::ouverture::DOuVientLaRubrique` | `routes/src/ouverture.rs` |
| ce qu'une compagnie lit du fondement d'une valeur | `droit::source::PassagesLus` | `droit/src/source.rs` |
| avis : une phrase courte, et le texte qui la fonde | `droit::avis::Avis`, `PhraseCourte` | `droit/src/avis.rs` |
| ce qu'ouvre le « i » d'un avis : le détail, les mots du texte et son lien | `Selon`, `Detail`, `CeQueDitLeI` | `droit/src/avis.rs` |
| pourquoi une chose ne se fait pas, avec son texte | `droit::avis::Raison` | `droit/src/avis.rs` |
| les textes que seuls citent les avis et les refus | `TextesDesAvis`, `TexteDAvis` | `droit/src/avis.rs` |
| lien montré à côté d'une phrase | `socle::ecran::LienRendu` | `socle/src/ecran.rs` |
| le texte qui fonde un refus | `socle::echec::TexteDuRefus` | `socle/src/echec.rs` |
| faute d'une case saisie, avec son texte s'il y en a un | `declarations::champs::Faute` | `declarations/src/champs.rs` |
| d'où viennent les chiffres d'un état exporté | `SourcesDeLEtat` | `documents/src/tableaux_export.rs` |
| ce qu'une heure d'activité partielle donne, son moins à un jour, ce que l'État en rembourse | `IndemniteDUneHeureChomee`, `RemboursementDeLEtat` | `droit/src/grammaire/mesures/activite_partielle.rs` |
| ce qu'une convention demande au moins pour la santé d'un salarié | `MinimumDeSante` | `droit/src/bareme/prevoyance.rs` |
| une aide et sa référence, sous un « i » | `engagement::ligne::AideCitee` | `engagement/src/ligne.rs` |
| l'aide d'une ligne, sous son « i » | `engagement::ligne::Aide` | `engagement/src/ligne.rs` |
| aide d'une ligne d'une carte, à son rang | `routes::mois::AideDeLigne` | `routes/src/mois.rs` |
| rangée d'un jour d'une ligne, dans son détail | `routes::mois::JourRendu` | `routes/src/mois.rs` |
| geste d'une carte sur ses lignes tel que la route le rend | `routes::mois::GesteSurLesLignes`, `routes::mois::GestesDesLignes` | `routes/src/mois.rs` |
| case d'un jour sous une colonne du détail | `routes::mois::CaseDuDetail` | `routes/src/mois.rs` |
| case qu'un jour coche, telle que la route la rend | `routes::mois::CaseCocheeRendue` | `routes/src/mois.rs` |
| ligne que le moteur pose sous une ligne de la carte | `routes::mois::LignePosee` | `routes/src/mois.rs` |
| ce que lit une case d'une ligne de paie | `routes::ouverture::CeQueLitUneCase` | `routes/src/ouverture.rs` |
| colonne fixe des lignes d'une carte | `routes::ouverture::ColonneDeLigne` | `routes/src/ouverture.rs` |
| ce que compte une unité d'un frais à limite, et sa limite, que son texte dit « par » la même chose | `engagement::UniteDUnFrais`, `engagement::ParSonUnite` | `engagement/src/lib.rs` |
| case cochée, d'une ligne | `engagement::ligne::CaseCochee`, `CaseCocheeEcrite` | `engagement/src/ligne.rs` |
| majoration des heures d'une journée de grande amplitude qu'une annexe fixe, une par annexe avec son texte | `droit::clauses::AmplitudeJournaliere` | `droit/src/clauses.rs` |
| pause qu'une journée de travail impose | `droit::grammaire::mesures::PauseDuJour` | `droit/src/grammaire/mesures/heures_en_plus.rs` |
| heures supplémentaires de la semaine civile qu'une annexe fixe à ses techniciens, quel que soit leur contrat, une par annexe avec son texte | `droit::clauses::HeuresSupplementairesDeLaSemaine` | `droit/src/clauses.rs` |
| délai de l'avenant écrit qu'une convention fixe après l'accord des parties | `droit::clauses::AvenantEcrit` | `droit/src/clauses.rs` |
| ce qui peut couper le mois d'un contrat payé au mois | `engagement::periodes::CeQuiCoupe` | `engagement/src/periodes.rs` |
| ce que paie une période d'un mois coupé : ses jours, son salaire, sa durée du travail | `engagement::periodes::TermesDUnePeriode` | `engagement/src/periodes.rs` |
| lignes que le moteur tire du mois d'un contrat payé au mois, celles d'une période à part | `engagement::conges::LignesDUnMois` | `engagement/src/conges.rs` |
| heures en plus qu'une carte dit d'une période | `engagement::heures_en_plus::HeuresFaites` | `engagement/src/heures_en_plus.rs` |
| règle des heures supplémentaires de la semaine : ses paliers, et si l'amplitude s'en déduit | `droit::semaine::RegleDeLaSemaine` | `droit/src/semaine.rs` |
| jour de travail d'une carte, et ce qu'il apporte à la semaine du salarié | `droit::semaine::JourDeTravail`, `droit::semaine::Apport` | `droit/src/semaine.rs` |
| ce que les heures supplémentaires de la semaine paient sous une ligne | `droit::semaine::Due`, `droit::semaine::CeQuiEstDu` | `droit/src/semaine.rs` |
| primes qui paient le travail, dans le prix d'une heure en plus | `droit::heures_en_plus::PrimesDuTravail` | `droit/src/heures_en_plus.rs` |
| le vocabulaire : chaque mot d'une règle, défini une fois, avec sa source | `droit::mots::Vocabulaire`, `droit::mots::Definition` | `droit/src/mots.rs` |
| mot du vocabulaire et les façons dont les textes le disent | `droit::mots::UnMot`, `droit::mots::Facons` | `droit/src/mots.rs` |
| notion : ce dont un texte dit la mesure, par les façons dont les textes la disent | `droit::mots::NomDeNotion`, `droit::mots::UneNotion` | `droit/src/mots.rs` |
| mesure : ce qu'un texte dit durer, ne pas dépasser, ou valoir en part d'autre chose, lu dans sa phrase | `droit::grammaire::mesures::Mesures` | `droit/src/grammaire/mesures.rs` |
| rang qu'un texte dit : « deuxième mois », « 1re semaine » | `socle::valeur_de_texte::RangDit` | `socle/src/valeur_de_texte.rs` |
| temps qu'un texte dit, dans l'unité qu'il emploie | `socle::valeur_de_texte::TempsDit` | `socle/src/valeur_de_texte.rs` |
| un mot courant que le logiciel lit sans qu'il change le calcul, seul et rangé par son sens : le choix qu'il en fait, visible | `droit::mots::MotsSeuls`, `droit::mots::SensDUnMot` | `droit/src/mots.rs` |
| sur quoi un taux se prend, tel que son texte le dit : toute la rémunération, une tranche, la part exclue d'une indemnité, les contributions de prévoyance, ou rien de dit | `droit::grammaire::AssietteLue` | `droit/src/grammaire.rs` |
| la tranche 2, qui a deux définitions : retraite complémentaire, prévoyance | `droit::mots::LaTranche2` | `droit/src/mots.rs` |
| les calculs que la grammaire lit dans les phrases des textes | `droit::grammaire::Calculs` | `droit/src/grammaire.rs` |
| le calcul qu'une phrase dit, et le taux quand elle en dit un | `droit::grammaire::Calcul`, `droit::grammaire::AuTaux` | `droit/src/grammaire.rs` |
| mot que la paie donne ; mot qu'une phrase calcule | `droit::grammaire::MotDeLaPaie`, `droit::grammaire::MotCalcule` | `droit/src/grammaire.rs` |
| un public dont les textes parlent à part (employeur agricole, docker, allocation chômage…), et la décision qui dit lesquels le logiciel écarte | `droit::mots::NomDePublic`, `droit::mots::Vocabulaire::publics_ecartes` | `droit/src/mots.rs` |
| une cotisation au dictionnaire : ses façons, son assiette, les phrases de ses taux | `droit::mots::UneCotisation`, `droit::mots::QuelleTranche2` | `droit/src/mots.rs` |
| le nom, au dictionnaire, d'une cotisation, d'une de ses phrases, d'un tableau | `droit::mots::NomDeCotisation`, `droit::mots::NomDeDefinition`, `droit::mots::NomDeTableau` | `droit/src/mots.rs` |
| une cotisation lue : ses taux, qui la paie, pour qui, sur quelle tranche | `droit::grammaire::Cotisation`, `droit::grammaire::Qui`, `droit::grammaire::Pour`, `droit::grammaire::Sur`, `droit::grammaire::ColonneDeTaux` | `droit/src/grammaire.rs` |
| la part d'une cotisation qu'une ligne prend, et le taux que la phrase en dit | `droit::grammaire::PartDesignee`, `droit::grammaire::TauxLu` | `droit/src/grammaire.rs` |
| un montant que la loi borne et qu'un décret fixe, en nombre de SMIC ; une part de la rémunération qu'un texte laisse hors de son calcul | `droit::grammaire::Bornes`, `droit::grammaire::Smics`, `droit::grammaire::PartDeLaRemuneration` | `droit/src/grammaire.rs` |
| la limite d'un frais, lue dans sa phrase, selon comment le repas est pris ou quel est le logement | `droit::grammaire::LimiteDUnFrais`, `droit::grammaire::RepasPris`, `droit::grammaire::LogementPris` | `droit/src/grammaire/frais.rs` |
| seuils d'effectif et leurs conséquences, lus dans leurs phrases | `droit::grammaire::seuils::Effectifs`, `droit::grammaire::seuils::Franchissement`, `droit::grammaire::seuils::ComiteSocialEtEconomique`, `droit::grammaire::seuils::EcheanceDeLaDsn` | `droit/src/grammaire/seuils.rs` |
| une condition que dit la phrase d'une cotisation (moins de tant de salariés, contrat à durée déterminée, métier, cadre, adhésion) ; les conditions d'une phrase, vraies ou non | `droit::grammaire::Cas`, `droit::grammaire::faits::Faits` | `droit/src/grammaire.rs`, `droit/src/grammaire/faits.rs` |
| valeur et tous les textes qui l'ont faite | `droit::fonde::Fonde` | `droit/src/fonde.rs` |
| phrase sans nombre, lue entière | `droit::grammaire::mesures::FaconDeFaire` | `droit/src/grammaire/mesures/manieres.rs` |
| mot qui nomme des rubriques | `droit::mots::MotDeRubriques` | `droit/src/mots.rs` |
| ce qu'une ligne est (une indemnité, un salaire à part), quand sa rubrique ne le dit pas | `droit::mots::SorteDeLigne` | `droit/src/mots.rs` |
| les primes qui ne paient pas le temps de travail, par sorte et par rubrique | `droit::mots::PrimesHorsDuTemps` | `droit/src/mots.rs` |
| contrat d'une carte borné à un mois : son salaire, ses jours, son horaire, et les termes de chacune de ses périodes | `engagement::conges::MoisAuContrat` | `engagement/src/conges.rs` |
| absence pendant laquelle le contrat change : ses heures avant ce jour, et depuis | `engagement::imprevus::AbsenceCoupee` | `engagement/src/imprevus.rs` |
| ce que la déduction forfaitaire spécifique ôte d'une paie, et ce qui l'a bornée | `calcul::deduction::Retenue` | `calcul/src/deduction.rs` |
| chiffres que la compagnie dit d'une paie reprise dont les pièces les taisent : son brut, ses bases | `engagement::importe::ChiffresDits` | `engagement/src/importe.rs` |
| repli d'un écran, et ce qui l'ouvre de lui-même : ce que la personne y a dit, ce que le logiciel y a mis | `routes::ouverture::SousUnRepli` | `routes/src/ouverture.rs` |
| choix que l'éditeur a signé, lu dans sa phrase | `droit::grammaire::mesures::Decisions` | `droit/src/grammaire/mesures/decisions.rs` |
| choix qu'une phrase dit en mots | `Choisi`, `ChoixDit` | `socle/src/valeur_de_texte.rs` |
| heures supplémentaires de la semaine d'une carte, telles que le moteur les pose | `engagement::heures_en_plus::DeLaSemaine`, `engagement::heures_en_plus::LigneDeLaSemaine` | `engagement/src/heures_en_plus.rs` |
| ce qu'un mois commencé coûte de mutuelle à un salarié au mois : sa part des jours du contrat, ou le mois entier, comme l'organisme le demande | `droit::fiche::MutuelleDUnMoisCommence` | `droit/src/fiche.rs` |
| paie de la semaine d'un salarié, telle que le décompte de ses heures supplémentaires la désigne et range ses heures un même jour | `engagement::heures_en_plus::PaieDeLaSemaine` | `engagement/src/heures_en_plus.rs` |
| règle de l'activité partielle, d'après ses phrases | `ActivitePartielle` | `droit/src/grammaire/mesures/activite_partielle.rs` |
| règle de l'activité partielle à un jour, et si son minimum date d'avant le SMIC de ce jour | `RegleDuJour` | `engagement/src/activite_partielle.rs` |
| case d'un jour d'une ligne | `routes::mois::CaseDuJour` | `routes/src/mois.rs` |
| carte proposée à un autre salarié | `routes::mois::CarteProposee` | `routes/src/mois.rs` |
| carte d'un engagement validé qu'on modifie, pas encore écrite | `engagement::stock::CarteEnBrouillon` | `engagement/src/stock.rs` |
| carte validée de l'écran, que `enregistrer-saisie` change par son brouillon | `routes::mois::CarteValidee` | `routes/src/mois.rs` |
| carte validée que l'aperçu montre par son brouillon | `routes::mois::CarteModifiee` | `routes/src/mois.rs` |
| brouillons de cartes validées qu'un mois prend | `routes::mois::Brouillons` | `routes/src/mois.rs` |
| fiche telle que la route la rend, telle qu'on la saisit | `routes::fiches::FicheRendue` | `routes/src/fiches/rendue.rs` |
| case ouverte d'une fiche telle que la route la rend | `routes::fiches::CaseDeLaFiche` | `routes/src/fiches/rendue.rs` |
| une lecture qu'une case fait avec les cases de son écran | `routes::fiches::LectureDeLaCase` | `routes/src/fiches/rendue.rs` |
| écran qu'une route rend tel qu'on le voit et le saisit | `routes::ecran::EcranRendu` | `routes/src/ecran.rs` |
| rubriques propres à la compagnie | `droit::catalogue::RubriquesDeLaCompagnie` | `droit/src/catalogue.rs` |
| rubriques que la compagnie passe sous la barre de la liste d'une ligne | `engagement::proposees::RubriquesSousLaBarre` | `engagement/src/proposees.rs` |
| ligne de la page « Plan comptable » | `documents::plan_comptable::LigneDuPlan`, `documents::plan_comptable::SectionDuPlan`, `documents::plan_comptable::ComptesDeLaLigne`, `documents::plan_comptable::LigneMontree`, `documents::plan_comptable::ComptesSaisis` | `documents/src/plan_comptable.rs` |
| plan comptable que la compagnie écrit | `documents::plan_comptable::PlanDeLaCompagnie` | `documents/src/plan_comptable.rs` |
| organisme qui encaisse un montant de cotisation | `droit::organismes::CleDOrganisme` | `droit/src/organismes.rs` |
| organisme que la DSN ne paie pas | `droit::organismes::OrganismeHorsDsn` | `droit/src/organismes.rs` |
| cotisation de la DSN qui paie une ligne du bulletin | `droit::forme_bareme::CotisationDsn` | `droit/src/forme_bareme.rs` |
| composant d'une part patronale que plusieurs organismes encaissent | `droit::forme_bareme::ComposantAUnOrganisme` | `droit/src/forme_bareme.rs` |
| contribution qu'une ligne d'une paie regroupe | `engagement::encaissements::ContributionDeLaLigne` | `engagement/src/encaissements.rs` |
| ce qu'un organisme encaisse d'une ligne d'une paie | `engagement::encaissements::PartEncaissee` | `engagement/src/encaissements.rs` |
| ce qui est à répartir sur une période, dit en peu de phrases | `engagement::encaissements::ARepartir` | `engagement/src/encaissements.rs` |
| geste qui enregistre les cases d'un écran rendu | `routes::ecran::EnregistrerLEcran` | `routes/src/ecran.rs` |
| colonne d'un tableau qu'une route rend à l'écran | `socle::ecran::ColonneRendue` | `socle/src/ecran.rs` |
| tableau qu'une route rend à l'écran | `socle::ecran::TableauRendu` | `socle/src/ecran.rs` |
| fichier que le logiciel vient d'écrire, tel que sa boîte le propose | `socle::ecran::FichierEcrit` | `socle/src/ecran.rs` |
| PDF que « Imprimer » donne à l'impression du système | `socle::ecran::PdfAImprimer` | `socle/src/ecran.rs` |
| fichier écrit avec un autre, dans le même dossier, que la boîte de l'autre propose | `socle::ecran::FichierJoint` | `socle/src/ecran.rs` |
| ce que le dossier de salariés écrit, et donc ce qu'on en fait | `RangementDuDossier` | `routes/src/dossier_salarie.rs` |
| un fichier pour tous | `UnFichierPourTous` | `routes/src/dossier_salarie.rs` |
| un fichier par salarié, le sien | `UnFichierParSalarie` | `routes/src/dossier_salarie.rs` |
| rangée d'un tableau qu'une route rend à l'écran | `socle::ecran::RangeeRendue`, `socle::ecran::SorteDeRangee` | `socle/src/ecran.rs` |
| rangées qui se saisissent dans un tableau rendu | `socle::ecran::SaisieDuTableau` | `socle/src/ecran.rs` |
| ce que le lecteur des AEM déposées dit d'un fichier du dossier lu | `import::dsn_aem::NoteDUneAem` | `import/src/dsn_aem.rs` |
| ce qui manque à une AEM lue dans un PDF pour attester un contrat | `import::aem_lu::ManqueDUneAem` | `import/src/aem_lu.rs` |
| pièce en image de l'écran des droits d'un intermittent, du dossier d'import, ou contrat en image de la relecture des contrats, lue hors du moteur | `import::lu_sur_image::PieceLueSurImage`, `PageLueSurImage`, `MotLuSurImage`, `MotsDeLaPiece` | `import/src/lu_sur_image.rs` |
| lecture d'un dossier de pièces, la même pour `droits-des-pieces` et pour l'import | `importation::lecture::PourQui`, `LectureDuDossier`, `LectureDUnFichier`, `PdfLu`, `PdfOuvert` | `routes/src/importation/lecture.rs` |
| sorte d'image qu'est un fichier posé hors d'un PDF | `importation::lecture::ImageDUnePage` | `routes/src/importation/lecture.rs` |
| fichier du lecteur des pièces en image que la fenêtre sert sous `/lecture/` | `importation::lecteur::FichierDuLecteur` | `routes/src/importation/lecteur.rs` |
| ce que fait le geste « Lire les pièces scannées » de l'import avant d'appeler sa route | `import::LectureDesImages`, `PieceALire` | `routes/src/import.rs` |
| ce que donne une page lue sur une image dans `droits-des-pieces` | `LectureDUneImage` | `routes/src/accueil/droits_des_pieces.rs` |
| mot reconnu sur l'image d'une page, que le lecteur des bulletins lit comme un mot d'un PDF | `import::bulletin_lu::MotSurImage` | `import/src/bulletin_lu.rs` |
| ce qu'est la page que lit le lecteur des bulletins | `Support` | `import/src/bulletin_lu.rs` |
| ce qu'une page lue sur une image apporte aux droits | `import::bulletin_lu::ValeursDUneImage` | `import/src/bulletin_lu.rs` |
| paie des pièces que la personne dit dans `droits-des-pieces` | `CorrectionDUnePaie` | `routes/src/accueil/droits_des_pieces.rs` |
| rangées déjà lues qui se corrigent dans un tableau rendu | `socle::ecran::CorrectionDuTableau` | `socle/src/ecran.rs` |
| pièce déposée sur l'écran des droits d'un intermittent, en une ligne | `PieceDite` | `routes/src/accueil/droits_des_pieces.rs` |
| les pièces d'une personne prises au guichet de l'écran des droits | `Guichet` | `routes/src/accueil/droits_des_pieces.rs` |
| la relecture des contrats déposés dans `mes-contrats/` | `ContratDit` | `routes/src/accueil/relecture_des_contrats.rs` |
| la simulation d'une paie d'un intermittent, sans compagnie | `ChargeSimulerUnePaie` | `routes/src/accueil/simulation.rs` |
| bloc de l'écran des droits d'un intermittent, dans l'ordre que la route `droits-des-pieces` lui donne | `BlocDesDroits` | `routes/src/accueil/droits_des_pieces.rs` |
| quand, sur une carte fermée | `socle::ecran::QuandDeLaCarte` | `socle/src/ecran.rs` |
| carte fermée d'une paie importée | `ResumeDeLaCarte` | `import/src/mois.rs` |
| pastille d'un acte d'une carte importée | `PastilleDeLaCarte` | `import/src/mois.rs` |
| case d'une carte importée, en lecture | `CaseLue` | `import/src/mois.rs` |
| spectacle d'une carte importée, par la seule règle du spectacle d'une paie importée | `SpectacleDeLaCarte` | `import/src/mois.rs` |
| boîte qui saisit un imprévu, telle qu'une lecture la rend pour les faits déjà dits | `SaisieDUnImprevu` | `routes/src/imprevus.rs` |
| contrat qu'un imprévu en saisie suspend, tel que sa boîte le traite | `ContratDeLaSaisie` | `routes/src/imprevus.rs` |
| où renvoie un bouton d'une fiche rendue | `routes::fiches::RenvoiDeLaFiche` | `routes/src/fiches/rendue.rs` |
| charge d'une route qui ne prend rien, ou d'un geste dont les cases font toute la charge | `routes::SansCharge` | `routes/src/lib.rs` |
| ce que le moteur sait de plus sur les cases d'une fiche qu'on saisit | `routes::fiches::Completer` | `routes/src/fiches/rendue.rs` |
| listes que la fiche d'un salarié offre, lues une fois par réponse | `routes::fiches::ListesDuSalarie` | `routes/src/fiches/rendue.rs` |
| complémentaire santé d'un salarié au mois telle que sa fiche la fait dire | `routes::fiches::SanteDuSalarie` | `routes/src/fiches/rendue.rs` |
| niveau de garantie de la complémentaire santé que le barème du jour offre | `routes::ouverture::NiveauDeSante` | `routes/src/ouverture.rs` |
| choix d'une liste qu'une route rend | `routes::ouverture::Choix` | `routes/src/ouverture.rs` |
| liste longue | `routes::liste::ListeLongue` | `routes/src/liste.rs` |
| case dont les choix sont une liste longue | `routes::liste::CaseALaListe` | `routes/src/liste.rs` |
| mots communs de la page | `routes::catalogue::MotsDeLaPage` | `routes/src/catalogue.rs`, `routes/src/ouverture.rs` |
| route au plan | `routes::catalogue::RouteAuPlan` | `routes/src/catalogue.rs` |
| cases de la carte, dans la fiche d'une route | `routes::catalogue::CasesDeLaCarte` | `routes/src/catalogue.rs` |
| bandeau de la page | `routes::ouverture::BandeauDeLaPage` | `routes/src/ouverture.rs` |
| case de texte libre qui se propose pendant qu'on tape | `routes::propositions::TexteAPropositions` | `routes/src/propositions.rs` |
| document qu'une route nomme pour qu'on le regarde | `routes::ouverture::DocumentMontre` | `routes/src/ouverture.rs` |
| la façon dont les cases d'un écran rendu se montrent, une seule à la fois | `routes::ecran::DispositionDesCases` | `routes/src/ecran.rs` |
| cases d'un écran rendu qui sont une liste de choses pareilles, montrées en tableau | `routes::ecran::ListeEnTableau` | `routes/src/ecran.rs` |
| les coches d'un écran, par bloc, et de quoi y chercher | `routes::ecran::CochesParBloc` | `routes/src/ecran.rs` |
| des coches pareilles sous un même titre, dit une fois (les métiers d'une famille) | `routes::ecran::BlocDeCoches` | `routes/src/ecran.rs` |
| une coche d'un de ces blocs, qui ne dit que ce qui la distingue | `routes::ecran::CocheDUnBloc` | `routes/src/ecran.rs` |
| ce qu'une coche a sous « Avancé », lu quand on l'ouvre | `routes::ecran::AvanceDUneCoche` | `routes/src/ecran.rs` |
| les archives d'une liste de fiches, une case où l'on glisse une carte | `routes::ecran::Archives` | `routes/src/ecran.rs` |
| ce qui se lit replié sous un écran rendu | `routes::ecran::Depliant` | `routes/src/ecran.rs` |
| lecture qui rend une pièce d'un écran | `routes::ecran::LectureDUnePiece` | `routes/src/ecran.rs` |
| pièce de l'écran d'un mois | `routes::etat_garde::SorteDePieceDuMois` | `routes/src/etat_garde.rs` |
| routes que les cartes d'un mois appellent, que rend `saisie` | `routes::mois::RoutesDesCartes` | `routes/src/mois.rs` |
| trousse des cartes d'un mois | `routes::mois::TrousseDesCartes` | `routes/src/mois.rs` |
| ce qui dessine une carte ouverte, le même chaque mois | `routes::ouverture::CasesDesCartes` | `routes/src/ouverture.rs` |
| bouton « Un problème, une idée ? » tel que l'ouverture le rend | `routes::filet::BoutonDuFilet` | `routes/src/filet.rs` |
| portes de la page | `routes::catalogue::PortesDeLaPage` | `routes/src/catalogue.rs` |
| catégorie de la fiche Employeur, une à la fois à l'écran | `CategorieDeLEmployeur` | `droit/src/cases_des_fiches.rs` |
| catégorie d'une fiche rendue : ses cases, son « Avancé » | `CategorieDeLaFiche` | `routes/src/fiches/rendue.rs` |
| ce que la page fait d'une action | `routes::etapes::CeQueFaitLAction` | `routes/src/etapes.rs` |
| charge qui lit les imprévus d'un salarié, telle que sa fiche la rend | `routes::imprevus::ImprevusDUnSalarie` | `routes/src/imprevus.rs` |
| ce qui s’insère dans les textes d’une case rendue | `routes::ecran::AInserer` | `routes/src/ecran.rs` |
| rang d'un écran qu'une route rend | `routes::ecran::RangDeLEcran` | `routes/src/ecran.rs` |
| ce qu'un clic sur un rang ouvre : une fiche (il est une boîte), un écran dessous ou un papier (il est une ligne) | `routes::ecran::CeQueLeRangOuvre` | `routes/src/ecran.rs` |
| liste longue d'un écran | `routes::ecran::RangDeLEcran::les_autres` | `routes/src/ecran.rs` |
| la charge de l'écran de l'Historique | `routes::historique::ChargeDeLEcran` | `routes/src/historique.rs` |
| tuile d'un écran qu'une route rend | `routes::ecran::TuileDeLEcran` | `routes/src/ecran.rs` |
| d'où vient une compagnie qu'on ajoute | `Provenance` | `routes/src/accueil/ajout.rs` |
| une compagnie de l'accueil, telle que sa tuile la montre | `Tuile` | `routes/src/accueil.rs` |
| le « i » qu'une case porte : où lire, à la demande, ce que son aide ne dit pas | `routes::explication::LeI` | `routes/src/explication.rs` |
| où vit la case dont on lit le « i » | `routes::explication::LieuDeLaCase` | `routes/src/explication.rs` |
| bouton : ce que tout clic a en commun | `routes::ecran::Bouton` | `routes/src/ecran.rs` |
| une valeur d'une fiche telle que la recherche la fouille | `Trouvable` | `routes/src/ouverture/liste_des_fiches.rs` |
| la liste des salariés ou des spectacles, telle que sa route la rend | `ListeDesFiches` | `routes/src/ouverture/liste_des_fiches.rs`, `routes/src/ouverture.rs` |
| dossier qu'un rang dit, et le bouton qui l'ouvre dans l'explorateur du poste | `routes::ecran::DossierDuRang` | `routes/src/ecran.rs` |
| question qui confirme un dossier choisi dans le sélecteur du système | `routes::imprevus::QuestionDuDossier` | `routes/src/imprevus.rs` |
| ce qu'un arrêt pour accident du travail ou de trajet dit à son récapitulatif, à recopier dans la déclaration d'accident | `documents::recapitulatif_accident::AccidentDit` | `documents/src/recapitulatif_accident.rs` |
| ce qui est parti d'un imprévu, lu une fois pour son résumé | `CeQuiEnEstParti` | `routes/src/imprevus.rs` |
| obligation due d'un arrêt, dans ce qui est dû du mois | `RangDu` | `routes/src/imprevus.rs` |
| avertissement d'un retrait d'engagement dont un envoi est parti | `Avertissement` | `routes/src/engagement.rs` |
| ce qu'un imprévu qu'on vient d'enregistrer appelle encore | `GesteDeRoute<Designe>` | `routes/src/imprevus.rs` |
| partie d'une case de fiche faite de cases, ou de chaque rangée d'une liste | `routes::fiches::PartieDeLaFiche` | `routes/src/fiches/rendue.rs` |
| largeur d'une case de fiche à l'écran | `droit::cases_des_fiches::Largeur` | `droit/src/cases_des_fiches.rs` |
| case qui ne s'ouvre que si une autre est trop longue | `droit::cases_des_fiches::PlusLong` | `droit/src/cases_des_fiches.rs` |
| le plus de caractères qu'une rubrique de la DSN admet | `LongueurDeLaNorme` | `droit/src/cases_des_fiches.rs` |
| case à cocher fermée pour l'instant, et pourquoi | `droit::cases_des_fiches::CaseFermee` | `droit/src/cases_des_fiches.rs` |
| ce qu'une fiche dit d'elle, au-dessus de ses cases | `routes::fiches::EnteteDeLaFiche` | `routes/src/fiches/rendue.rs` |
| fraction telle qu'un texte la dit (« les deux tiers », « à parité ») | `FractionDeTexte` | `socle/src/valeur_de_texte.rs` |
| au prorata, « à due proportion », « proportionnel » : la part d'un tout, et ce sur quoi elle se compte | `AuProrata` | `socle/src/valeur_de_texte.rs` |
| tant d'A par B, qu'un texte dit d'une fraction (« 52/12 » : des semaines par mois) | `FractionPar` | `socle/src/valeur_de_texte.rs` |
| part de l'employeur dans une cotisation de prévoyance : une fraction, ou un taux à lui | `PartDeLEmployeur` | `droit/src/bareme/prevoyance.rs` |
| coût d'une fiche sur une année, tel que l'en-tête de la fiche le lit | `CoutDUneFiche` | `routes/src/fiches.rs` |
| coût employeur visé : celui que la carte garde, et que le calcul fait tomber pile en posant les centimes de l'arrondi | `droit::grammaire::arrondis::CentimeDuCoutVise`, `Carte::cout_vise` | `droit/src/grammaire/arrondis.rs` |
| ce que la suppression de la compagnie dit et demande, tel que l'en-tête de la fiche Employeur le met dans son geste | `CeQuOnSupprime` | `routes/src/accueil/suppression.rs` |
| pré-remplissage d'une carte | `routes::mois::Prerempli` | `routes/src/mois.rs` |
| ce qu'une ligne neuve d'une rubrique prend | `routes::mois::LignePreremplie`, `routes::mois::LignesPreremplies` | `routes/src/mois.rs` |
| rubriques que la compagnie emploie dans ses paies, et combien de lignes portent chacune | `engagement::proposees::RubriquesDesPaies` | `engagement/src/proposees.rs` |
| ce qui précède un CDI : un CDD qu'il peut continuer, un contrat repris dont la nature reste à dire, ou rien | `engagement::solde::AvantLeCdi` | `engagement/src/solde.rs` |
| contrat d'un salarié vu d'un autre : sa carte, et sa nature, lue aussi des pièces d'un contrat repris | `engagement::solde::ContratDuSalarie` | `engagement/src/solde.rs` |
| fin qu'une déclaration dit d'un contrat (bloc 62), et si l'affiliation continue | `declarations::dsn::FinDeclaree` | `declarations/src/dsn.rs` |
| fin du contrat telle que la route la rend | `routes::mois::FinDuContrat` | `routes/src/mois.rs` |
| ce que le moteur sait d'un engagement pour rendre sa carte | `routes::mois::CeQueLeMoteurSait` | `routes/src/mois.rs` |
| ce que le contrat écrit d'un engagement appelle sur sa carte | `routes::mois::ContratAppelle` | `routes/src/mois.rs` |
| partie d'une valeur faite de parties | `routes::catalogue::Partie` | `routes/src/catalogue.rs` |
| clé gardée d'une carte ou d'une ligne | aucun type | `engagement/src/saisie.rs`, `engagement/src/ligne.rs` |
| clé portée d'une carte | aucun type | `engagement/src/saisie.rs` |
| saisie d'un engagement telle qu'une installation l'a écrite | `SaisieEcrite` | `engagement/src/stock.rs` |
| avenant d'un engagement | `engagement::stock::Avenant` | `engagement/src/stock.rs` |
| dernier jour engagé d'un spectacle | `engagement::stock::DernierJourEngage` | `engagement/src/stock.rs` |
| stock des engagements d'une compagnie | `engagement::stock::Stock` | `engagement/src/stock.rs` |
| ouverture d'une case | `engagement::carte::Ouverture` | `engagement/src/carte.rs` |
| geste sur les lignes d'une carte, que le moteur fait sur elles telles qu'elles sont | `engagement::carte::GesteDeLigne`, `engagement::carte::AucunGeste` | `engagement/src/carte.rs` |
| ce qu'une ligne neuve d'une rubrique prend sur une carte | `engagement::carte::LignesNeuves` | `engagement/src/carte.rs` |
| place d'une case ouverte | `PlaceDeLaCase` | `engagement/src/carte.rs` |
| case ouverte pour un engagement | `CaseOuverte` | `engagement/src/carte.rs` |
| modèle du bulletin | `ModeleBulletin` | `droit/src/fiche.rs` |
| nombre de pages d'un contrat | `PagesDuContrat` | `droit/src/fiche.rs` |
| véhicule personnel, sur la fiche d'un salarié | `VehiculePersonnel` | `droit/src/fiche.rs` |
| puissance administrative d'un véhicule, par les tranches du barème kilométrique | `PuissanceAdministrative` | `droit/src/fiche.rs` |
| catégorie d'un document | `documents::CategorieDeDocument` | `documents/src/lib.rs` |
| sorte d'une pièce produite | `documents::SorteDePieceProduite` | `documents/src/lib.rs` |
| pièce d'un mois | `documents::PieceDuMois` | `documents/src/lib.rs` |
| fichier que le journal nomme | `documents::FichierDuJournal` | `documents/src/lib.rs` |
| dossier hors d'un mois | `documents::DossierHorsDuMois` | `documents/src/lib.rs` |
| dossier d'un mois | `documents::DossierDuMois` | `documents/src/lib.rs` |
| sorties d'un mois | `documents::sorties_du_mois::SortiesDuMois` | `documents/src/sorties_du_mois.rs` |
| fichier d'un mois clos que l'archive de son exercice ne porte pas | `documents::sorties_du_mois::PasDansLArchive` | `documents/src/sorties_du_mois.rs` |
| exercices clos de la compagnie | `documents::sorties_du_mois::Exercices` | `documents/src/sorties_du_mois.rs` |
| dossier de travail | `documents::DossierDeTravail` | `documents/src/lib.rs` |
| papier du mois d'un salarié (bulletin, certificat, AER) | `PapierDuMois` | `routes/src/documents.rs` |
| papier coché d'un salarié, dans la charge d'un départ des documents | `PapierVoulu` | `routes/src/documents.rs` |
| papier que le rang d'un écran nomme, sur sa ligne, et sa case | `PapierDuRang`, `Coche` | `routes/src/ecran.rs` |
| catégorie d'un fait de l'Historique (contrats, bulletins, DPAE et DSN, retours, essais) | `CategorieDeFait`, `CategorieAuChoix` | `routes/src/ligne_du_temps.rs` |
| repères d'un fait de l'Historique : jour, heure, catégorie, qui | `ReperesDuFait` | `routes/src/ligne_du_temps.rs` |
| ce que l'Historique garde replié sous la ligne du temps | `PartieDeLHistorique` | `routes/src/historique.rs` |
| mandat SEPA à acquitter, dit sous son retour dans l'Historique | `MandatDit` | `routes/src/partis_et_revenus.rs` |
| état d'export | `EtatDExport` | `documents/src/plan_comptable.rs` |
| besoin d'export | `BesoinDExport` | `documents/src/plan_comptable.rs` |
| libellé court d'un compte ou d'un journal, sous ce qu'il nomme et sa clé | `CleDUnLibelle` | `routes/src/libelles_courts.rs` |
| courriels qu'un geste envoie, et qu'une compagnie fictive montre après lui | `CircuitDesCourriels` | `routes/src/imprevus.rs` |
| format d'export | `FormatDExport` | `documents/src/plan_comptable.rs` |
| regroupement d'un état | `RegroupementDEtat` | `documents/src/plan_comptable.rs` |
| logiciel du comptable | `LogicielComptable` | `documents/src/plan_comptable.rs` |
| période d'export | `PeriodeDExport` | `documents/src/plan_comptable.rs` |
| sens de la page A4 d'un état au PDF | `OrientationDeLaPage` | `documents/src/tableaux_export.rs` |
| colonne d'un état | `ColonneDEtat` | `documents/src/tableaux_export.rs` |
| motif d'un virement de salaire | `MotifDeVirement` | `documents/src/motif_de_virement.rs` |
| virement du fichier pour la banque | `VirementPourLaBanque` | `documents/src/virement_sepa.rs` |
| fichier de virements pour la banque d'un mois | `RemiseDeVirements` | `documents/src/virement_sepa.rs` |
| code journal | `CodeJournal` | `documents/src/ecritures_comptables.rs` |
| numéro de compte, plan comptable livré | `NumeroDeCompte`, `PlanLivre`, `CompteLivre`, `CompteDesRetenues`, `CompteDesOrganismes`, `CompteDeCharge`, `ProvisionDesConges`, `Poste` | `droit/src/plan_comptable.rs` |
| ce qu'une paie | `PartsDuJournal` | `documents/src/ecritures_comptables.rs` |
| avertissement d'un état, avec la case à remplir que porte le refus qu'il reprend | `AvertissementSitue` | `documents/src/tableaux_export.rs` |
| cumul de lignes du livre de paie | `CumulDuLivre` | `documents/src/etats_paie.rs` |
| somme d'un montant du livre sur des lignes | `SommeDuLivre` | `documents/src/etats_paie.rs` |
| total d'un compte sur les écritures d'une période | `TotalDuCompte` | `documents/src/etats_compta.rs` |
| poste analytique | `PosteAnalytique` | `documents/src/ecritures_comptables.rs` |
| code analytique d'un spectacle | `CodeAnalytique` | `droit/src/fiche.rs` |
| formalité d'une DPAE | `declarations::dpae::FormaliteDpae` | `declarations/src/dpae.rs` |
| code retour d'une DPAE | `declarations::dpae::CodeRetourDpae` | `declarations/src/dpae.rs` |
| état d'une personne déclarée par DPAE | `declarations::dpae::EtatDeLaDpae` | `declarations/src/dpae.rs` |
| dossier d'une DPAE | `declarations::dpae::DossierDpae` | `declarations/src/dpae.rs` |
| code retour du lot | `declarations::dpae::CodeRetourDuLot` | `declarations/src/dpae.rs` |
| type de contrat de la DPAE | `TypeContratDpae` | `droit/src/natures.rs` |
| lieu d'une obligation hors DSN | `droit::obligations::LieuHorsDsn` | `droit/src/obligations.rs` |
| origine du retour d'un contrat | `envois::ligne::OrigineDuRetourDeContrat` | `envois/src/ligne.rs` |
| paie calculée d'un engagement | `engagement::calcul::Paie` | `engagement/src/calcul.rs` |
| ce qui entre dans le calcul d'une paie | `calcul::entrees::Entrees` | `calcul/src/entrees.rs` |
| ligne de rémunération telle que le calcul la lit | `calcul::entrees::Remuneration` | `calcul/src/entrees.rs` |
| chiffres d'une paie, que le calcul rend | `calcul::Chiffres` | `calcul/src/lib.rs` |
| paie d'un mois importé | `engagement::importe::PaieImportee` | `engagement/src/importe.rs` |
| paie du mois qu'un état lit | `engagement::etats::PaieDuMois` | `engagement/src/etats.rs` |
| ce qu'un mois a versé et déclaré, que lit chaque état | `engagement::etats::VersesDuMois` | `engagement/src/etats.rs` |
| trop-perçu d'un salarié : ce qu'il doit d'une paie corrigée à la baisse, ce qui en est retenu et remboursé | `engagement::trop_percu::TropPercu` | `engagement/src/trop_percu.rs` |
| montant déjà versé d'une paie corrigée avant sa DSN | `engagement::trop_percu::DejaVerse` | `engagement/src/trop_percu.rs` |
| ce que versait une paie avant qu'une modification la change, ou la passe à un autre mois | `engagement::trop_percu::PaieBaissee` | `engagement/src/trop_percu.rs` |
| ce qui est déjà parti d'une paie à verser, noté ou encore demandé | `engagement::trop_percu::DejaParti` | `engagement/src/trop_percu.rs` |
| remboursement d'un trop-perçu, par virement | `engagement::trop_percu::Remboursement` | `engagement/src/trop_percu.rs` |
| limites d'une retenue de trop-perçu | `droit::trop_percu::LimitesDuTropPercu` | `droit/src/trop_percu.rs` |
| écart qu'une DSN porte d'un mois d'avant | `engagement::etats::EcartDeclare` | `engagement/src/etats.rs` |
| l'écart de net entre une paie déclarée et sa correction | `engagement::etats::EcartDeNet` | `engagement/src/etats.rs` |
| mois dont les corrections se déclarent dans la DSN d'un mois suivant, et ce mois porteur, les mois dont les porteurs ne se lisent pas | `engagement::etats::PorteursDesCorrections` | `engagement/src/etats.rs` |
| corrections d'un mois qui attendent d'être portées par la DSN d'un mois suivant | `engagement::etats::CorrectionsQuiAttendent` | `engagement/src/etats.rs` |
| corrections de mois passés qu'une DSN porte, et celles qu'elle met de côté | `declarations::produire_regularisations::CorrectionsDeLaDsn` | `declarations/src/produire_regularisations.rs` |
| engagement validé d'un mois et sa correction | `engagement::etats::CorrectionLue` | `engagement/src/etats.rs` |
| engagement retiré d'un mois déclaré et son annulation | `engagement::etats::AnnulationLue` | `engagement/src/etats.rs` |
| état qui n'a rien sur sa période | `documents::etats_paie::RienSurLaPeriode` | `documents/src/etats_paie.rs` |
| où se déclare la correction d'un mois | `engagement::etats::OuSeCorrige` | `engagement/src/etats.rs` |
| activité d'un mois repris | `engagement::importe::ActiviteDuMois` | `engagement/src/importe.rs` |
| paie mise de côté | `engagement::etats::PaieDeCote` | `engagement/src/etats.rs` |
| de qui un acte lit les paies du mois : tous ensemble, ou ces salariés seuls | `engagement::etats::DeQui` | `engagement/src/etats.rs` |
| engagement écrit dont rien ne se lit plus, gardé tel quel | `engagement::stock::EngagementAbime` | `engagement/src/stock.rs` |
| ce qu'un fichier de fiches garde quand une de ses fiches ne se lit plus | `droit::fiche::FichePosee`, `FichierDeFiches::illisibles` | `droit/src/fiche.rs` |
| panne : le disque ou un fichier perdu, seule à arrêter une lecture ; un refus, lui, reste sur sa chose | `socle::echec::Panne`, `de_cote`, `ou_son_refus` | `socle/src/echec.rs` |
| l'identité d'une paie que compare « ce qui est déjà payé ici n'est pas repris » | `engagement::etats::IdentiteDePaie` | `engagement/src/etats.rs` |
| pourquoi une paie est mise de côté | `engagement::etats::PourquoiDeCote` | `engagement/src/etats.rs` |
| paie d'un autre mois qu'un calcul lit | `engagement::etats::PaieAnterieure` | `engagement/src/etats.rs` |
| le panier d'une paie | `engagement::variables::VariablesDUnePaie` | `engagement/src/variables.rs` |
| les imprévus d'un salarié tels qu'un calcul les reçoit | `engagement::imprevus::ImprevusLus` | `engagement/src/imprevus.rs` |
| le passé d'un salarié dans un mois, tel qu'un panier le porte | `engagement::variables::PasseDUnMois` | `engagement/src/variables.rs` |
| la porte par où ce qu'un geste traverse lit ce que sa compagnie a écrit hors de ses fiches et de ses engagements | `engagement::variables::VariablesDeLaCompagnie` | `engagement/src/variables.rs` |
| le catalogue des rubriques d'une compagnie, toutes ses époques | `droit::catalogue::Catalogues` | `droit/src/catalogue.rs` |
| ce que le geste a lu d'un mois pour un salarié, la seule lecture des paies d'un mois d'avant | `engagement::etats::LuDUnMois` | `engagement/src/etats.rs` |
| une validation en cours, en valeur | `engagement::etats::EnValidation` | `engagement/src/etats.rs` |
| un chapitre écrit d'un engagement dans le fichier de son mois | `engagement::paies::Chapitre` | `engagement/src/paies.rs` |
| l'affiche d'une carte en saisie | `engagement::affiches::RenduDeLAffiche` | `engagement/src/affiches.rs` |
| ce qu'une paie validée apporte à son année, écrit avec sa page | `engagement::annee::ApportALAnnee`, `engagement::annee::KilometresPayes` | `engagement/src/annee.rs` |
| le fichier des apports d'un mois | `engagement::paies::FichierDesApports` | `engagement/src/paies.rs` |
| ce qu'un mois apporte à l'année d'un salarié, lu une fois par geste | `engagement::annee::ApportsDUnMois`, `engagement::annee::VerseeDansLAnnee` | `engagement/src/annee.rs` |
| le refus du calcul d'un chapitre, écrit à la place de sa page | `engagement::paies::RefusDuChapitre` | `engagement/src/paies.rs` |
| les bulletins d'un mois, lus sur les pages écrites sans rien calculer | `engagement::etats::BulletinsDuMois` | `engagement/src/etats.rs` |
| les chapitres qu'une revalidation touche, lus champ par champ dans ce qui change de la saisie qu'elle remplace à la sienne | `engagement::etats::ChapitresTouches` | `engagement/src/etats.rs` |
| les engagements en saisie d'un écran qui se calculent comme leur validation les calculera, et pour leur seule carte | `engagement::etats::CommeLeurValidation` | `engagement/src/etats.rs` |
| chiffres d'une paie reprise que lisent les montants de l'année | `engagement::etats::ChiffresDUneReprise` | `engagement/src/etats.rs` |
| paie reprise telle que la lisent les montants de l'année d'un établissement | `engagement::etats::RepriseDeLAnnee` | `engagement/src/etats.rs` |
| un mois des paies de l'année d'un établissement | `declarations::dsn::MoisDeLAnnee` | `declarations/src/dsn.rs` |
| ce qu'un bulletin compte autrement que la DSN de la même paie, et lequel la compagnie retient | `engagement::importe::ActiviteDuBulletin` | `engagement/src/importe.rs` |
| sort du salaire brut qu'une compagnie dit d'une paie reprise | `engagement::importe::SortDuBrut` | `engagement/src/importe.rs` |
| graine d'une paie versée | `engagement::importe::GraineDUnePaie` | `engagement/src/importe.rs` |
| paie reprise qu'un calcul d'un autre mois lit | `engagement::importe::PaieReprise` | `engagement/src/importe.rs` |
| cumuls de l'année à la reprise | `droit::fiche::CumulsReprise` | `droit/src/fiche.rs` |
| ce que les paies reprises ajoutent à la masse du plafond | `engagement::conges::MasseDesReprises` | `engagement/src/conges.rs` |
| paie reprise dans la masse du plafond | `engagement::conges::RepriseComptee` | `engagement/src/conges.rs` |
| contrat qu'un certificat Congés Spectacles couvre | `documents::conges_spectacles::ContratDuCertificat` | `documents/src/conges_spectacles.rs` |
| compte de congés payés d'un contrat | `engagement::conges::CompteDuContrat` | `engagement/src/conges.rs` |
| congés qu'une période a fait gagner | `engagement::conges::CongesGagnes` | `engagement/src/conges.rs` |
| mois payé d'un contrat, tel que sa paie validée le porte | `documents::conges_spectacles::MoisPaye` | `documents/src/conges_spectacles.rs` |
| population | `droit::natures::Paie` | `droit/src/natures.rs` |
| sorte d'une case de fiche | `droit::fiche::SorteDeCase` | `droit/src/fiche.rs`, `routes/src/fiches/rendue.rs` |
| ce que la table des fiches dit d'un texte libre | `droit::cases_des_fiches::SorteDeTexte` | `droit/src/cases_des_fiches.rs` |
| ligne de paie | `engagement::ligne::LignePaie` | `engagement/src/ligne.rs` |
| forme d'une case | `routes::catalogue::Forme` | `routes/src/catalogue.rs`, `engagement/src/carte.rs`, `routes/src/ouverture.rs` |
| liste fermée | `socle::liste::ListeFermee` | `socle/src/liste.rs`, `routes/src/catalogue.rs` |
| charge d'une route déclarée | `routes::declaration::ValeurDeLaCharge` | `routes/src/declaration.rs`, `routes/src/catalogue.rs` |
| ligne de rémunération | `engagement::calcul::LigneBrut`, `engagement::calcul::LigneRattachee` | `engagement/src/calcul.rs` |
| ligne du bulletin dont le montant change d'une version de l'engagement à l'autre | `documents::bulletin::LigneChangee` | `documents/src/bulletin.rs` |
| attente des documents d'un salarié pour un mois, la même pour toutes ses lignes | `routes::documents::AttenteDesDocuments` | `routes/src/documents.rs` |
| ce qui a changé pour un salarié dont les documents du mois sont partis et dont un bulletin est à refaire | `routes::documents::CeQuiAChange` | `routes/src/documents.rs` |
| ligne de cotisation | `calcul::cotisation::LigneCotisation` | `calcul/src/cotisation.rs` |
| versement mobilité | `droit::bareme::VersementMobilite` | `droit/src/bareme.rs` |
| réponse au versement mobilité | `droit::forme_bareme::ReponseAuVersementMobilite` | `droit/src/forme_bareme.rs` |
| ce que la compagnie dit de son versement mobilité | `droit::bareme::VersementMobiliteDit` | `droit/src/bareme.rs` |
| salarié | `IdSalarie`, `droit::fiche::FicheSalarie` | `droit/src/contexte.rs`, `droit/src/fiche.rs` |
| compagnie | `compagnie::installation::Compagnie` | `compagnie/src/installation.rs` |
| spectacle | `IdSpectacle`, `droit::fiche::Spectacle` | `droit/src/contexte.rs`, `droit/src/fiche.rs` |
| fiche | `droit::fiche::NomDeFiche`, `Datee<T>` | `droit/src/fiche.rs` |
| fiche nommée | `FicheNommee` | `droit/src/fiche.rs` |
| case à remplir | `droit::fiche::CaseARemplir` | `droit/src/fiche.rs`, `routes/src/fiches/rendue.rs` |
| page de la Configuration, dont le nom ne s'écrit que là | `PageDeLaConfiguration`, `page!` | `droit/src/page.rs` |
| groupe du menu de la Configuration : son titre et ses pages, que la page pose tels quels | `GroupeDuMenu` | `droit/src/page.rs` |
| endroit où vit une case à remplir | `droit::fiche::OuRemplir` | `droit/src/fiche.rs` |
| ce qui manque à une carte pour se calculer | `routes::mois::ACompleter` | `routes/src/mois.rs` |
| ce qu'une fiche de la compagnie porte et que le moteur ne lit pas | `droit::fiche::NonLu` | `droit/src/fiche.rs` |
| ce qu'une case d'une fiche règle quand elle ne se lit pas | `droit::fiche::CeQueRegleUneCase` | `droit/src/fiche.rs` |
| valeur d'une fiche à saisir de nouveau | `droit::fiche::ValeurARedire` | `droit/src/fiche.rs` |
| valeur illisible | `socle::forme::ValeurIllisible` | `socle/src/forme.rs` |
| valeur lue ou illisible | `socle::forme::LueOuIllisible` | `socle/src/forme.rs` |
| fichier de compagnie écrit avant que chaque source porte son lien | `socle::forme::SansSourceSansLien` | `socle/src/forme.rs` |
| clés inconnues d'une forme | `socle::forme::ClesInconnues` | `socle/src/forme.rs` |
| fiche visée par l'import | `FicheVisee` | `import/src/reponse.rs` |
| pièce d'où vient une valeur reprise | `import::reponse::Source` | `import/src/reponse.rs` |
| ce que l'import n'a pas écrit d'une fiche, et pourquoi | `import::reponse::FicheNonEcrite` | `import/src/reponse.rs` |
| ce qu'une page non reprise dit à l'éditeur, et pas à la personne | `import::reponse::PourLEditeur` | `import/src/reponse.rs` |
| ce qui rapproche deux bulletins qu'un import rattache à la même paie sans les mêmes montants, sans un montant | `import::reponse::DeuxBulletins` | `import/src/reponse.rs` |
| les numéros que deux bulletins impriment | `import::reponse::NumerosImprimes` | `import/src/reponse.rs` |
| dernière fois que les pièces reprises portent un salarié | `import::derniere_piece::DernierePiece` | `import/src/derniere_piece.rs` |
| pièce qui porterait ce qui manque à la configuration | `declarations::dsn_lue::PieceQuiLaPorte` | `declarations/src/dsn_lue.rs` |
| valeur non lue d'une DSN | `declarations::dsn_lue::NonLue` | `declarations/src/dsn_lue.rs` |
| fichier qu'on ne reconnaît pas comme une DSN | `declarations::dsn_lue::PasUneDsn` | `declarations/src/dsn_lue.rs` |
| ce que l'import a repris | `declarations::demarrage::CeQueLImportARepris` | `declarations/src/demarrage.rs` |
| ce qu'une DSN pourrait donner à la configuration, après un import sans DSN | `declarations::demarrage::ParUneDsn` | `declarations/src/demarrage.rs` |
| valeur proposée | `declarations::demarrage::ValeurProposee` | `declarations/src/demarrage.rs` |
| ce qui atteste un contrat ou complète une paie | `Attestant` | `import/src/reponse.rs` |
| champ qu'un bulletin et la paie qu'il complète disent autrement | `ChampDEcart` | `import/src/reponse.rs` |
| bloc du compte rendu d'un import | `BlocDImport` | `import/src/attestes.rs` |
| d'où le calendrier tient un contrat passé | `SourceDuContratPasse` | `routes/src/mois.rs` |
| nature d'une AEM qui corrige | `NatureDUneAem` | `import/src/aem_lu.rs` |
| avertissement d'un bulletin lu | `import::bulletin_lu::Avertissement` | `import/src/bulletin_lu.rs` |
| sorte d'un message à l'éditeur | `SorteDeMessage` | `routes/src/import.rs` |
| question d'identité de l'import | `QuestionDIdentite` | `import/src/reponse.rs` |
| réponse à une question d'identité | `ReponseDIdentite` | `routes/src/importation/identite.rs` |
| réponse « ce n'est pas la même personne », gardée | `PasLaMemePersonne` | `routes/src/importation/identite.rs` |
| contrat repris qu'une AEM, un bulletin ou un certificat et la DSN datent autrement | `ContratDitAutrement` | `routes/src/importation/incident.rs` |
| les réponses gardées | `ReponsesDIdentite` | `routes/src/importation/identite.rs` |
| questions d'identité qui attendent la compagnie, leur titre, et ce qui ne s'est pas relu pour les poser | `IdentitesEnAttente` | `routes/src/importation/identite.rs` |
| ce que `importer` rend | `CompteRenduDeLImport` | `routes/src/import.rs` |
| titres du compte rendu de l'import | `MotsDuCompteRenduDeLImport` | `routes/src/import.rs` |
| geste qu'une route rend et que la page dessine en bouton | `GesteDeRoute` | `routes/src/imprevus.rs` |
| rang d'un geste rendu dans son écran | `RangDuGeste` | `routes/src/ecran.rs` |
| gestes de la carte ouverte d'un engagement, que sa carte rendue porte toujours | `routes::engagement::GestesDeLaCarte` | `routes/src/engagement.rs` |
| ce qu'est une carte pour ses gestes : en saisie, validée, modifiée | `routes::engagement::EtatDeLaCarte` | `routes/src/engagement.rs` |
| ce que la boîte d'un imprévu reçoit de la carte, ou du salarié, d'où elle s'ouvre | `routes::imprevus::ChargeDeLaPorte` | `routes/src/imprevus.rs` |
| ce que la DSN reprise déclare autrement que le logiciel | `ValeurDeclaree` | `import/src/reponse.rs` |
| valeur d'un contrat repris que la DSN reprise déclare autrement que sa carte | `ValeurDuContrat` | `import/src/reponse.rs` |
| matricule qu'une DSN qui arrive déclare autrement que la fiche | `ValeurDuMatricule` | `import/src/reponse.rs` |
| sort de cette valeur | `SortDeLaValeur` | `import/src/reponse.rs` |
| ce que l'import en dit | `ValeurDeLaDsn` | `import/src/reponse.rs` |
| image de l'identité de la compagnie | `SorteDImage` | `documents/src/lib.rs` |
| format d'une image posée | `FormatDImage` | `fabrique-pdf/src/alleger.rs` |
| allègement d'une image à sa pose | `Allegement` | `routes/src/identite.rs` |
| image reçue telle qu'elle se poserait | `ImageAPoser` | `routes/src/identite.rs` |
| ce que l'allègement d'une image a donné, tel que la phrase le dit | `Allege` | `routes/src/identite.rs` |
| image allégée par la fabrique | `Allegee` | `fabrique-pdf/src/alleger.rs` |
| numéro du format d'une description donnée à la fabrique | `NumeroDuFormat` | `fabrique-pdf/src/description.rs` |
| source de la durée d'un préavis | `SourceDuPreavis` | `engagement/src/solde.rs` |
| durée d'un préavis | `DureeDuPreavis` | `engagement/src/solde.rs` |
| durée d'un préavis dans l'unité de son texte, des mois ou des jours | `TempsDePreavis` | `droit/src/clauses.rs` |
| préavis d'une fin de contrat | `Preavis` | `engagement/src/saisie.rs` |
| préavis que le solde compte | `PreavisCompte` | `engagement/src/solde.rs` |
| préavis que la convention dit pour un salarié | `PreavisDit` | `droit/src/clauses.rs` |
| fiche saisie | `FicheSaisie` | `droit/src/fiche.rs` |
| faute d'une case saisie | `FauteDeCase` | `droit/src/fiche.rs` |
| saisie qui colle deux cases | `SaisieCollee` | `droit/src/fiche.rs` |
| fiche proposée | `FicheProposee` | `import/src/proposee.rs` |
| note d'une fiche | `NoteDeFiche` | `droit/src/fiche.rs` |
| fiche à juger | `FicheAJuger` | `droit/src/cases_des_fiches.rs` |
| ce qu'une case écrit | `MotEcrit` | `socle/src/ecriture.rs` |
| valeur d'une case d'une fiche | `ValeurDeCase` | `socle/src/ecriture.rs` |
| liste lue élément par élément | `socle::forme::Liste` | `socle/src/forme.rs` |
| liste qu'un fichier ne peut pas laisser vide | `socle::forme::AuMoinsUn` | `socle/src/forme.rs` |
| fenêtre de dépôt d'une DSN | `FenetreDeDepot` | `declarations/src/echeance_dsn.rs` |
| borne qu'un texte pose, son nombre et le côté qu'elle retient (« inférieur à 3 % ») | `Borne` | `socle/src/valeur_de_texte.rs` |
| ce qui fonde une valeur : un texte, ou plusieurs | `droit::source::Fondement` | `droit/src/source.rs` |
| anciennetés qu'un texte vise (celles d'une tranche, d'un palier, d'une ligne) | `Anciennetes` | `socle/src/anciennetes.rs` |
| ligne d'un tableau d'ancienneté : des années, et les mois de salaire de sa case | `LigneDAnciennete` | `socle/src/anciennetes.rs` |
| heures de la semaine qu'un texte vise par leur rang (« de la 36e à la 43e heure ») | `HeuresDeLaSemaine` | `socle/src/anciennetes.rs` |
| ce qu'une année d'ancienneté donne d'un mois de salaire, tel que le texte l'écrit | `PartDUnMois` | `droit/src/mois_de_salaire.rs` |
| salaire qu'un arrêt fait perdre à un contrat d'usage, et ce que la caisse des Congés Spectacles en compte | `engagement::imprevus::SalairePerdu`, `Carte::salaire_perdu` | `engagement/src/imprevus.rs` |
| ce qu'un texte garantit du salaire pendant un arrêt : une part, ou tout | `PartMaintenue` | `droit/src/maintien.rs` |
| ancienneté qui ouvre un droit | `droit::clauses::AncienneteRequise` | `droit/src/clauses.rs` |
| âge auquel la clause de retraite d'une convention vaut | `droit::clauses::AgeRequis` | `droit/src/clauses.rs` |
| durée légale de la semaine, au-delà de laquelle une heure est supplémentaire | `droit::mots::DureeLegale` | `droit/src/mots.rs` |
| fins de contrat pour motif économique qu'une convention distingue des autres licenciements | `droit::clauses::MotifsEconomiques` | `droit/src/clauses.rs` |
| préavis entier qu'une convention fixe à des âges et à des anciennetés | `droit::clauses::PreavisAUnAge` | `droit/src/clauses.rs` |
| clause d'une convention sur la mise ou le départ à la retraite | `droit::clauses::ClauseDeRetraite` | `droit/src/clauses.rs` |
| maintien de salaire qu'une convention garantit pour un arrêt des origines qu'il couvre | `droit::clauses::MaintienDUnArret` | `droit/src/clauses.rs` |
| ce qui a causé un arrêt, quand un texte peut y maintenir le salaire | `droit::maintien::Origine` | `droit/src/maintien.rs` |
| période dont un texte compte les jours déjà indemnisés ; son départ | `JoursDejaIndemnises`, `DepartDuCompte` | `droit/src/maintien.rs` |
| la même, telle que l'article d'une convention l'écrit | `droit::clauses::CompteDesJoursIndemnises` | `droit/src/clauses.rs` |
| ce que la loi et la convention donnent en brut à un arrêt du mois | `engagement::maintien::ComplementsDUnArret` | `engagement/src/maintien.rs` |
| carence d'un arrêt, telle que l'article d'une convention l'écrit | `droit::clauses::CarenceDUnArret` | `droit/src/clauses.rs` |
| nombre de fois qu'un texte dit (« deux fois », « le double », « 0,42 x SR », « affecté du coefficient 1,4 ») | `Fois` | `socle/src/valeur_de_texte.rs` |
| durée qu'un texte dit en jours ou en mois | `DureeCivile` | `socle/src/valeur_de_texte.rs` |
| rang qu'un texte dit (« à partir du 29e jour ») | `Rang` | `socle/src/valeur_de_texte.rs` |
| âges qu'un texte vise, de l'un à l'autre | `Ages` | `socle/src/valeur_de_texte.rs` |
| jour qu'un texte fixe dans l'année | `JourDUneAnnee` | `socle/src/valeur_de_texte.rs` |
| nombre de paies qu'une moyenne prend (« les trois dernières paies ») | `DernieresPaies` | `socle/src/valeur_de_texte.rs` |
| arrondi qu'un texte dit (« à l'euro le plus proche ») | `Arrondi` | `socle/src/arrondi.rs` |
| les arrondis, lus dans leurs phrases : une cotisation, ce qui se déclare, ce qui se doit au fisc, un effectif, un taux réduit d'artiste… ; à quelle unité, et vers où | `droit::grammaire::arrondis::{Arrondis, ArrondiLu}` ; `socle::arrondi::{Unite, Vers}` | `droit/src/grammaire/arrondis.rs` |
| compte d'une boucle ou d'une liste, qui ne se confond pas avec une valeur d'un texte | `Compte` | `socle/src/compte.rs` |
| règle qu'un texte fixe, ses valeurs dites par sa citation | `droit::regles::Regles` et ses règles (`regle!`) | `droit/src/regles.rs`, `droit/src/source.rs` |
| ce qu'une donnée livrée peut contenir : des règles et ce qu'elles désignent ; un nombre seul n'y compile pas | `Regle` (`regles!`, `donnee_livree!`, `table_relevee!`), exigé par `forme::livree` | `socle/src/valeur_de_texte.rs`, `droit/src/source.rs` |
| nombre par lequel un texte divise, jamais nul | `Diviseur<G>` | `socle/src/valeur_de_texte.rs` |
| ce que le logiciel nomme à côté d'une règle (une rubrique, un motif, un libellé) sans être une valeur d'un texte | `Designation` (`regle!`, `designe`) | `socle/src/valeur_de_texte.rs` |
| mots à nous, sans aucun chiffre | `Mots` | `socle/src/valeur_de_texte.rs` |
| mots repris d'un texte, que sa citation dit | `MotsDuTexte` | `socle/src/valeur_de_texte.rs` |
| nom affiché, qui peut porter un chiffre et ne calcule rien (« Artiste 1re catégorie ») | `Libelle` | `socle/src/valeur_de_texte.rs` |
| tranche qu'un texte pose, de l'un à l'autre nombre, d'un seul côté, ou un seul nombre (« 8 à 11 ») | `Palier` | `socle/src/valeur_de_texte.rs` |
| montant lu dans une case de tableau, qui peut s'écrire sans « € » | `MontantDUneCase` | `socle/src/valeur_de_texte.rs` |
| en-tête d'un tableau de salaires, qui dit de quoi ses montants sont le prix (« Salaire minimum hebdomadaire ») | `EnTete`, `EnTeteDUneGrille`, `TableauDeSalaires` | `droit/src/minima.rs` |
| tableau des artistes de la 3097, ses deux en-têtes (la journée, la semaine) et ses lignes | `droit::minima::TableauDesArtistes` | `droit/src/minima.rs` |
| le mot de cet en-tête (le mois, la semaine, le cachet) | `PrixDe` | `socle/src/valeur_de_texte.rs` |
| ce que compte une ligne de paie dont l'unité ne le dit pas entier, avec son texte | `CompteDe`, `droit::grammaire::mesures::LigneDeConges`, `droit::grammaire::mesures::LigneDHeuresSupplementaires` | `socle/src/valeur_de_texte.rs`, `droit/src/grammaire/mesures/manieres.rs` |
| tous les combien un texte révise sa valeur | `Revision` | `socle/src/valeur_de_texte.rs` |
| contribution annuelle, payée hors DSN une fois l'an | `droit::echeancier::ContributionAnnuelle` | `droit/src/echeancier.rs` |
| clé d'échéance | `CleDEcheance` | `routes/src/rappels.rs` |
| échéance de l'année | `droit::echeancier::CleDAnnuelle` | `droit/src/echeancier.rs` |
| dernier jour d'une échéance de l'année | `DernierJour` | `socle/src/valeur_de_texte.rs` |
| genre d'une échéance | `GenreDEcheance` | `routes/src/rappels.rs` |
| ce que vise l'échéance d'un salarié | `QuoiDuSalarie` | `routes/src/rappels.rs` |
| fins de contrat dites déjà déclarées ailleurs | `routes::rappels::FinsDitesDeclarees` ; l'une d'elles : `routes::obligations::DiteDeclaree` | `routes/src/rappels.rs`, `routes/src/obligations.rs` |
| tournure d'une échéance | `droit::echeances::Tournure` | `droit/src/echeances.rs` |
| origine d'un mois des états | `documents::etats_paie::OrigineDuMois` | `documents/src/etats_paie.rs` |
| étape du dépôt d'une déclaration écrite | `EtapeDuDepot` | `routes/src/etapes.rs` |
| mode d'un envoi | `socle::mode::Mode` | `socle/src/mode.rs` |
| pour quoi la DSN d'un mois se fabrique | `routes::gestes::depart::DsnPour` | `routes/src/gestes/depart.rs` |
| mode de remise d'une pièce remise aux salariés | `ModeDeRemise` | `documents/src/lib.rs` |
| sorte d'un envoi au journal des envois | `documents::Acte` | `documents/src/lib.rs` |
| place où se dit la remise | `PlaceDeLaRemise` | `envois/src/etats.rs` |
| place du mois dans un contrat | `engagement::PlaceDuMois` | `engagement/src/lib.rs` |
| ce que la compagnie a pris en charge des trajets d'un salarié dans l'année civile, pour la limite du forfait mobilités durables | `engagement::TransportsDeLAnnee` | `engagement/src/lib.rs` |
| ce que la DSN sait d'un contrat | `droit::natures::ConnuDeLaDsn` | `droit/src/natures.rs` |
| une fin de la liste des fins à signaler | `routes::imprevus::FinASignaler` | `routes/src/imprevus.rs` |
| début d'un contrat au mois d'une étape | `routes::etapes::DebutDansLeMois` | `routes/src/etapes.rs` |
| acte d'un carré qui a des pièces, dont s'ouvre la boîte | `routes::etapes::ActeDuCarre` | `routes/src/etapes.rs` |
| boîte d'un carré de l'engagement dont on l'ouvre, que `pieces-parties` rend avec les pièces parties | `routes::etapes::BoiteDUnCarre` | `routes/src/etapes.rs` |
| écran qui s'ouvre en boîte, d'un geste dont la route le dit dans sa fiche | `routes::ecran::EcranEnBoite` | `routes/src/ecran.rs` |
| versions d'une ligne de l'état du mois, sous sa carte fermée | `routes::etapes::VersionsDeLaLigne` | `routes/src/etapes.rs` |
| ligne d'un engagement du mois telle que la page la lit | `routes::etapes::LigneLue` | `routes/src/etapes.rs` |
| carte rendue, le seul type qui la porte | `routes::etapes::CarteRendue` | `routes/src/etapes.rs` |
| ligne ouverte d'une carte, telle que l'aperçu de la carte la rend | `routes::etapes::LigneOuverte` | `routes/src/etapes.rs` |
| quelle carte on rend | `routes::etapes::QuelleCarte` | `routes/src/etapes.rs` |
| aperçu d'une carte qu'on ouvre : sa paie, son état et ses gestes, sans son mois | `routes::mois::ApercuDUneCarte` | `routes/src/mois.rs` |
| ligne entière d'un engagement, les états de sa carte | `routes::etapes::LigneDePage` | `routes/src/etapes.rs` |
| ligne fermée d'un engagement validé | `routes::etapes::LigneFermee` | `routes/src/etapes.rs` |
| ce qu'une ligne fermée dit de sa paie | `routes::mois::PaieFermee` | `routes/src/mois.rs` |
| carré d'une ligne fermée | `routes::etapes::CarreFerme` | `routes/src/etapes.rs` |
| fenêtre d'une case du tableau de bord (DPAE, Contrats, DSN, Documents) | `routes::ecran::EcranEnBoite::du_tableau_de_bord` | `routes/src/ecran.rs` |
| fenêtre des DPAE du mois | `routes::etapes::EmbauchesDuMois` | `routes/src/etapes.rs` |
| ce qu'une embauche cochée ajoute aux gestes de la fenêtre des DPAE | `routes::depots::PartDeLaDpae` | `routes/src/depots.rs` |
| DPAE écrite du mois, pas encore partie en réel | `routes::depots::DpaeDuMois` | `routes/src/depots.rs` |
| DSN désignée, d'un mois ou d'un signalement | `routes::depots::DsnDesignee` | `routes/src/depots.rs` |
| ce qu'un refus porte à part, tel que la route le rend et le relit, la seule forme qu'un refus des routes fabrique | `routes::enveloppe::APart` | `routes/src/enveloppe.rs` |
| fichier ou dossier que le poste a fait ouvrir | `compagnie::poste::OuvertureAuPoste` | `compagnie/src/poste.rs` |
| PDF qu'aucun programme du poste n'a ouvert | `compagnie::poste::PdfPasOuvert`, `moteur::interface::PdfAMontrer` (en base64, pour la page) | `compagnie/src/poste.rs`, `moteur/src/interface/mod.rs` |
| geste qui se confirme | `routes::ecran::ConfirmerLeGeste` | `routes/src/ecran.rs` |
| ce qu'un écran attend | `routes::ecran::AttenteDeLEcran` | `routes/src/ecran.rs` |
| fenêtre de la DSN du mois ou d'un signalement, rendue par `depot-apercu` | `routes::depots::EcranDuDepot` | `routes/src/depots.rs`, `routes/src/apercu_dsn.rs` |
| case où mène un geste, dans la carte d'un contrat | `routes::etapes::CaseDUneCarte` | `routes/src/etapes.rs` |
| écran de ce qui est dû dans un mois, rendu par `fins-de-contrat` | `routes::imprevus::EcranDesDus` | `routes/src/imprevus.rs` |
| jour payé pendant un imprévu, à retirer de sa ligne | `routes::imprevus::JourARetirer` | `routes/src/imprevus.rs` |
| jours à retirer, vérifiés avant toute écriture | `routes::imprevus::JoursARetirer` | `routes/src/imprevus.rs` |
| boîte qui dit un envoi refusé par la compagnie | `envois::branchement::BoiteDuRefus` | `envois/src/branchement.rs` |
| flèches d'une carte dont le contrat déborde du mois | `routes::mois::Chevrons` | `routes/src/mois.rs` |
| case | `NomDeCase`, `CaseDePiece`, toutes deux `CaseDeFiche` | `droit/src/fiche.rs` |
| mémoire d'une fiche datée | un champ facultatif de la fiche datée d'un salarié, du type de ce qu'il garde | `droit/src/fiche.rs` |
| rubrique | `droit::catalogue::Rubrique` | `droit/src/catalogue.rs` |
| rubrique livrée telle que `rubriques-base.json` l'écrit | `RubriqueLivree` | `droit/src/catalogue.rs` |
| régime d'une rubrique : cotise-t-elle, s'impose-t-elle, entre-t-elle aux Congés Spectacles, chaque réponse avec son texte | `RegimeDeRubrique` | `droit/src/catalogue.rs` |
| frais que l'arrêté laisse hors de l'assiette de la déduction forfaitaire, par profession | `FraisHorsAssiette` | `droit/src/forme_bareme.rs` |
| frais qui cotise toujours avec la déduction forfaitaire | `FraisNonCumules` | `droit/src/forme_bareme.rs` |
| avantage que l'arrêté laisse hors de l'assiette de la déduction forfaitaire | `AvantageHorsAssiette` | `droit/src/forme_bareme.rs` |
| part du salaire perdu par un arrêt que compte la caisse des Congés Spectacles | `SalairePerduAuxConges` | `droit/src/grammaire/mesures/parts.rs` |
| réponse d'un régime à une question, avec le texte qui la dit | `ReponseDuRegime` | `droit/src/catalogue.rs` |
| nom d'un régime, que chaque rubrique livrée écrit | `NomDeRegime` | `droit/src/catalogue.rs` |
| mention que la loi exige du contrat écrit, et l'article qui l'exige | `MentionDeLaLoi` | `droit/src/natures.rs` |
| nom d'une mention que la loi exige | `NomDeMention` | `droit/src/natures.rs` |
| marqueur par lequel le contrat d'une nature porte une mention | `MentionDuContrat` | `droit/src/natures.rs` |
| mention que le contrat d'une nature doit porter | `MentionExigee` | `droit/src/natures.rs` |
| phrase que le contrat imprime pour renvoyer à la loi, et les articles qu'elle résume | `PhraseDeRenvoi` | `droit/src/natures.rs` |
| codes types de personnel que le moteur nomme au bordereau de l'Urssaf | `CodesDuBordereau` | `droit/src/grammaire/mesures/bordereau.rs` |
| code type de personnel, par le libellé que l'Urssaf lui donne | `CodeDuBordereau` | `droit/src/grammaire/mesures/bordereau.rs` |
| listes d'États dont se déduit la nationalité que la DSN déclare | `Nationalites` | `droit/src/regles.rs` |
| liste d'États qu'un texte nomme | `ListeDEtats` | `droit/src/regles.rs` |
| textes livrés des règles générales, avant leur lecture | `TextesDesRegles`, `TextesDesContratsExclus` | `droit/src/regles.rs` |
| effectif à partir duquel la norme donne un autre code au contrat d'apprentissage | `DispositifDUnApprenti`, `CodesDUnApprenti` | `droit/src/regles.rs` |
| temps que la plate-forme de la DSN garde un retour | `droit::grammaire::mesures::RetoursGardes` | `droit/src/grammaire/mesures.rs` |
| combien de temps après un CDD un CDI le continue, quand sa carte ne le dit pas (« Suite du CDD ») | `droit::grammaire::mesures::SuiteDUnCdd`, `engagement::solde::suite_d_un_cdd` | `droit/src/grammaire/mesures/loi.rs` |
| ce qu'un texte compte au prorata, de jours, d'heures ou de salaire | `droit::grammaire::mesures::Proratisation` | `droit/src/grammaire/mesures/proratas.rs` |
| une somme rapportée à des heures | `droit::grammaire::mesures::Rapportee` | `droit/src/grammaire/mesures/operations.rs` |
| le produit d'une rémunération et d'un coefficient | `droit::grammaire::mesures::Produit` | `droit/src/grammaire/mesures/operations.rs` |
| le lieu habituel de travail, jamais celui d'un déplacement | `droit::grammaire::mesures::LieuHabituel` | `droit/src/grammaire/mesures/operations.rs` |
| un contrat du spectacle, dont les DSN précédentes disent l'historique | `droit::grammaire::mesures::HistoriqueReconstitue` | `droit/src/grammaire/mesures/operations.rs` |
| une fin de contrat qui se signale, sauf quand une seule DSN le porte en entier | `droit::grammaire::mesures::FinSignalee` | `droit/src/grammaire/mesures/operations.rs` |
| une somme comprise dans le montant global | `droit::grammaire::mesures::Comprise` | `droit/src/grammaire/mesures/operations.rs` |
| une majoration sur les heures faites au-delà | `droit::grammaire::mesures::SurLesHeuresFaites` | `droit/src/grammaire/mesures/operations.rs` |
| une assiette multipliée par son coefficient majoré | `droit::grammaire::mesures::AssietteMajoree` | `droit/src/grammaire/mesures/operations.rs` |
| ce que la limite du mois laisse encore | `droit::grammaire::mesures::DansLaLimite` | `droit/src/grammaire/mesures/operations.rs` |
| plusieurs contrats du même métier, comptés une fois | `droit::grammaire::mesures::UnSeul` | `droit/src/grammaire/mesures/operations.rs` |
| le taux officiel du jour de la mission | `droit::grammaire::mesures::AuTauxDuJour` | `droit/src/grammaire/mesures/operations.rs` |
| un taux reçu le jour du paiement | `droit::grammaire::mesures::RecuAuPaiement` | `droit/src/grammaire/mesures/operations.rs` |
| la valeur qui s'applique un jour donné, et l'avertissement de celle qui n'est plus à jour | `droit::valeur_datee::{au_jour, EnVigueur}` | `droit/src/valeur_datee.rs` |
| quand une valeur vaut, et si son texte dit ce qui se fait ensuite | `SesDates`, `DispositionContraire` | `sources/socle/src/grandeurs/formule.rs` |
| la dernière tranche, pour tout ce qui suit | `droit::grammaire::mesures::PourLesSuivantes` | `droit/src/grammaire/mesures/operations.rs` |
| être dans la liste officielle | `droit::grammaire::mesures::DansLaListe` | `droit/src/grammaire/mesures/operations.rs` |
| le pays de rattachement d'un territoire | `droit::grammaire::mesures::AuPaysDeRattachement` | `droit/src/grammaire/mesures/operations.rs` |
| ce qu'une délibération institue, et rien sans elle | `droit::grammaire::mesures::ParDeliberation` | `droit/src/grammaire/mesures/operations.rs` |
| une somme négative, qui s'écrit zéro et laisse un crédit | `droit::grammaire::mesures::NulSiNegatif` | `droit/src/grammaire/mesures/operations.rs` |
| un nombre porté à l'entier du dessus | `droit::grammaire::mesures::AuSuperieur` | `droit/src/grammaire/mesures/operations.rs` |
| un préavis de la loi, et l'ancienneté qui le donne | `droit::grammaire::mesures::PreavisDeLaLoi` | `droit/src/grammaire/mesures/preavis.rs` |
| le délai de prévenance d'une fin d'essai, selon la présence | `droit::grammaire::mesures::DelaisDePrevenance`, `droit::grammaire::mesures::DelaiDUnePresence`, `droit::grammaire::mesures::Presence` | `droit/src/grammaire/mesures/preavis.rs` |
| ce qu'une fin de contrat fait du préavis, et du préavis non effectué | `droit::grammaire::mesures::Preavis`, `droit::grammaire::mesures::EffetSurLePreavis`, `droit::grammaire::mesures::EffetSurLIndemnite`, `droit::grammaire::mesures::ParFin` | `droit/src/grammaire/mesures/preavis.rs` |
| ce que la loi doit à la fin d'un contrat, et ce que l'indemnité paie | `droit::grammaire::mesures::FinDeContrat`, `droit::grammaire::mesures::Regime` | `droit/src/grammaire/mesures/fin_de_contrat.rs` |
| ce que la caisse paie d'un arrêt, dès quand et combien, lu dans la loi | `droit::grammaire::mesures::IndemnitesDeLaCaisse` | `droit/src/grammaire/mesures/indemnites_journalieres.rs` |
| ce qui remplace un salaire (chômage, maladie…), et la CSG et la CRDS qui s'en retiennent un jour donné | `droit::grammaire::mesures::RevenuDeRemplacement`, `RevenusDeRemplacement`, `RetenuesDUnRevenuDeRemplacement` | `droit/src/grammaire/mesures/revenus_de_remplacement.rs` |
| ce qui se retient des indemnités d'un arrêt, chaque jour à son taux | `RetenuesDUnArret` | `engagement/src/maintien.rs` |
| quand un mois d'allocation de chômage se paie : une fois fini | `droit::allocation::PaiementDeLAllocation`, `TermeEchu` | `droit/src/allocation.rs` |
| les congés qu'un mois de travail donne, et le plus qu'une année en donne | `droit::grammaire::mesures::AcquisitionDesConges` | `droit/src/grammaire/mesures/conges.rs` |
| ce que la loi dit des congés payés : l'acquisition, la période, ce qu'ils paient | `droit::grammaire::mesures::CongesDeLaLoi`, `droit::grammaire::mesures::PeriodeDeReference`, `droit::grammaire::mesures::IndemniteDeConges` | `droit/src/grammaire/mesures/conges.rs` |
| une indemnité jamais sous ce que le salarié aurait gagné en travaillant | `droit::grammaire::mesures::AuMoinsLeMaintien` | `droit/src/grammaire/mesures/operations.rs` |
| ce que la loi dit des heures supplémentaires et de leurs majorations | `droit::grammaire::mesures::HeuresEnPlusDeLaLoi`, `droit::grammaire::mesures::PremieresHeuresSupplementaires`, `droit::grammaire::mesures::HeuresSuivantes` | `droit/src/grammaire/mesures/heures_en_plus.rs` |
| ce que la loi dit des heures complémentaires : leur plafond, leurs majorations | `droit::grammaire::mesures::PlafondSansAccord`, `droit::grammaire::mesures::PalierComplementaire` | `droit/src/grammaire/mesures/heures_en_plus.rs` |
| ce que les heures en plus retirent des cotisations et de l'impôt | `droit::grammaire::mesures::ReductionSalariale`, `droit::grammaire::mesures::DeductionParHeure`, `droit::grammaire::mesures::ExonerationDeLImpot` | `droit/src/grammaire/mesures/heures_en_plus.rs` |
| le maintien de salaire de la loi : dès quand, combien, combien de temps | `droit::grammaire::mesures::MaintienDeLaLoi`, `droit::grammaire::mesures::AncienneteDuMaintien`, `droit::grammaire::mesures::CarenceDeLaLoi`, `droit::grammaire::mesures::TrancheDeLaLoi` | `droit/src/grammaire/mesures/maintien.rs` |
| ce que l'ancienneté ajoute à chaque tranche du maintien | `droit::grammaire::mesures::Allongement` | `droit/src/grammaire/mesures/maintien.rs` |
| l'indemnité de fin d'un CDD, et ce qui n'y a pas droit | `droit::grammaire::mesures::PrecariteDeLaLoi`, `droit::grammaire::mesures::IndemniteDePrecarite` | `droit/src/grammaire/mesures/precarite.rs` |
| l'indemnité qui vaut deux fois celle de la loi | `droit::grammaire::mesures::LeDouble` | `droit/src/grammaire/mesures/operations.rs` |
| le jour dès lequel une convention indemnise un arrêt | `DebutDIndemnisation` | `droit/src/clauses.rs` |
| l'ancienneté qui ouvre l'indemnité de licenciement, et la fin qui ne l'ouvre pas | `droit::grammaire::mesures::IndemniteDeLicenciement`, `droit::grammaire::mesures::DroitALIndemnite`, `droit::grammaire::mesures::SansIndemnite` | `droit/src/grammaire/mesures/fin_de_contrat.rs` |
| les derniers mois dont se fait un salaire de référence | `droit::grammaire::mesures::MoisDeReference` | `droit/src/grammaire/mesures/fin_de_contrat.rs` |
| un code d'indemnité du bloc 52, et les motifs de rupture qu'il admet | `droit::grammaire::mesures::CodeDIndemnite` | `droit/src/grammaire/mesures/fin_de_contrat.rs` |
| ce que l'impôt exonère d'une indemnité de fin de contrat | `droit::grammaire::mesures::LimitesDeLImpot` | `droit/src/grammaire/mesures/fin_de_contrat.rs` |
| ce qu'une rupture exonère dans la limite du plafond annuel, à compter de 2027 | `droit::grammaire::mesures::RegimeAuPlafond` | `droit/src/grammaire/mesures/fin_de_contrat.rs` |
| le jour dès lequel un texte s'applique | `droit::grammaire::mesures::ACompterDu` | `droit/src/grammaire/mesures/fin_de_contrat.rs` |
| la limite d'un plafond, ce qui s'impose au-delà, le lendemain d'une publication | `droit::grammaire::mesures::JusquAuPlafond`, `droit::grammaire::mesures::ImposeeAuDelaDuPlafond`, `droit::grammaire::mesures::LendemainDeLaPublication` | `droit/src/grammaire/mesures/operations.rs` |
| la part d'une indemnité d'accident qui s'impose, et jusqu'à quand | `droit::grammaire::mesures::PartAuPas` | `droit/src/grammaire/mesures/indemnites_journalieres.rs` |
| une loi : sa publication et le texte qui la fait entrer en vigueur | `droit::permanents::TextesDUneLoi` | `droit/src/permanents.rs` |
| les textes des ruptures dans la limite du plafond | `droit::permanents::TextesDuRegimeAuPlafond` | `droit/src/permanents.rs` |
| une limite, un seuil, en plafonds annuels | `droit::grammaire::mesures::LimiteEnPlafonds`, `droit::grammaire::mesures::SeuilEnPlafonds` | `droit/src/grammaire/mesures/fin_de_contrat.rs` |
| ce que la CSG laisse d'une indemnité sans l'ancienneté | `droit::grammaire::mesures::PartQueLaCsgLaisse` | `droit/src/grammaire/mesures/fin_de_contrat.rs` |
| le plancher d'une rupture conventionnelle, au prorata avant une année | `droit::grammaire::mesures::PlancherConventionnel`, `droit::grammaire::mesures::PlancherAuProrata` | `droit/src/grammaire/mesures/fin_de_contrat.rs` |
| l'indemnité d'un départ à la retraite, ses paliers | `droit::grammaire::mesures::IndemniteDeDepart` | `droit/src/grammaire/mesures/fin_de_contrat.rs` |
| de deux formules, la plus avantageuse | `droit::grammaire::mesures::LaPlusAvantageuse` | `droit/src/grammaire/mesures/operations.rs` |
| une année incomplète, une prime annuelle, à due proportion | `droit::grammaire::mesures::ParMoisComplets`, `droit::grammaire::mesures::PrimeAuProrata` | `droit/src/grammaire/mesures/operations.rs` |
| une indemnité jamais sous celle du licenciement | `droit::grammaire::mesures::AuMoinsCelleDuLicenciement` | `droit/src/grammaire/mesures/operations.rs` |
| une indemnité sans CSG jusqu'au dû, imposée comme un salaire, ou exonérée de cotisations | `droit::grammaire::mesures::JusquAuDu`, `droit::grammaire::mesures::ImposeeCommeUnSalaire`, `droit::grammaire::mesures::ExonereeDeCotisations` | `droit/src/grammaire/mesures/operations.rs` |
| de la loi et de la convention, ce qui est le plus favorable | `droit::grammaire::mesures::LePlusFavorable` | `droit/src/grammaire/mesures/operations.rs` |
| tous les calculs au prorata : mois commencé, absence, temps partiel | `droit::grammaire::mesures::Proratas` | `droit/src/grammaire/mesures/proratas.rs` |
| le délai qu'une compagnie qui cesse son activité a pour déclarer et payer | `droit::grammaire::mesures::CessationDActivite` | `droit/src/grammaire/mesures/loi.rs` |
| un morceau de phrase, et ce que le lecteur en comprend | `droit::grammaire::MorceauLu` | `droit/src/grammaire.rs` |
| la limite d'un grand déplacement qui dure au même endroit, et quand elle baisse | `droit::grammaire::mesures::AffectationSurUnLieu` | `droit/src/grammaire/mesures/loi.rs` |
| le salaire minimum d'un CDDU court ou long de l'audiovisuel (2642) | `droit::grammaire::mesures::CdduAudiovisuel` | `droit/src/grammaire/mesures/loi.rs` |
| le mois d'une déclaration qui se fait une fois l'an | `droit::grammaire::mesures::DeclarationsDeLAnnee` | `droit/src/grammaire/mesures/loi.rs` |
| ligne prévue qui compte entière, faute de dire son début | `LimiteSupposee` | `routes/src/accueil/droits_des_pieces.rs` |
| contrats que l'effectif ne compte pas | `ContratsExclus` | `droit/src/regles.rs` |
| fin de contrat qui ne laisse au salarié ni santé ni prévoyance | `GarantiesMaintenues` | `droit/src/regles.rs` |
| types de la DSN de ce qu'une indemnité de rupture verse au-delà du dû | `IndemniteAuDelaDuDu` | `droit/src/regles.rs` |
| lignes du bulletin qui réunissent plusieurs cotisations | `LignesDuBulletin` | `droit/src/regles.rs` |
| modèle du bulletin : ses rangées, leurs libellés et les lignes de la paie que chacune porte, lus dans l'arrêté | `ModeleDuBulletin`, `RangeeDuModele`, `PartieDuBulletin`, `LibellesDuBulletin` | `droit/src/bulletins.rs` |
| une ligne du bulletin et les cotisations qu'elle réunit | `LigneDuBulletin` | `droit/src/regles.rs` |
| unité d'une rubrique | `Unite` | `socle/src/grandeurs/par.rs` |
| le prix d'une unité d'une ligne ou d'un minimum, qui dit de laquelle | `ParUnite` | `socle/src/grandeurs/par.rs` |
| ce qu'une rubrique compte pour les droits | `ComptePour` | `droit/src/catalogue.rs` |
| ce en quoi se déclare le travail qu'une ligne paie, en heures ou en cachets | `DeclareeEn` | `droit/src/catalogue.rs` |
| case qu'une rubrique fait saisir | `CaseSaisie` | `droit/src/catalogue.rs` |
| origine d'une rubrique | `OrigineDeRubrique` | `droit/src/catalogue.rs` |
| rubrique qui ne change pas le contrat | `HorsDuContrat` | `droit/src/catalogue.rs` |
| ligne qui dit un nombre et ne paie rien | `Mention` | `engagement/src/ligne.rs` |
| ligne d'heures majorées | `MajorationDHeures` | `engagement/src/ligne.rs` |
| ligne d'heures d'une carte, qu'une majoration d'heures peut majorer | `LigneDHeures` | `engagement/src/ligne.rs` |
| ce que la convention doit à un salarié en déplacement, et un frais qu'elle met à la charge de l'employeur sans tarif | `EnDeplacement`, `FraisSansTarif` | `droit/src/minima.rs` |
| ce qu'un texte fixe à tout un personnel sans nommer ses métiers | `RubriqueDUnPersonnel` | `droit/src/minima.rs` |
| ce qu'un texte fixe à tout un personnel dont est le métier, dans l'aide d'une ligne | `ReglesDuPersonnel` | `routes/src/convention_du_metier.rs` |
| un texte à lire, tel qu'on le montre | `TexteALire` | `droit/src/source.rs` |
| un passage à lire sous un calcul : ses mots et son lien | `PassageALire` | `droit/src/source.rs` |
| personnel qu'un texte vise en entier | `Personnel` | `droit/src/minima.rs` |
| à qui un texte fixe ce qu'il fixe à tout un personnel | `APersonnel` | `droit/src/minima.rs` |
| les personnels qu'un texte nomme, un au moins, chacun une fois | `PersonnelsNommes` | `droit/src/minima.rs` |
| des métiers qu'un texte désigne par ce qu'ils font, sans les nommer un par un | `MetiersDuTexte` | `droit/src/minima.rs` |
| un genre de spectacle qu'une annexe règle à part | `GenreDeLAnnexe` | `droit/src/minima.rs` |
| la clé d'un genre de spectacle d'une annexe, par laquelle la citation d'une règle de plusieurs genres dit le sien | `CleDeGenre` | `droit/src/minima.rs` |
| ce qu'une annexe fixe à tout un personnel dans plusieurs de ses genres par la même phrase | `RubriqueDeGenres` | `droit/src/minima.rs` |
| une règle que plusieurs genres d'une annexe disent par la même phrase | `RegleDeGenres` | `droit/src/minima.rs` |
| la citation d'un genre dans une règle de plusieurs genres | `CitationDUnGenre` | `droit/src/minima.rs` |
| pourcentage qu'un texte fixe seul à une rubrique | `PourcentageReleve` | `droit/src/minima.rs` |
| le taux d'une ligne dont il n'est pas une case (l'heure majorée, le kilomètre), sous la colonne que la route dit | `TauxEcrit` | `routes/src/mois.rs` |
| une case d'une autre fiche montrée sur une carte | `CaseDUneFicheSurLaCarte` | `routes/src/mois.rs` |
| une case d'une fiche montrée hors de sa fiche | `routes::redire::CaseDUneFiche` | `routes/src/redire.rs` |
| le fil d'un écran, la pièce « fil » de la charte | `routes::ecran::FilRendu` | `routes/src/ecran.rs` |
| la case des captures d'un message à l'éditeur | `routes::filet::CaseDesCaptures` | `routes/src/filet.rs` |
| où l'on était quand on a ouvert « Un problème, une idée ? » | `routes::filet::OuLOnEtait` | `routes/src/filet.rs` |
| ce que la boîte « Un problème, une idée ? » donne à ses routes | `routes::filet::ChargeDeLaBoiteRendue` | `routes/src/filet.rs` |
| ce qui part chez l'éditeur, que l'Avancé de « Un problème, une idée ? » déplie | `routes::filet::CeQuiPart` | `routes/src/filet.rs` |
| ce que rend `incident-navigateur` | `routes::filet::IncidentNote` | `routes/src/filet.rs` |
| un fichier choisi ou glissé depuis le poste, son nom et ses octets en base64 | `routes::import::FichierDuPoste` | `routes/src/import.rs` |
| l'icône d'un geste, à la place de son libellé | `routes::imprevus::IconeDuGeste` | `routes/src/imprevus.rs` |
| un geste dessiné en sa case, que changer fait partir sans boîte | `routes::imprevus::GesteEnCase` | `routes/src/imprevus.rs` |
| ce qui enregistre une case d'une fiche rendue hors de sa fiche | `EnregistrerLaCase` | `routes/src/redire.rs` |
| la case du taux qu'une majoration d'heures majore, que la route rend quand les lignes d'heures de la carte ont plusieurs taux, ou que le taux écrit n'est plus le leur | `CaseDuTauxMajore` | `routes/src/mois.rs` |
| rubrique dont les heures sont déjà comptées par la ligne de travail qui les paie | `HeuresDejaComptees` | `droit/src/catalogue.rs` |
| rubrique de la rupture d'un contrat à durée indéterminée | `RuptureDUnCdi` | `droit/src/catalogue.rs` |
| rubrique d'une prime ou d'une gratification de caractère annuel | `PrimeAnnuelle` | `droit/src/catalogue.rs` |
| pourquoi une ligne ne se paie pas sur un contrat d'usage | `HorsDUnContratDUsage` | `droit/src/catalogue.rs` |
| rubrique qui paie une répétition | `PaieUneRepetition` | `droit/src/catalogue.rs` |
| rubrique du cachet de représentation | `CachetDeRepresentation` | `droit/src/catalogue.rs` |
| ce que le travail qu'une ligne paie fait du spectacle | `TravailDuSpectacle` | `droit/src/catalogue.rs` |
| cotisation du bulletin | `IdDeCotisation` | `droit/src/forme_bareme.rs` |
| famille d'une cotisation | `FamilleDeCotisation` | `droit/src/forme_bareme.rs` |
| regroupement de la comparaison | `RegroupementDeComparaison` | `droit/src/bulletins.rs` |
| total de la paie que le bulletin imprime (brut, nets, impôt, coût employeur) | `droit::bulletins::TotalDuBulletin` | `droit/src/bulletins.rs` |
| taux AT/MP | `droit::fiche::TauxAtmp` | `droit/src/fiche.rs` |
| ce que dit la case du taux AT/MP du siège sur la fiche Employeur | `routes::atmp::DitDeLaCase` | `routes/src/atmp.rs` |
| origine du taux AT/MP comparé | `OrigineDuTauxAtmp` | `engagement/src/ecarts.rs` |
| mesure d'un écart de la comparaison | `MesureDeLEcart` | `engagement/src/ecarts.rs` |
| ce qui diffère dans un écart de la comparaison | `CeQuiDiffere` | `engagement/src/ecarts.rs` |
| écart connu d'un ancien logiciel | `EcartConnu`, `SorteDeDifference`, `Observation`, `TauxVu`, `ImprimeeATort`, `EffetSurLaPaie` ; sur une paie : `Constat`, `EcartConnuConstate` | `droit/src/ecarts_connus.rs`, `engagement/src/ecarts_connus.rs` |
| taux appliqué par un ancien logiciel | `TauxApplique` | `droit/src/contexte.rs` |
| revue des paies importées pas encore comparées | `Revue` | `import/src/ecarts.rs` |
| registre des écarts d'import tel qu'il se lit | `RegistreLu` | `import/src/ecarts.rs` |
| lecture d'un bulletin ligne par ligne | `LignesLues`, `Situation` | `engagement/src/lignes_imprimees.rs` |
| taux d'une cotisation (une ou plusieurs parts, chacune arrondie au centime, et leurs textes) | `forme_bareme::TauxDeCotisation` | `droit/src/forme_bareme/taux.rs` |
| nom d'un taux du barème livré | `forme_bareme::taux::NomDeTaux` | `droit/src/forme_bareme/taux.rs` |
| taux du barème livré, dit par son texte | `forme_bareme::taux::TauxDit` | `droit/src/forme_bareme/taux.rs` |
| taux qu'un texte ou une table écrit | `valeur_de_texte::TauxDUneCase` | `socle/src/valeur_de_texte.rs` |
| taux que le barème connaît à un jour | `TauxConnus` | `droit/src/taux_connus.rs` |
| paie importée qui ne se refait pas entière | `NonComparee`, `SorteDeNonComparaison` | `engagement/src/ecarts.rs` |
| logiciel d'un bulletin importé | `LogicielDUnBulletin` | `droit/src/bulletins.rs` |
| rémunération telle que le contrat la dit : le brut, et chaque frais entier à côté | `engagement::au_contrat::RemunerationDuContrat` | `engagement/src/au_contrat.rs` |
| ce qui change d'un contrat signé, la liste que tout avenant lit | `Changements`, `Changement`, `CeQuiChange` | `engagement/src/convenu.rs` |
| cotisation de la DSN | `CodeCotisation81` | `droit/src/code_cotisation.rs` |
| clé de totalisation | `CleDeTotalisation` | `droit/src/code_cotisation.rs` |
| assiette du calcul, et la part de la rémunération qu'elle prend (`prise_sur`, `se_prend_sur`), celle que le texte de chaque taux dit | `droit::assiette::Assiette` | `droit/src/assiette.rs` |
| barème | `droit::forme_bareme::Pile` | `droit/src/forme_bareme.rs` |
| barème d'une compagnie pour une année, par époques | `droit::contexte::EpoquesDuBareme` | `droit/src/contexte.rs` |
| variables du barème d'une compagnie pour une année | `droit::contexte::VariablesDuBareme` | `droit/src/contexte.rs` |
| valeur datée du barème livré | `droit::forme_bareme::Datee<T>` | `droit/src/forme_bareme.rs` |
| taux qu'un ancien logiciel appliquait encore ; taux du barème pris à un autre mois | `droit::ecarts_connus::AncienTaux`, `TauxDUnAutreMois` | `droit/src/ecarts_connus.rs` |
| nom d'un changement du barème, que la mise à jour annonce | `droit::forme_bareme::NomDUnChangement` | `droit/src/forme_bareme.rs` |
| début du barème livré : rien ne se calcule avant | `droit::forme_bareme::Debut` | `droit/src/forme_bareme.rs` |
| valeur qu'un texte fixe dès un jour, et la suite de ces valeurs | `ValeurDatee`, `ValeursDatees` | `droit/src/grammaire/mesures/valeurs_datees.rs` |
| SMIC horaire, plafonds d'un mois et d'un jour, tels que leurs textes les relèvent | `Relevements` | `droit/src/grammaire/mesures/valeurs_datees.rs` |
| limites d'un repas et d'une nuit dans un territoire hors de la métropole | `LimitesDUnTerritoire`, `FraisHorsMetropole` | `droit/src/grammaire/mesures/hors_metropole.rs` |
| ce que le `Contexte` d'une compagnie a lu de son dossier | `droit::contexte::LuDeLaCompagnie` | `droit/src/contexte.rs` |
| limites de l'année du forfait mobilités durables | `ForfaitMobilites` | `droit/src/grammaire/mesures/transports.rs` |
| barème kilométrique de l'administration fiscale | `BaremeKilometrique`, `LigneKilometrique`, `TarifKilometrique`, `MajorationDesElectriques` | `droit/src/grammaire/mesures/transports.rs` |
| ce que le barème dit des salariés domiciliés hors de France | `droit::forme_bareme::NonResidents` | `droit/src/forme_bareme.rs` |
| ce que le barème dit du forfait social sur les contributions de l'employeur aux garanties de prévoyance et de santé | `droit::forme_bareme::ForfaitSocial` | `droit/src/forme_bareme.rs` |
| la compagnie doit-elle le forfait social cette année | `droit::forme_bareme::ForfaitSocialDu` | `droit/src/forme_bareme.rs` |
| contribution de l'employeur sur l'indemnité d'une rupture conventionnelle ou d'une mise à la retraite, au barème | `droit::forme_bareme::ContributionDeRupture` | `droit/src/forme_bareme.rs` |
| la limite d'exonération de la prévoyance et de la santé payées par l'employeur | `droit::grammaire::mesures::LimiteDeLaPrevoyance`, `droit::plafond::CumulDeLaPrevoyance`, `engagement::annee::ALaLimite`, `engagement::annee::EcritALaLimite` | `droit/src/grammaire/mesures/plafond.rs`, `droit/src/plafond.rs`, `engagement/src/annee.rs` |
| tarif d’un mois de la retenue à la source sur les salaires d’un non-résident, et ses tranches | `droit::grammaire::mesures::RetenueDesNonResidents`, `TarifDeLaRetenue`, `TrancheDeLaRetenue`, `droit::mots::TextesDeLaRetenue`, `TextesDUnTarif` | `droit/src/grammaire/mesures/relevements.rs`, `droit/src/mots.rs` |
| prélèvement à la source sans taux transmis : sa grille selon le domicile du salarié, ses tranches, l'abattement d'un contrat court | `PrelevementSansTauxTransmis`, `GrillesDuPas`, `GrillePas`, `TranchePas`, `ZoneDuPas` | `droit/src/grammaire/mesures/prelevement.rs`, `droit/src/pas.rs` |
| plafonds de la franchise de TVA, par article et par date | `PlafondsDeLaFranchise`, `FranchiseDeTva` | `droit/src/grammaire/mesures/franchise.rs` |
| véhicule personnel d'un salarié tel que le barème kilométrique le lit | `droit::kilometrique::Vehicule` | `droit/src/kilometrique.rs` |
| kilomètres de l'année civile d'un salarié dans la compagnie, véhicule par véhicule | `droit::kilometrique::KilometresDeLAnnee` | `droit/src/kilometrique.rs` |
| case sans valeur | `droit::contexte::SansValeur` | `droit/src/contexte.rs` |
| une case du barème livré, par son chemin dans `bareme.json` ou `vocabulaire.json` tel que sa lecture le rend | `droit::contexte::CaseDuBareme` | `droit/src/contexte.rs` |
| socle lu | `droit::forme_bareme::SocleLu` | `droit/src/forme_bareme.rs` |
| versions de la norme DSN que le logiciel écrit, l'année et les règles de chacune | `droit::norme_dsn::NormesDsn`, `VersionLivree` | `droit/src/norme_dsn.rs` |
| ce que le logiciel ne livre pas pour calculer une paie | `droit::contexte::RienDeLivre` | `droit/src/contexte.rs` |
| emploi | `Metier` | `droit/src/emplois.rs` |
| emploi d'un engagement | `EmploiEngagement` | `droit/src/emplois.rs` |
| emploi écrit | `EmploiEcrit` | `droit/src/emplois.rs` |
| code d'un métier | `CodeEmploi` | `droit/src/emplois.rs` |
| code voisin d'un métier du catalogue que la nomenclature ne nomme pas | `CodeVoisin` | `droit/src/emplois.rs` |
| métier créé | `MetierCree` | `droit/src/emplois.rs` |
| métier figé | `MetierFige` | `droit/src/emplois.rs` |
| métier d'un contrat | `MetierDuContrat` | `droit/src/fiche.rs` |
| cadre ou non, tel que la création d'un métier le dit | `Encadrement` | `droit/src/emplois.rs` |
| ce que la compagnie a dit de ses métiers, lu pour une lecture | `DitsDeLaCompagnie` | `routes/src/metiers.rs` |
| famille d'un métier | `FamilleDeMetier` | `droit/src/emplois.rs` |
| sorte DSN d'une rubrique | `SorteDsnDeRubrique` | `droit/src/catalogue.rs` |
| annexe du règlement d'assurance chômage | `AnnexeChomage` | `droit/src/emplois.rs` |
| allocation journalière estimée d'un intermittent | `Estimation` | `droit/src/allocation.rs` |
| formule de l'allocation avec ses diviseurs (douze mois, ou période allongée à la réadmission) | `FormuleAppliquee` | `droit/src/allocation.rs` |
| affiliation d'un intermittent à une fin de contrat | `Affiliation` | `droit/src/allocation.rs` |
| limite mensuelle d'un mois de la fenêtre des droits | `MoisCompte` | `droit/src/cumul.rs`, `droit/src/catalogue.rs` |
| période indemnisée par la Sécurité sociale hors d'un contrat, dans le compte des droits d'un intermittent | `NatureDeLaPeriode` | `droit/src/cumul.rs`, `droit/src/catalogue.rs` |
| salaire annuel de référence | `SalaireAnnuel` | `droit/src/allocation.rs` |
| période saisie sur la page des droits | `PeriodeDite` | `routes/src/accueil/droits_des_pieces.rs` |
| l'allocation des intermittents, telle que la grammaire la lit | `Allocation` | `droit/src/allocation.rs` |
| les textes de cette allocation, livrés sans aucun nombre | `TextesDeLAllocation`, `TextesDesActivites` | `droit/src/allocation.rs` |
| allocation journalière minimale des annexes VIII et X | `AjMinimale` | `droit/src/allocation.rs` |
| formule d'une annexe | `Formule` | `droit/src/allocation.rs` |
| plafond de l'allocation | `PlafondDeLAllocation` | `droit/src/allocation.rs` |
| réadmission | `Readmission` | `droit/src/allocation.rs` |
| indemnité de congés que la caisse des Congés Spectacles verse au salarié | `IndemniteDeConges` | `droit/src/allocation.rs` |
| limite du salaire de référence | `LimiteDuSalaire` | `droit/src/allocation.rs` |
| activité reprise pendant l'indemnisation | `ActivitesReprises`, `ActiviteReprise` | `droit/src/allocation.rs` |
| année d'indemnisation d'un intermittent, estimée mois par mois, du lendemain de la fin de contrat à sa date anniversaire | `OuvertureDesDroits` | `droit/src/annee_de_chomage.rs` |
| l'année de chômage telle que l'écran de `droits-des-pieces` la dit | `AnneeDite` | `routes/src/accueil/droits_des_pieces.rs` |
| ce que coûte une paie d'un intermittent, lu sur son bulletin | `CoutDUnePaie` | `routes/src/accueil/droits_des_pieces.rs` |
| ce qu'une estimation de l'allocation garde pour se refaire à un autre salaire | `SalaireEstime` | `routes/src/accueil/droits_des_pieces.rs` |
| ce que coûte le travail à l'employeur, tel que l'écran de `droits-des-pieces` le dit sous « Avancé » | `CoutDuTravailDit`, `PointDuCout` | `routes/src/accueil/droits_des_pieces.rs` |
| ce que les textes disent de l'indemnité de maternité d'une intermittente | `Maternite` | `droit/src/maternite.rs` |
| le jour dont un seuil d'ouverture prend le SMIC | `JourDuSmic` | `droit/src/maternite.rs` |
| ce qui se saisit d'un salaire, par tranche d'une année et par personne à charge | `BaremeSaisissable` | `droit/src/trop_percu.rs` |
| les mois de salaire que mesurent les tranches d'un barème | `MoisDUnBareme` | `droit/src/trop_percu.rs` |
| indemnité de maternité d'une intermittente, estimée pour un congé | `IndemniteDeMaternite` | `droit/src/maternite.rs` |
| des indemnités journalières qu'un texte compte (« fixé à 360 ») : chacune paie un jour | `IndemnitesJournalieres` | `socle/src/valeur_de_texte.rs` |
| les jours qui divisent le gain d'une indemnité journalière, maladie ou maternité | `JoursDuGain` | `droit/src/maternite.rs` |
| ce que ses textes disent de l'indemnité de maladie d'un intermittent | `Maladie` | `droit/src/maladie.rs` |
| indemnité de maladie d'un intermittent, estimée pour un arrêt : son gain, les jours payés et ce qui les borne | `IndemniteDeMaladie`, `GainDeMaladie`, `JoursDeLArret`, `BorneDesJours` | `droit/src/maladie.rs` |
| ce qu'on vient chercher sur la page des droits : le chômage, ou l'indemnité d'un arrêt ou d'un congé | `CeQuOnCherche` | `routes/src/accueil/droits_des_pieces.rs` |
| l'arrêt ou le congé dont on cherche l'indemnité, tel que l'écran de `droits-des-pieces` le demande | `ArretDit` | `routes/src/accueil/droits_des_pieces.rs` |
| l'indemnité d'un arrêt ou d'un congé, telle que la réponse la dit | `IndemniteDite` | `routes/src/accueil/droits_des_pieces.rs` |
| ce que dit le « i » de la réponse de la page des droits : le calcul et ses textes | `ExplicationDite` | `routes/src/accueil/droits_des_pieces.rs` |
| les textes d'un calcul de la page des droits, sous lui | `TextesDuCalcul` | `routes/src/accueil/droits_des_pieces.rs` |
| les paies d'un intermittent, telles que ses deux calculs les lisent | `PaiesDUnePersonne` | `routes/src/accueil/droits_des_pieces.rs` |
| ce que le chômage range sous « Avancé » de la page des droits | `AvanceDuChomage` | `routes/src/accueil/droits_des_pieces.rs` |
| contrat prévu d'un intermittent, saisi pour un prévisionnel | `LignePrevue` | `routes/src/accueil/droits_des_pieces.rs` |
| fin d'une ligne prévue ou d'une paie dite par vous tapée sans année, telle que `droits-des-pieces` la complète | `DateCompletee` | `routes/src/accueil/droits_des_pieces.rs` |
| les annexes des paies d'un intermittent | `AnnexesDesPaies` | `routes/src/accueil/droits_des_pieces.rs` |
| ce que le calcul des droits d'un intermittent donne à l'écran de `droits-des-pieces` | `CalculDesDroits` | `routes/src/accueil/droits_des_pieces.rs` |
| clé qui range les contrats des pièces d'un intermittent | `CleDEmployeur` | `routes/src/accueil/droits_des_pieces.rs` |
| pièce d'un intermittent lue, avant son registre | `Attestee` | `routes/src/accueil/droits_des_pieces.rs` |
| ce qu'une pièce d'un intermittent apporte au guichet | `PaieDeLaPiece` | `routes/src/accueil/droits_des_pieces.rs` |
| ce qui atteste déjà l'engagement d'une pièce écartée au guichet | `DejaAtteste` | `routes/src/accueil/droits_des_pieces.rs` |
| ce que la compagnie a déclaré pour les droits de ses intermittents | `LignesDeclarees` | `engagement/src/cumul.rs` |
| paie d'un intermittent comptée depuis ses pièces ou un contrat prévu | `PaieComptee` | `routes/src/accueil/droits_des_pieces.rs` |
| clé de grille des minima | `CleDeGrille` | `droit/src/minima.rs` |
| ce que la convention relève pour un métier | `MetierDansLaConvention`, `MetierDansLAnnexe`, `RubriqueDeLAnnexe`, `MinimumDeLAnnexe`, `RegleDeLAnnexe` | `droit/src/minima.rs` |
| ce qu'une grille par niveau fixe à un niveau de la grille de fonctions | `NiveauDeLaGrille` | `droit/src/minima.rs` |
| le palier d'un minimum relevé, et ce qu'il compte | `PalierDuMinimum` | `droit/src/minima.rs` |
| les heures par semaine du contrat d'un engagement, que lit un palier qui les compte | `HeuresDuContrat` | `droit/src/minima.rs` |
| ce qu'un palier dit de ce que le salarié compte | `SelonLePalier` | `droit/src/minima.rs` |
| ce que les minimums d'une rubrique disent pour ce que le salarié compte | `LePlusBas` | `droit/src/minima.rs` |
| les heures par mois du contrat signé | `Nature::heures_par_mois_du_contrat` | `droit/src/natures.rs` |
| la seule conversion des heures par mois en heures par semaine | `heures_par_semaine` | `droit/src/natures.rs` |
| le montant d'un minimum relevé, et celui qu'il reprend d'une partie de la convention | `MontantDuMinimum`, `MontantRepris`, `MontantDeLAnnexe`, `Montants` | `droit/src/minima.rs` |
| le texte qui fixe la grille du jour : son nom, son entrée en vigueur, son extension | `TexteDeSalaires` | `droit/src/minima.rs` |
| les montants d'un niveau, un par échelon | `Echelons` | `droit/src/minima.rs` |
| une grille que des hausses datées ont portée à ses montants d'aujourd'hui | `GrilleRevalorisee`, `MontantDuJour` | `droit/src/minima.rs` |
| le tarif du barème qu'un minimum relevé reprend sans le recopier, un montant que le texte fixe « sur la base d'un minimum » et que ses accords datent à part de leurs grilles | `TarifRepris` | `droit/src/minima.rs` |
| la journée qu'un minimum relevé paie en plusieurs cachets ensemble, une rubrique par cachet | `JourneeEnCachets` | `droit/src/minima.rs` |
| un tarif que la convention fixe, par le nom de son champ du barème | `TarifDeLaConvention` | `droit/src/forme_bareme.rs` |
| l'abattement qu'un texte fixe à une catégorie de salariés sur toute la grille d'une partie | `AbattementDUneCategorie` | `droit/src/minima.rs` |
| l'artiste stagiaire de la CCNEAC, de 1re ou de 2e année | `droit::fiche::StagiaireCcneac` | `droit/src/fiche.rs` |
| l'échelon d'un emploi autre qu'artistique de la CCNEAC, de 1 à 12, que l'employeur attribue | `droit::fiche::EchelonCcneac` | `droit/src/fiche.rs` |
| ce que la fiche d'un salarié dit de ce qu'un minimum relevé attend d'elle | `FicheLue` | `droit/src/minima.rs` |
| le salarié d'une paie ou d'une carte tel qu'un minimum le lit | `SalarieLu` | `droit/src/minima.rs` |
| ce qu'un minimum lit du salarié d'une ligne | `SalarieDuMinimum` | `engagement/src/minima.rs` |
| ce que le salarié compte dans le mois, que les paliers d'un minimum relevé peuvent compter | `CompteDuMois` | `droit/src/minima.rs` |
| la carte dont une ligne se compare à un minimum, telle que le compte du mois la lit | `CarteDuCompte` | `engagement/src/minima.rs` |
| une ligne de salaire qu'une pièce déposée imprime | `LigneImprimee` | `engagement/src/minima.rs` |
| ce qu'une paie d'une pièce déposée dit du minimum de sa convention | `MinimumDUnePiece` | `engagement/src/minima.rs` |
| une ligne d'une pièce déposée comparée au minimum de sa convention, telle qu'on la dit | `MinimumDit` | `routes/src/accueil/droits_des_pieces.rs` |
| ce qu'un contrat déposé imprime, tel que le seul lecteur de contrats le lit | `ContratImprime` | `import/src/contrat_lu.rs` |
| une sorte de travail qu'un contrat imprime | `TravailImprime` | `import/src/contrat_lu.rs` |
| une ligne d'une pièce déposée comparée au minimum de sa convention | `MinimumDUneLigne` | `engagement/src/minima.rs` |
| ce qui empêche de comparer une paie d'un bulletin déposé à la grille de sa convention | `ManqueAuMinimum` | `engagement/src/minima.rs` |
| ce que la convention de la compagnie relève pour un métier pour une carte d'un mois, la partie que dit sa fiche Employeur, et la grille qui la lie ce mois-là, lue au même jour et par le même chemin que l'avertissement de minimum | `CeQueFixeAuMetier` | `engagement/src/minima.rs` |
| pour qui se lisent un minimum, un tarif de la convention et le SMIC, par le même chemin | `LuPour` | `engagement/src/minima.rs` |
| un jour de la carte dont les cachets sont ceux d'une journée que la convention paie en plusieurs cachets ensemble | `JourneeDeLaCarte` | `engagement/src/minima.rs` |
| catégorie dans la convention | `CategorieConventionnelle` | `droit/src/fiche.rs` |
| les cadres de direction d'une annexe de la convention | `droit::clauses::CadresDeDirection` | `droit/src/clauses.rs` |
| la catégorie d'un métier non cadre selon le texte de la convention de l'engagement | `droit::clauses::LectureDuNonCadre` | `droit/src/clauses.rs` |
| annexe de la convention 3090 ou 3252, celle de l'activité principale, que la fiche Employeur offre parmi les annexes de sa convention | `AnnexeConvention` | `droit/src/fiche.rs` |
| partie d'une convention, par laquelle un relevé range ce qu'elle fixe à un métier et la clé de ses grilles | `PartieDeLaConvention` | `droit/src/minima.rs` |
| texte d'une convention, tel que la base KALI de la DILA le livre et que la compagnie le garde | `officiel::texte_de_convention::TexteDeLaConvention` | `officiel/src/texte_de_convention.rs` |
| d'où vient le texte d'une convention | `officiel::texte_de_convention::SourceDuTexte` | `officiel/src/texte_de_convention.rs` |
| convention que le logiciel vise | `droit::conventions_visees::ConventionVisee` | `droit/src/conventions_visees.rs` |
| la phrase d'une règle, ses montants lus dans la grille du jour | `PhraseDeRegle` | `droit/src/minima.rs` |
| article de convention que citent nos données | `ArticleCiteParNosDonnees` | `textes/src/releve/texte_kali.rs`, `socle/src/forme.rs` |
| bloc du contenu d'un article d'une convention | `officiel::texte_de_convention::BlocDuTexte` | `officiel/src/texte_de_convention.rs` |
| où le texte d'une convention est servi et où il se pose dans la compagnie | `routes::convention::TexteServi` | `routes/src/convention.rs` |
| endroit dans le contenu d'un article d'une convention | `officiel::texte_de_convention::EndroitDansLArticle` | `officiel/src/texte_de_convention.rs` |
| statut | `droit::fiche::Statut` | `droit/src/fiche.rs` |
| répartition de la retraite en tranche 1 : la part du salarié, par convention et par colonne (permanent, technicien, artiste) | `RepartitionDeLaRetraite`, `ColonneDeRepartition` | `droit/src/grammaire/mesures/repartition_de_la_retraite.rs` |
| jour où Audiens est payé | `PaiementAAudiens` | `droit/src/grammaire/mesures/paiement_a_audiens.rs` |
| majoration des congés (caisse de congés) : ses taux | `MajorationsDesConges` | `droit/src/grammaire/mesures/conges.rs` |
| majoration des congés qu'une paie porte | `CongesMajores` | `droit/src/forme_bareme.rs` |
| ce qui remplit le taux d'une ligne | `RempliPar` | `droit/src/forme_bareme.rs` |
| cotisations d'un niveau de santé (3090) | `TarifsDeSante` | `droit/src/grammaire/mesures/sante_des_permanents.rs` |
| plafond de la base Congés Spectacles d'une convention | `PlafondCongesSpectacles` | `droit/src/clauses.rs` |
| métier que l'avenant n° 3 fait entrer sur une liste de l'annexe 8, en sortir, ou y appelle autrement | `SurLaListe`, `AvenantAuxListes` | `droit/src/emplois.rs` |
| chômage du CDD d'usage hors des annexes | `ChomageHorsDesAnnexes` | `droit/src/forme_bareme.rs` |
| catégorie du barème | `CategorieDuBareme` | `droit/src/forme_bareme.rs` |
| section d'un statut dans une nature du barème | `CoucheStatutDeLaNature` | `droit/src/forme_bareme.rs` |
| population d'une paie au bordereau | `declarations::dsn::PopulationDuBordereau` | `declarations/src/dsn.rs` |
| rôle d'un contrat d'organisme | `RoleDuContrat` | `droit/src/organismes.rs` |
| adhésion d'une cotisation | `AdhesionDeLaCotisation` | `droit/src/organismes.rs` |
| compagnie du bloc d'un contrat en DSN | `CompagnieDuContrat` | `declarations/src/dsn.rs` |
| barème que lit le bloc d'un contrat en DSN | `BaremeDuContrat` | `declarations/src/dsn.rs` |
| barème que la déclaration donne au bloc d'un contrat | `BaremeDeLaDeclaration` | `declarations/src/dsn.rs` |
| contribution de branche | `ContributionDeBranche` | `droit/src/forme_bareme.rs` |
| ce que le barème porte d'une convention, et ce qu'il en fond dans le corps | `Convention`, `CoucheConvention` | `droit/src/forme_bareme.rs` |
| jour à partir duquel le logiciel a relevé une convention | `ReleveeDepuis` | `droit/src/forme_bareme.rs` |
| contribution qu'une convention met au bulletin, et son taux selon la représentation du personnel | `Contribution`, `ParRepresentation`, `TauxParPopulation` | `droit/src/forme_bareme.rs` |
| tarifs qu'une convention fixe (repas, nuitée, primes), chacun daté et sourcé | `Tarifs`, `TarifDit` | `droit/src/forme_bareme.rs` |
| contribution d'une convention que la DSN déclare | `ContributionDsn` | `droit/src/forme_bareme.rs` |
| champ d'une convention selon le secteur de la compagnie | `Secteurs`, `ChampDuSecteur` | `droit/src/forme_bareme.rs` |
| ce qu'une convention fait payer hors du bulletin | `HorsBulletin`, `Paritarisme`, `DialogueSocial` | `droit/src/forme_bareme.rs` |
| contribution conventionnelle de formation des permanents, par effectif | `FormationDesPermanents`, `TauxDeFormation` | `droit/src/grammaire/mesures/formation_des_permanents.rs` |
| champ de la formation (audiovisuel, espaces de loisirs) | `ChampDeLaFormation` | `droit/src/forme_bareme.rs` |
| niveau de garantie santé | `NiveauDeGarantie` | `droit/src/forme_bareme.rs` |
| organisation patronale | `OrganisationPatronale` | `droit/src/forme_bareme.rs` |
| catégorie de la DFS | `CategorieDfs` | `droit/src/forme_bareme.rs` |
| la DFS lue dans ses textes : les professions d'un même taux et ses deux limites | `DeductionDesProfessions`, `CategorieDeLaDeduction` | `droit/src/grammaire/mesures/deduction_forfaitaire.rs` |
| la retenue à la source d'un artiste non-résident | `RetenueDesArtistes` | `droit/src/grammaire/mesures/relevements.rs` |
| ce qui date un texte : sa vigueur, le jour d'une loi, une année | `DateDUnTexte` | `droit/src/grammaire.rs` |
| DFS d'un salarié | `DfsDuSalarie` | `calcul/src/deduction.rs` |
| cases qui disent si la DFS vaut pour un salarié | `CasesDeLaDfs` | `engagement/src/calcul.rs` |
| déduction forfaitaire spécifique d'une paie | `DeductionForfaitaire` | `calcul/src/deduction.rs` |
| option de l'employeur pour la DFS | `droit::fiche::OptionDfs` | `droit/src/fiche.rs` |
| premier mois de l'année des heures supplémentaires | `droit::fiche::DebutAnneeHeuresSupplementaires` | `droit/src/fiche.rs` |
| commune d'un code postal dans la base officielle de La Poste | `droit::communes::CommuneDeLaPoste` | `droit/src/communes.rs` |
| nom daté d'une commune | `droit::communes_de_naissance::CoupleDeCommune` | `droit/src/communes_de_naissance.rs` |
| les taux du versement mobilité d'une commune un jour donné | `droit::mobilite::TauxDeLaCommune` | `droit/src/mobilite.rs` |
| la clé du versement mobilité, que donne l'effectif | `droit::contexte::DoitLeVersementMobilite` | `droit/src/contexte.rs` |
| sorte d'un versement mobilité | `droit::bareme::SorteDeMobilite` | `droit/src/bareme.rs` |
| un versement mobilité qu'une paie doit | `droit::bareme::VersementDeMobilite` | `droit/src/bareme.rs` |
| ce que le barème porte au-delà d'un seuil d'effectif | `droit::forme_bareme::AuDelaDuSeuil` | `droit/src/forme_bareme.rs` |
| jour du versement des salaires que la compagnie choisit | `droit::versement::Versement` | `droit/src/versement.rs` |
| ce choix tel que la fiche l'écrit, avec ses cases | `droit::fiche::ChoixDuVersement` | `droit/src/fiche.rs` |
| numéro d'un jour du mois | `droit::versement::Quantieme` | `droit/src/versement.rs` |
| taux de PAS reçu | `droit::pas::TauxRecu` | `droit/src/pas.rs` |
| prélèvement d'un versement | `droit::pas::Versement` | `droit/src/pas.rs` |
| ce que les paies d'un mois d'un salarié domicilié hors de France apportent à sa retenue | `droit::pas::BaseDeLaRetenue` | `droit/src/pas.rs` |
| taux de PAS que la dernière DSN déposée d'un salarié dit | `compagnie::taux_pas::TauxDUneDsn` | `compagnie/src/taux_pas.rs` |
| réduction générale d'une paie | `droit::reduction::ReductionGenerale` | `droit/src/reduction.rs` |
| réduction générale que les textes disent, à compter d'un jour | `ReductionDeLaLoi` | `droit/src/grammaire/reduction_generale.rs` |
| textes de la réduction générale à compter d'un jour, ceux qui changent | `RedactionDeLaReduction` | `droit/src/mots.rs` |
| qui recouvre l'assurance chômage : l'Urssaf, ou France Travail par exception | `RecouvrementDuChomage` | `droit/src/grammaire/reduction_generale.rs` |
| réduction générale au jour du barème, et sur quoi elle s'impute | `ReductionDuBareme` | `droit/src/forme_bareme/reduction.rs` |
| formule écrite dans un texte : ses valeurs, ses signes, ses parenthèses | `FormuleEcrite`, `NomDeValeur`, `ValeurDeFormule`, `Signe` | `droit/src/grammaire/formule_ecrite.rs` |
| assiette du FNAL de l'employeur | `AssietteDuFnal` | `droit/src/forme_bareme/reduction.rs` |
| seuil de SMIC d'un taux réduit | `SeuilDeSmic` | `droit/src/forme_bareme/reduction.rs` |
| identifiant d'une affiliation | `IdentifiantDAffiliation` | `droit/src/code_cotisation.rs` |
| place d'une affiliation dans le versement d'un individu | `PlaceDAffiliation` | `declarations/src/dsn.rs` |
| ayants droit d'une affiliation | `AyantsDroit` | `droit/src/bareme.rs` |
| ordre de paiement | `OrdreDePaiement` | `declarations/src/dsn.rs` |
| versement déclaré | `VersementDeclare` | `declarations/src/versement_declare.rs` |
| trace d'une DSN écrite | `declarations::dsn_ecrite::TraceDeLaDsn` | `declarations/src/dsn_ecrite.rs` |
| rang d'un fichier déposable d'un mois | `RangDeDepot` | `routes/src/etapes.rs` |
| numéro d'un versement d'un individu dans une DSN | `NumeroDeVersement` | `declarations/src/dsn.rs` |
| rang d'un contrat sous l'individu dans une DSN | `RangDuContrat` | `declarations/src/dsn.rs` |
| établissement | son `Nic` | `droit/src/fiche.rs` |
| effectifs par année | `droit::contexte::EffectifsParAnnee` | `droit/src/contexte.rs` |
| contrat dans l'effectif | `droit::effectif::ContratDansLEffectif`, `droit::effectif::TempsDansLEffectif` | `droit/src/effectif.rs` |
| provenance d'un effectif | `droit::contexte::ProvenanceDeLEffectif` | `droit/src/contexte.rs` |
| taxe sur les salaires, et ses parts | `droit::grammaire::taxe_sur_les_salaires::TaxeSurLesSalaires`, `TauxMajores`, `TauxMajore` | `droit/src/grammaire/taxe_sur_les_salaires.rs` |
| la part des salaires que la taxe frappe, selon les recettes hors TVA | `droit::regles::PartTaxeeDesSalaires` | `droit/src/regles.rs` |
| la première tranche de l'impôt, dont un montant se relève | `droit::grammaire::mesures::relevements::PremiereTranche` | `droit/src/grammaire/mesures/relevements.rs` |
| ce qu'un texte remplace ou retire dans un autre, et à compter de quand | `droit::grammaire::remplacements::Remplacement`, `Retrait`, `ModificationDUnTexte`, `Modifies`, `Rediges` | `droit/src/grammaire/remplacements.rs` |
| valeurs de la réduction générale (T, Tmin et Tdelta) | `droit::grammaire::reduction_generale::ValeursDeLaReduction` | `droit/src/grammaire/reduction_generale.rs` |
| année d'apprentissage | `droit::contrat_d_apprentissage::AnneeDApprentissage` | `droit/src/contrat_d_apprentissage.rs` |
| niveau du diplôme préparé (S21.G00.30.025) | `droit::contrat_d_apprentissage::DiplomePrepare` | `droit/src/contrat_d_apprentissage.rs` |
| formation d'un apprenti (année, diplôme préparé, minimum majoré ou non) | `droit::contrat_d_apprentissage::Formation` | `droit/src/contrat_d_apprentissage.rs` |
| part majorée du salaire minimum d'un apprenti, et son plafond | `droit::contrat_d_apprentissage::PartMajoree` | `droit/src/contrat_d_apprentissage.rs` |
| exonération d'un apprenti sur une paie | `droit::contrat_d_apprentissage::Exoneration` | `droit/src/contrat_d_apprentissage.rs` |
| salaire minimum d'un salarié en alternance | `droit::alternance::Minimum` | `droit/src/alternance.rs` |
| alternance que dit une carte (contrat, fin de sa période dans un CDI) | `droit::alternance::Alternance` | `droit/src/alternance.rs` |
| ce que la loi dit de l'apprentissage : exonération, salaire minimum, majoration | `droit::grammaire::mesures::ApprentissageDeLaLoi` | `droit/src/grammaire/mesures/alternance.rs` |
| minimum d'un apprenti : à un âge et dans une année, avant le premier âge, à partir du dernier | `droit::grammaire::mesures::MinimumDUnApprenti`, `droit::grammaire::mesures::MinimumDesPlusJeunes`, `droit::grammaire::mesures::MinimumDesPlusAges` | `droit/src/grammaire/mesures/alternance.rs` |
| part du SMIC qu'un salaire atteint au moins, et si elle vaut aussi du minimum de la convention | `droit::grammaire::mesures::PartDuMinimum` | `droit/src/grammaire/mesures/alternance.rs` |
| ce que la loi dit du salaire minimum en contrat de professionnalisation | `droit::grammaire::mesures::ProfessionnalisationDeLaLoi`, `droit::grammaire::mesures::PartSelonLeDiplome` | `droit/src/grammaire/mesures/alternance.rs` |
| ce que la loi dit d'un stage : franchise, gratification, durée, présence | `droit::grammaire::mesures::StageDeLaLoi` | `droit/src/grammaire/mesures/alternance.rs` |
| ce que l'Agence du service civique dit de la prestation d'un volontaire | `droit::grammaire::mesures::ServiceCiviqueDeLAgence` | `droit/src/grammaire/mesures/alternance.rs` |
| formulaire qui atteste un emploi (AEM, AER, feuillet du GUSO) | `import::aem_lu::Formulaire` | `import/src/aem_lu.rs` |
| volontaire en service civique : son nom, ses dates, son IBAN | `droit::fiche::ServiceCivique` | `droit/src/fiche.rs` |
| ce que la compagnie lui verse pour un mois | `droit::service_civique::PrestationDuMois` | `droit/src/service_civique.rs` |
| ce que dit l'attestation d'un stage : ses heures, sa gratification | `engagement::stage::TotalDuStage` | `engagement/src/stage.rs` |
| contrat d'alternance : apprentissage ou professionnalisation | `droit::alternance::ContratDAlternance` | `droit/src/alternance.rs` |
| mois où un employeur d'apprenti est exonéré de la taxe d'apprentissage | `engagement::taxe_apprentissage::MoisExoneresDeTaxe` | `engagement/src/taxe_apprentissage.rs` |
| taxe d'apprentissage d'un mois : exonérée, due, pas établie (et pourquoi) | `engagement::taxe_apprentissage::TaxeDuMois` | `engagement/src/taxe_apprentissage.rs` |
| taux unique de la taxe d'apprentissage en Alsace-Moselle | `ApprentissageEnAlsaceMoselle` | `droit/src/grammaire/mesures/parts.rs` |
| heures que vaut au plus un jour payé au cachet, pour le SMIC des réductions | `JourSansHoraire` | `droit/src/grammaire/mesures/parts.rs` |
| part de la santé que l'employeur paie au moins | `PartDeLaSante` | `droit/src/grammaire/mesures/parts.rs` |
| ce que l'employeur verse au moins pour la prévoyance d'un cadre | `PrevoyanceDesCadres` | `droit/src/grammaire/mesures/parts.rs` |
| régularisation du plafond | `droit::forme_bareme::RegularisationDuPlafond` | `droit/src/forme_bareme.rs` |
| plafond de la sécurité sociale d'une année et d'une heure, tiré de celui d'un mois | `droit::grammaire::mesures::AutresPlafonds` | `droit/src/grammaire/mesures/plafond.rs` |
| jours sans rémunération d'une paie, ou réduits par l'activité partielle | `droit::plafond::JoursSansRemuneration` | `droit/src/plafond.rs` |
| assiettes plafonnées d'une paie | `droit::plafond::AssiettesPlafonnees`, `droit::plafond::Regularisees` | `droit/src/plafond.rs` |
| bascule de la contribution d'équilibre technique | `droit::plafond::BasculeDeLaCet`, `engagement::calcul::AnneeDeLaPeriode` | `droit/src/plafond.rs`, `engagement/src/calcul.rs` |
| ce qui précède une paie dans l'année | `droit::plafond::AnneeAnterieure`, `droit::plafond::CumulDeLAssiette`, `droit::plafond::RemunerationsRegularisees`, `droit::plafond::PorteesParLaPaie`, `droit::plafond::Plafonnement` | `droit/src/plafond.rs` |
| taxe sur les salaires d'une compagnie presque toute à la TVA : le tableau qui réduit la part des salaires taxée | `droit::regles::RapportReduit`, `TableauDuRapport` | `droit/src/regles.rs` |
| assujettissement à la taxe sur les salaires | `droit::fiche::AssujettissementALaTaxe` | `droit/src/fiche.rs` |
| jugement d'un contrat pour la contribution CPF-CDD | `droit::cpf_cdd::Jugement` | `droit/src/cpf_cdd.rs` |
| où se dit le motif d'un CDD qui manque, tel que le refus de la CPF-CDD le nomme | `droit::cpf_cdd::OuSeDitLeMotif` | `droit/src/cpf_cdd.rs` |
| genre d'un imprévu | `engagement::imprevus::GenreDImprevu` | `engagement/src/imprevus.rs` |
| maintien de salaire | `droit::maintien::MaintienDeSalaire` | `droit/src/maintien.rs`, `droit/src/clauses.rs`, `engagement/src/ligne.rs` |
| la langue du compilateur : les mots, et les liens qui les relient | `compilateur::langue::Langue`, `Mot`, `Lien` | `sources/compilateur/src/langue.rs` |
| ce que rend un lien, et la place qu'il laisse à un mot | `compilateur::langue::Modele`, `Place` | `sources/compilateur/src/langue.rs` |
| une formule ou une règle, telle que la phrase la dit ; ses opérations de base | `compilateur::arbre::Arbre`, `Operation` | `sources/compilateur/src/arbre.rs` |
| ce qu'est une pièce de formule : valeur et son unité, chose, fait, règle | `compilateur::arbre::Sorte`, `Unite` | `sources/compilateur/src/arbre.rs` |
| ce qu'une phrase a donné ; pourquoi elle est refusée | `compilateur::lecture::Lecture`, `Refus` | `sources/compilateur/src/lecture.rs` |
| un mot de la phrase, à sa place | `compilateur::mots::Morceau` | `sources/compilateur/src/mots.rs` |
| un tableau d'un texte, ses cases, et ce que chacune a donné | `compilateur::tableau::Tableau`, `Case`, `CaseLue` | `sources/compilateur/src/tableau.rs` |
| ce qu'une règle répond : une valeur ou un fait | `compilateur::calcul::Reponse` | `sources/compilateur/src/calcul.rs` |
| la redite : une formule redite en français, sans regarder sa phrase | `Langue::redite` | `sources/compilateur/src/redite.rs` |
| la fraction qu'une formule écrit (« 3/4 ») | `FractionEcrite` | `sources/socle/src/grandeurs/formule.rs` |
| une formule, la même en français typé et en Rust ; ses dates, ses pas, ses valeurs, ses conditions, ce qu'elle rend | `equivalence::Formule`, `Validite`, `Pas`, `Valeur`, `Condition`, `Comparaison`, `Resultat` | `sources/equivalence/src/formule.rs` |
| le nom en français de chaque type du logiciel, et ce qu'il désigne | `equivalence::Mots`, `Sorte` | `sources/equivalence/src/mots.rs` |
| ce qu'une formule rend, et ce qu'on peut en faire : calculée, réglée avant le calcul suivant, réglée | `Rendue`, `Calculee`, `AvantLeCalculSuivant`, `Reglee` | `sources/socle/src/grandeurs/formule.rs` |
| un montant qu'un texte écrit en chiffres ; ce qui peut entrer dans un autre calcul | `Ecrite`, `PretePourLaSuite` | `sources/socle/src/grandeurs/formule.rs` |
| un montant qu'un texte doit encore régler | `Calcule` | `sources/socle/src/grandeurs/formule.rs` |
| un texte dont la date a été regardée, qui peut rendre une somme | `TexteApplique` | `sources/socle/src/grandeurs/formule.rs` |
| une règle qui n'est plus à jour et s'applique encore ; le compte d'une somme due, ses étapes, ce qui l'arrête | `Perimee`, `Compte`, `Etape`, `Arret` | `sources/socle/src/grandeurs/formule.rs` |
| les règles écrites en français typé, dans leur Rust : ce qui reste dû de la taxe sur les salaires d'une année | `droit::regles_typees`, `TaxeBrute`, `RapportDAssujettissement`, `MontantAnnuelDeLaTaxe`, `TaxeSurLesSalairesDue`, `TaxeSurLesSalairesExigible` | `droit/src/regles_typees.rs`, `equivalence/regles/` |
| ce que les textes rangent sous un seul nom (un montant net de l'impôt dû) ; une somme qu'aucun texte ne règle | `EstUn`, `LUnDe`, `PasseTelleQuelle` | `sources/socle/src/grandeurs/formule.rs` |
| ce qu'un nom de phrase désigne dans la paie, et une façon de le dire | `compilateur::notions::Designation`, `Facon` | `sources/compilateur/src/notions.rs` |
| une règle branchée : ce qu'un endroit de la paie lui donne, ce qu'elle rend | `compilateur::branche::Branchee`, `Donne` | `sources/compilateur/src/branche.rs` |

## Ce qui n'a pas un type à soi

**Les codes de la norme** : une liste fermée par rubrique (`droit::natures::ListeDeLaNorme`) : `NatureDeContrat`,
`MotifDeRecours`, `MotifDeRupture`, `ModaliteDuTempsDeTravail`, `BaseAssujettie`, `CotisationDEtablissement`,
`NatureDeLaDeclaration`, `TypeDeLaDeclaration`, `CodeCotisation81`… ; les choix d'une fiche (`StatutConventionnel`, `Civilite`, `Sexe`…)
aussi. Le CTP Urssaf (S21.G00.23.001) se lit dans la table datée de l'Urssaf, pas dans la norme : `CodeCtp`
(`droit/src/organismes.rs`), que portent une ligne de la table des CTP, une ligne du bordereau, les CTP de la réduction
générale et du régime local ; son format dans la table (A, B, C, D, E, F, K, R, V, Y, Z : guide Urssaf de la
régularisation, § 1.3), `FormatDeCtp` (même fichier), lu à la porte de la table, dit comment une ligne se valorise. La
fin du contrat : le type de préavis (S21.G00.63.001), `TypeDePreavis`, la transaction
en cours (62.008), `TransactionEnCours`, le mois de rattachement d'un FCTU (50.020), `RattachementDuVersement`
(`droit/src/preavis.rs`, `fctu-base.json` en dit les propriétés) ; le type d'une prime ou d'une indemnité
(52.001), `TypeDePrime` (`droit/src/type_de_prime.rs`), que portent la rubrique (`dsn_bloc52`), ses lignes de paie et
`permanents-base.json`. L'arrêt (bloc 60) : son motif (60.001), `MotifDArret`, le motif de la reprise (60.011),
`MotifDeReprise`, la subrogation (60.004), `SubrogationDeLArret` (`droit/src/arrets.rs`, `arrets-base.json` en dit
les propriétés ; la case « subrogation » d'un permanent, `fiche::Subrogation`, et la subrogation qu'une convention donne, `clauses::Subrogation` (une pièce du maintien de salaire), sont deux autres notions). Le motif d'une
suspension (65.001), `MotifDeSuspension` (`droit/src/permanents.rs`, ses propriétés : `ProprietesDeSuspension`, `droit/src/grammaire/mesures/suspensions.rs`). Le
contrat et son activité (`droit/src/natures.rs`, `contrats-base.json` dit celles de chaque nature) : l'unité de la
quotité (40.011), `UniteDeQuotite` ; la modalité de déclaration de la fin (62.017, le circuit dérogatoire),
`ModaliteDeDeclarationDeFin` ; le type d'une activité (53.001), `TypeDActivite`, et son unité de mesure (53.003),
`UniteDeMesure`, que portent aussi les activités d'une DSN lue. Le type d'un composant de base assujettie (79.001),
`TypeDeComposant` (`droit/src/base_assujettie.rs`) ; un composant que le barème déclare, son type et le texte qui le
dit, `Composant79` (`droit/src/forme_bareme.rs`), que portent chaque ligne d'une cotisation de base
31 (`Rubrique::composant_79` : la santé, la prévoyance, les contributions de branche), une cotisation de base 31 à son
taux (`CotisationDsn::composant_79`) et la tranche 2 d'un régime de prévoyance (`Regime::composant_de_la_tranche_2`,
`droit/src/bareme/prevoyance.rs`). Le qualifiant
d'assiette d'une ligne du bordereau (23.002), `QualifiantDAssiette` (`droit/src/organismes.rs`), que portent un CTP de
`organismes-base.json`, la réduction du barème et la ligne du bordereau. Le type d'un bénéficiaire externe de l'OETH
(13.002), `TypeDeBoethExterne` (`droit/src/cotisation_etablissement.rs`). L'envoi d'essai ou réel (S10.G00.00.005) est le
mode d'un envoi (`socle::mode::Mode`), dont `droit/src/nature_declaration.rs` déclare la liste de la norme ; la nature de
l'événement déclencheur d'un amorçage (S20.G00.05.011), `NatureDEvenementDeclencheur` (même fichier). Le code d'une taxe du bloc 44 (44.001), `CodeTaxe` (`droit/src/apprentissage.rs`) ;
son motif de non-assujettissement (44.004, table MNATA) est le choix de la fiche `MotifNonAssujettissement`. Le type
de rémunération (51.011), `TypeDeRemuneration` (`droit/src/natures.rs`), la liste entière : ceux que nos natures
déclarent à chaque paie, fermés aux quatre que le moteur calcule (`RemunerationDeChaquePaie`, même fichier, lu de
`contrats-base.json` : 001, 002, 003, 010 ; un autre code ne se lit pas), les heures en plus (017) et l'absence (028, 029)
que `dsn::remunerations` écrit, celui que le `dsn_type` d'une rubrique nomme ; une DSN lue d'un code hors de la
liste laisse la case vide. La période d'affectation d'un composant de versement
(55.004, « AAAAPNN »), `PeriodeDAffectation` (`declarations/src/dsn.rs`) : le trimestre, le semestre ou l'année que le
moteur écrit. La nature du contrat déclarée (40.007), `NatureDuContratDsn`, et le dispositif de politique publique
(40.008), `DispositifDePolitiquePublique` (`droit/src/natures.rs`), que `contrats-base.json` dit par nature
(`Nature::nature_dsn`, `Nature::dispositif`) et dont le calcul lit le CDD de droit privé et le « non concerné »
(CPF-CDD, majoration du chômage). Le code d'option de prévoyance (70.004) reste du texte : « les valeurs de code sont
fournies par l'organisme de prévoyance » (`X [1,30]`).

- **durée mesurée** : ce qu'a pris un passage de l'ouverture, la séance du coffre, l'âge d'un doublon, l'âge de la
  dernière ouverture, le délai et l'âge d'un verrou ; ses écritures : `socle::temps::ecrit` ; un temps écoulé, de la
  montre ou entre deux instants (`Moment::depuis`, `plus_duree`, `moins_duree`) ; ni une durée de droit (des jours de
  calendrier), ni des heures de travail. Des jours de 24 heures (ceux de retours qu’on demande au relevé) en sont
  une, un délai d'attente du réseau aussi, le temps entre deux passages de la
  veille, et le délai d'un verrou et son âge (`disque::verrou` : un verrou d'un fichier daté du futur, d'une horloge
  reculée, dit son avance). Ses écritures sont toutes dans `socle::temps::ecrit` : dans un fichier, en secondes au
  dixième, en millisecondes, en minutes ou en jours entiers, dites par l'attribut serde du champ ; dans une phrase, en
  secondes au dixième ou entières, en millisecondes, en minutes entières ou commencées, à la seconde (« 1 h 12 min 5 s
  ») ou en heures (`heures_dites`, « 12 h »).
- **nombre écrit** : ce qu'une personne a tapé, converti en sa grandeur par `socle::grandeurs::lu::tapee`, la seule
  conversion : à la porte d'une route, une grandeur de sa charge se lit tapée, `socle::forme::lire_saisie` ; un nombre
  entier, une année, des jours de droit, un compte, par la même lecture, `lu::entier` (interne au socle), qu'il soit
  tapé ou en nombre JSON ; le numéro d'un jour, en `Jour` dans le mois de sa charge,
  `socle::forme::Objet::jour_du_mois` ; l'échelon d'une fiche par la même lecture, en rang dans sa grille
  (`socle::grandeurs::RangDansUneGrille`) ; un poids en Ko, `Octets::ko` ; un refus nomme la case dans la phrase de la
  route, `socle::echec::CaseRefusee`
- **licence** : la norme ne lui donne qu'une longueur ; la licence d'entrepreneur de spectacles (S21.G00.40.049) reste
  du texte : la norme ne lui donne qu'une longueur (`X [1,100]`), aucun texte déposé ne dit sa forme.
- **codes d'un compte rendu** : ce que les comptes rendus NEOReS et des organismes complémentaires disent par un code,
  et dont l'Historique fait ses phrases. Chacun par `codes_fermes!` sur son texte, avec son libellé. NEOReS (cahiers
  techniques 2026.1.2 et 2027.1.0) : le déclencheur `DeclencheurNeores` (RO.B001.R001), le type de retour
  `TypeDeRetourNeores` (RO.B002.R004 : 02 annule et remplace), le type d'action `TypeDActionNeores` (RO.B004.R003), le
  résultat du contrôle `ResultatDuControleNeores` (RO.B004.R006, RO.B007.R009), le caractère substituable
  `SubstituableNeores` (RO.B004.R016, RO.B005.R005). CRM OC (schéma V1.1.4) : `TypeDeCrmOc` (`TypCRM`),
  `RetourGlobalOc` (`CodeRetourDecla`), `CriticiteOc` (`CriticiteRetour`).
- **contrat** : ce que l'engagement fait signer ; le contrat, l'avenant, le certificat et l'AER lisent la `Paie` et
  son engagement ; l'ancien texte d'un avenant, la paie que la version partie a écrite, `etats::paie_ecrite_relue` ;
  ce n'est pas une donnée, c'est le document qu'on fabrique depuis l'engagement validé, comme le bulletin depuis la
  paie. Ce que seule la saisie dit du contrat écrit : `engagement::ContratEcrit` ; ses formes : la paie écrite,
  `FormeDEngagement`, et le contrat parti, `envois::ligne::ContratParti`. Ce qu'une pièce ou un organisme dit d'un
  contrat est une autre notion : « contrat déclaré ou attesté », qui suit ; ce que l'engagement fait signer et déclare
  : son numéro et ses termes. `ContratEcrit`, `ContratParti`, `ContratLu`, `ContratAtteste`, `ContratDeclare`… sont
  des lectures, à ranger par origine.
- **contrat déclaré ou attesté** : ce qu'une pièce ou un organisme en dit ; une forme par pièce, à sa porte : le bloc
  40 d'une DSN lue, `declarations::dsn_lue::ContratDeclare`, et ce que la dernière DSN reprise en déclare pour un
  contrat de permanent dont la nature est à dire, son `ContratDeclare` avec la nature et le salaire d'un mois entier,
  `routes::importation::nature::DeclareParLaDsn`, celui qu'une DSN partie a écrit, `changements_contrat::Declare`, ce
  qu'une AEM, un bulletin ou un certificat atteste, `engagement::importe::ContratAtteste`, avec ses bornes dans la
  ligne de l'import, `ContratLu`, `ContratRelu`, l'enregistrement AEM, `import::dsn_aem::ContratAtteste`, la colonne
  d'une AER, `aer::Ligne` ; le registre de l'import le lit dans sa ligne, `import::attestes::Atteste`, et le
  calendrier des mois passés dans la sienne, `routes::mois::Atteste`. Le contrat d'un permanent s'atteste mois par
  mois, aux dates du mois dans le contrat, par un seul découpage, `Importe::mois_par_mois`
- **liste longue d'un écran** : le journal, les messages à l'éditeur) : ses plus récents,
  `MONTRES_D_ABORD`, puis le rang « Voir les autres » qui se déplie sur le reste, lu quand on l'ouvre
  (`EcranRendu::suite`, ou un rang du bloc des mois
- **clé gardée d'une carte ou d'une ligne** : écrite et relue telle quelle, sans case : le taux du cachet d'une carte,
  le cadre qu'une carte disait de son métier, le lieu d'une ligne de frais ; la marque `#[garde]` de `saisie::carte!`,
  et `ligne::FormeSaisie::gardees`
- **clé portée d'une carte** : posée par la vue d'un engagement écrit pour le moteur, portée par son brouillon, ni
  case, ni écrite, ni lue, ni rendue : la ligne du métier créé que la carte choisit, `Carte::metier_cree`, qui s'écrit
  dans `Saisie::metiers_crees` ; la place de l'engagement écrit qu'elle montre, `Carte::place`, qui ne s'écrit jamais
  ; les rappels de salaire saisis sur un mois d'après qui corrigent le sien, `Carte::rappels_recus` ; la marque
  `#[portee]` de `saisie::carte!`, qui la fait sauter par `serde`
- **les heures par mois du contrat signé** : S21.G00.40.013), la seule lecture de la case « Heures par mois » : la
  DSN, les congés et le palier d'un minimum ; vide ou nulle, elle se demande
- **la seule conversion des heures par mois en heures par semaine** : × 12 / 52, au centième ; L3242-1 pose ce rapport
  pour la durée légale, et c'est une INFÉRENCE qu'il vaille pour toute durée
- **délai en heures** : des heures qui courent d'une heure du jour sur le calendrier des jours ouvrables (dimanches et
  fériés non compris : CSS R. 441-3, quarante-huit heures) ; ni une quantité d'heures de travail, ni une durée
  mesurée. Lu en nombre à sa porte, il ne devient un instant que par `DelaiEnHeures::heures_apres`.
- **nom déclaré, prénom déclaré** : les cases nom et prénom de la fiche d'un salarié, 32 caractères au plus (la DPAE
  en écrit 32, la DSN 80) ; un texte vide n'en est pas un.
- **numéro d'un avenant** : 1 pour le premier avenant d'un contrat, puis le suivant du dernier signé
  (`routes::contrats::prochain_avenant`, le seul qui le donne) ; écrit en nombre ; il ne se dit que dans une phrase ou
  un nom de fichier. Que portent le contrat parti et son retour au journal des envois, l'avenant parti, le départ d'un
  engagement.
- **fichiers d'un dossier du Drive** : ce que `Drive::lister` rend, par nom, homonymes compris ; deux fichiers du même
  nom ne se départagent pas (`FichiersDuDossier::le_seul` les refuse en les nommant : la sauvegarde reporte le
  fichier, la restauration le dit en incident).
- **corbeille du Drive** : mettre un dossier à la corbeille de Google, à part du client (`Corbeille`) : un `Client`
  (la sauvegarde, la restauration, la vue) n'a pas de quoi effacer ; une corbeille se fait d'une autorisation que seul
  `routes::coffre` lit, et il ne la fait qu'après le mot de passe du logiciel, pour le geste qui supprime un dossier
  (`routes::drive`).
- **reprise en cours** : la marque qu'une reprise du Drive à l'accueil pose d'abord dans le dossier neuf qu'elle
  remplit (`config/reprise-en-cours.json`, propre au poste) : de quel dossier du Drive il revient. Tant qu'elle est
  là, ce dossier n'est pas une compagnie du poste (ni tuile, ni ouvert, et aucune route ne s'y sert :
  `routes::service::contexte`) ; les reprises commencées se cherchent par elle (`installation::reprises_commencees`),
  et chacune se voit à l'accueil, que son dossier du Drive se voie ou non, avec le geste qui l'abandonne (son dossier
  sur ce poste s'efface ; le Drive ne change pas). Une reprise coupée (la connexion, un fichier à retenter) se
  continue dans ce dossier, et dans aucun autre ; allée au bout (`Restauration::complete`, la fiche Employeur revenue
  et lisible), elle s'efface. Commencée dans `fictives/`, elle reste une fictive ; dans `compagnies/`, une compagnie
  réelle.
- **provenance du coffre** : un coffre qu'une restauration laisse est descendu du Drive (par elle, ou dans le dossier
  d'une reprise), ou il était là. Seul le premier, s'il ne s'ouvre pas ici, se met de côté
  (`config/coffre-de-l-ancien-poste.bin`, propre au poste : il ne monte pas au Drive) ; un coffre qui était là n'est
  jamais déplacé.
- **après un geste** : ce que la page fait de la réponse d'un geste, que la route dit (`page_ensuite`) : poser l'écran
  qu'elle rend, relire l'écran, ou ouvrir la compagnie qu'elle nomme ; la page ne le devine pas à la forme de la
  réponse.
- **marque du dossier d'une compagnie** : ses propriétés privées à l'application (`appProperties`) : l'identité, la
  date de la dernière sauvegarde qui a envoyé quelque chose, le volume ; telle que Drive la rend, du texte, que
  `sur_le_drive` lit en ses types (ce qui ne s'en lit pas se dit, sans fermer la vue).
- **dossier vu** : un dossier sous la racine du Drive, tel que la vue le montre (`sur_le_drive::voir`) : le dossier
  d'une compagnie, l'ancienne sauvegarde commune (`sauvegarde`), ou un dossier d'une ancienne version ; ce que la vue
  du Drive, la reprise à l'accueil et la suppression lisent.
- **code du service de santé au travail, identifiant d'un SPST** : le service de prévention et de santé au travail
  auquel la compagnie adhère. La DPAE l'écrit en C_MT_DCL, « MT » et trois chiffres, et MT999 pour une médecine
  interne (`CodeMedecine`, la case `medecine_travail` de la fiche) ; le référentiel « sst_dpae » de l'Urssaf
  (`spst-base.json`, `declarations::spst`) et la DSN 2027 (S21.G00.11.025) l'écrivent `IdentifiantSpst`, MT01 pour la
  médecine interne. On passe de l'un à l'autre par `CodeMedecine::du_referentiel` et `CodeMedecine::identifiant_spst`,
  et nulle part ailleurs. Que portent la fiche, la DPAE, le référentiel livré, la DSN écrite et la DSN lue.
- **exercices clos** : `config/exercices.json`, lu par sa forme (`lire_exercices`) et écrit par `ecrire_exercices` :
  chaque année close et sa clôture (quand, par qui, l'archive, sa taille, son empreinte, son nombre de fichiers, si
  elle a été forcée, les mois clos sans DSN acceptée), et les clôtures retirées par une réouverture. Il décide où sont
  les sorties d'un mois.
- **paie** : ce qui part avec le bulletin d'un mois ; `droit::natures::Paie` est une autre notion (la population), à
  renommer.
- **mode d'un envoi (test ou réel)** : réel (il engage) ou test (un dépôt de test, qui ne conserve rien). Que portent
  une ligne du journal, un dépôt (`envois::depot_acte::Depot`, `DepotFait`), les options d'une DSN, d'un signalement,
  d'un FCTU et d'une demande de taux (S10.G00.00.005), celui que la trace d'une DSN écrite note
  (`TraceDeLaDsn::envoi`), le mode qu'un fichier lu dit (`DsnLue::nature_envoi`, `envois::depot::mode_dpae`), un
  bilan, un rapport, un NEOReS et un compte rendu d'organisme complémentaire (`essai_reel`), le filtre du journal
  (`journal::filtrer`), la base d'un ordre de mensuelle (`dernier_ordre_des_mensuelles`). Il s'écrit `reel`, `test`
  (le journal, les charges et les réponses des routes, les retours lus) ; la DSN et les retours de la norme l'écrivent
  par son code `01`, `02` (S10.G00.00.005 : `droit::nature_declaration`, sa liste de la norme) ; l'indicateur d'une
  DPAE, `120`, `TST`.
- **une fin à signaler** : lue (son salarié et son contrat dits : son obligation, ce qui manque pour la signaler) ou
  sur une carte validée qui ne se lit plus (son contrat finit avant de commencer, son salarié n'est plus dit) :
  celle-ci ne dit que quoi corriger et où, reste listée seule, et ne ferme ni la liste, ni les rappels, ni l'horloge.
  Écrite `lue`, `a_corriger` (`lecture`) dans la réponse de `fins-de-contrat`.
- **règle d'une rubrique** : la rubrique dont une ligne suit la règle : l'originale pour une copie de la compagnie («
  la copie se paie et se déclare exactement comme l'originale, seul son nom change »), elle-même sinon :
  `RegleDeRubrique` (`droit/src/catalogue.rs`). Seule elle se compare à une rubrique que le moteur reconnaît (les
  constantes `CACHET`, `HEURE`, `REPAS`…, ce qu'une convention cite dans `minima`, les frais d'une profession au
  barème `frais_hors_assiette`, les retenues du plan comptable) ; d'une ligne, on ne l'obtient que par les copies de
  la compagnie, `Regles` (que le calcul lit dans ce que le mur a lu, `LuDeLaCompagnie::regles`, de la lecture de son
  catalogue ; sans compagnie, `Catalogues::regles`), ou par sa rubrique au catalogue (`Rubrique::regle`).
- **sens d'une rubrique** : ce que sa ligne fait au brut, l'ajouter ou l'en retirer : `Plus`, `Moins`, écrits `+`, `-`
  (`sens` de `rubriques-base.json`) ; `signe()` donne 1 ou -1. Que portent la rubrique, sa case, la rubrique rendue à
  la page.
- **annexe de la convention 3090** : l'annexe (`1` à `6`) de la convention du spectacle vivant privé dont relève
  l'entreprise, un choix de sa fiche. Que portent la fiche Employeur, les annexes des minima, les annexes où la 3090
  relève un métier, les clauses d'annexe de l'indemnité de licenciement, la prime d'ancienneté, la prévoyance par
  annexe.
