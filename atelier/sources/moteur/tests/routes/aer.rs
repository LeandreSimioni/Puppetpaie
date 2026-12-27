//! L'ATTESTATION EMPLOYEUR (AER) SE COMPARE A LA PAIE (`documents::aer::ecarts`), sur les Treteaux du banc : la
//! comedienne FULLER, deux cachets les 20 et 21/11/2026, sous le contrat FU1.26.01 que la DSN de novembre a declare.
//! Chaque colonne imprimee se rapproche de la paie de meme numero et de meme periode, ses cachets et ses heures egaux aux
//! siens ; une colonne qu'aucune paie n'explique, ou une periode de la paie qu'aucune colonne ne porte, est un ecart :
//! signer, ce serait certifier exacte une attestation qui ajoute ou retire une periode d'emploi.

use documents::aer::{self, Ligne};
use engagement::numeros::NumeroContrat;
use socle::grandeurs::Cachets;

use crate::outils::le_jour as j;
use crate::outils::rejeu::rejouer;

/// Une colonne de l'attestation : ce contrat, ces dates (`AAAA-MM-JJ`), ces cachets, aucune heure (une comedienne au
/// cachet).
fn colonne(numero: &str, debut: &str, fin: &str, cachets: u32) -> Ligne {
    Ligne { debut: Some(j(debut)), fin: Some(j(fin)), numero: Some(NumeroContrat::lire(numero).unwrap()), cachets: Some(socle::grandeurs::lu::en_texte(&cachets.to_string()).unwrap()), heures: None, objet: None, jours: None, brut: None, page: None }
}

#[test]
fn l_attestation_se_compare_a_la_paie_de_son_contrat() {
    let (r, c) = rejouer("treteaux-du-banc", &crate::outils::dossier_de_test("aer", "treteaux"));
    let ctx = mur::contexte(&c, Some(r.fin.expect("un scenario sans geste").jour_de_paris())).unwrap();
    let departs = envois::journal::lu(&c).unwrap().departs;
    let Ok((_, paies)) = documents::ecrire_documents::paies_aux_numeros_declares(&ctx, &engagement::variables::variables_de_la_compagnie(&ctx.lu), crate::outils::le_mois("2026-11"), engagement::etats::DeQui::TousEnsemble, &departs) else {
        panic!("les paies de novembre ne se lisent pas")
    };
    let juste = colonne("FU1.26.01", "2026-11-20", "2026-11-21", 2);
    assert_eq!(aer::ecarts(std::slice::from_ref(&juste), &paies).unwrap(), Vec::<String>::new());

    // Un cachet de plus sur l'attestation : un ecart, qui dit les deux nombres.
    let e = aer::ecarts(&[colonne("FU1.26.01", "2026-11-20", "2026-11-21", 3)], &paies).unwrap();
    assert_eq!(e.len(), 1, "{:?}", e);
    assert!(["FU1.26.01", "3 cachets", "2"].iter().all(|x| e[0].contains(x)), "{:?}", e);

    // Une periode en trop : la colonne d'octobre, qu'aucune paie n'explique.
    let octobre = colonne("FU1.26.01", "2026-10-05", "2026-10-06", 1);
    let e = aer::ecarts(&[juste.clone(), octobre], &paies).unwrap();
    assert_eq!(e.len(), 1, "{:?}", e);
    assert!(e[0].contains("2026-10-05") && e[0].contains("aucune paie"), "{:?}", e);

    // Une periode en moins : la paie de novembre qu'aucune colonne ne porte.
    let e = aer::ecarts(&[], &paies).unwrap();
    assert_eq!(e.len(), 1, "{:?}", e);
    assert!(e[0].contains("2026-11-20") && e[0].contains("ne porte pas"), "{:?}", e);

    // Le meme contrat sous un autre numero (le compteur d'aujourd'hui, pas celui de la DSN) ne s'explique pas : la colonne
    // en trop, et la paie en moins.
    let e = aer::ecarts(&[colonne("FU1.26.02", "2026-11-20", "2026-11-21", 2)], &paies).unwrap();
    assert_eq!(e.len(), 2, "{:?}", e);
}

/// LA PAGE DES DROITS LIT L'AER PAR LES CASES DE SON FORMULAIRE (`import::aem_lu::lire_un_formulaire`) : celle de FULLER, telle que
/// France Travail l'editerait depuis la DSN de novembre (`envois::aer_fictive`), deposee dans `mes-pieces/`, entre comme
/// une AEM lue, et sa periode compte ses deux cachets.
#[test]
fn la_page_des_droits_lit_l_aer() {
    let (r, c) = rejouer("treteaux-du-banc", &crate::outils::dossier_de_test("aer", "droits"));
    let jour = r.fin.expect("un scenario sans geste").jour_de_paris();
    let ctx = mur::contexte(&c, Some(jour)).unwrap();
    let novembre = crate::outils::le_mois("2026-11");
    let dsn = socle::fichiers::NomDeFichier::lire(&format!("DSN_{}.dsn", novembre.etiquette())).unwrap();
    let octets = documents::sorties_du_mois::SortiesDuMois::du_mois(&c, novembre).unwrap().octets(documents::PieceDuMois::Dsn.dossier(), &dsn).unwrap().expect("la DSN de novembre");
    let archive = envois::aer_fictive::archive(&ctx, &octets, novembre, jour).unwrap().expect("l'AER de novembre");
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(archive)).unwrap();
    let noms: Vec<String> = zip.file_names().map(str::to_string).collect();
    let nom = noms.iter().find(|n| n.contains("FULLER")).unwrap_or_else(|| panic!("aucune AER de FULLER : {:?}", noms));
    let mut pdf = Vec::new();
    std::io::Read::read_to_end(&mut zip.by_name(nom).unwrap(), &mut pdf).unwrap();
    // `mes-pieces/` est a la racine de l'installation, au-dessus de la compagnie.
    let pieces = compagnie::installation::IdDeCompagnie::installation_de(&c).join("mes-pieces");
    std::fs::create_dir_all(&pieces).unwrap();
    std::fs::write(pieces.join("aer-novembre.pdf"), &pdf).unwrap();

    let rendu = crate::outils::reussi(&crate::outils::route(&c, "droits-des-pieces", serde_json::json!({}), &jour.iso())).clone();
    let blocs = rendu["ecran"].as_array().unwrap();
    let lignes: Vec<&serde_json::Value> = blocs.iter().filter(|b| b["est"] == "pieces").flat_map(|b| b["pieces"].as_array().into_iter().flatten()).collect();
    let ligne = lignes.iter().find(|l| l["fichier"] == "aer-novembre.pdf").unwrap_or_else(|| panic!("l'AER n'est pas dans les pièces : {}", rendu));
    assert!(ligne["phrase"].as_str().unwrap().starts_with("AER lue"), "{}", ligne);
    // La paie du 20 au 21/11/2026 compte ses deux cachets dans le tableau des paies.
    fn rangees(v: &serde_json::Value, out: &mut Vec<Vec<serde_json::Value>>) {
        match v {
            serde_json::Value::Object(o) => {
                if let Some(c) = o.get("cellules").and_then(serde_json::Value::as_array) {
                    out.push(c.clone());
                }
                o.values().for_each(|x| rangees(x, out));
            }
            serde_json::Value::Array(a) => a.iter().for_each(|x| rangees(x, out)),
            _ => {}
        }
    }
    let mut toutes = Vec::new();
    rangees(&rendu, &mut toutes);
    assert!(toutes.iter().any(|c| c.first() == Some(&serde_json::json!("21/11/2026")) && c.get(2) == Some(&serde_json::json!("2"))), "la paie de l'AER ne compte pas : {}", rendu);
}

/// UN PAPIER LAISSE DE COTE RESTE A ENVOYER (Leandre, 24/12/2026 : « on peut cocher une case les unes après les autres ») :
/// le bulletin de novembre part seul le 01/12/2026 ; l'horloge, qui envoie ce que l'etape reclame, envoie ensuite le reste,
/// et jamais le bulletin une seconde fois.
#[test]
fn un_papier_laisse_de_cote_reste_a_envoyer() {
    let partis = pieces_parties("un_par_un", serde_json::json!({"mois": "2026-11", "papiers": [{"salarie": "FULLER", "papier": "bulletin"}]}));
    assert_eq!(partis[0], serde_json::json!(["Bulletin_FULLER_Novembre2026.pdf"]));
    let ensuite: Vec<&str> = partis[1..].iter().flat_map(|p| p.as_array().unwrap()).map(|p| p.as_str().unwrap()).collect();
    assert_eq!(ensuite, ["CertificatCS_FULLER_Novembre2026.pdf", "AER_FULLER_Novembre2026.pdf"]);
}

/// L'AER QUI REVIENT APRES L'ENVOI DES DOCUMENTS RESTE A ENVOYER, ELLE SEULE (un bug qui a echappe : personne ne la
/// rappelait). Les documents de novembre partent le 01/12/2026, avant la DSN ; elle deposee, l'horloge, qui envoie ce que
/// l'etape reclame, envoie l'AER, et rien d'autre.
#[test]
fn l_aer_arrivee_apres_l_envoi_des_documents_se_rappelle() {
    let partis = pieces_parties("apres_l_envoi", serde_json::json!({"mois": "2026-11"}));
    assert_eq!(partis.len(), 2, "{:?}", partis);
    assert_eq!(partis[1], serde_json::json!(["AER_FULLER_Novembre2026.pdf"]));
}

/// LE BOUTON DIT « RÉENVOYER » QUAND TOUT EST PARTI, ET SEULEMENT LA (un bug qui a echappe : Leandre, 27/12/2026, « il y a
/// marqué réenvoyer alors que j'ai pas envoyé ») : la veille du dernier jour de FULLER, rien n'est coche d'avance et rien
/// n'est parti. Un papier imprime n'est pas parti par courriel : il se dit imprime, et le bouton l'envoie.
#[test]
fn le_courriel_se_reenvoie_quand_tout_est_parti() {
    let d = crate::outils::dossier_de_test("aer", "le_bouton");
    let sc = d.join("scenario");
    std::fs::create_dir_all(&sc).unwrap();
    let gestes = std::fs::read_to_string(crate::outils::rejeu::scenario("treteaux-du-banc").join("gestes.jsonl")).unwrap();
    let avant: String = gestes.lines().take_while(|l| !l.contains("\"geste\":\"jour\",\"jour\":\"2026-12-01\"")).map(|l| format!("{}\n", l)).collect();
    std::fs::write(sc.join("gestes.jsonl"), avant).unwrap();
    let (_, c) = crate::outils::rejeu::rejouer_dossier(&sc, &d);
    let bouton = |c: &std::path::Path, jour: &str| -> String {
        let r = crate::outils::reussi(&crate::outils::route(c, "envoi-apercu", serde_json::json!({"mois": "2026-11"}), jour)).clone();
        let gestes = r["gestes"].as_array().unwrap_or_else(|| panic!("{}", r)).clone();
        gestes.iter().find(|g| g["route"] == "envoyer-documents").unwrap_or_else(|| panic!("{:?}", gestes))["libelle"].as_str().unwrap().to_string()
    };
    assert_eq!(bouton(&c, "2026-11-20"), "Envoyer par courriel");
    crate::outils::reussi(&crate::outils::route(&c, "documents-imprimer", serde_json::json!({"mois": "2026-11"}), "2026-11-30"));
    assert_eq!(bouton(&c, "2026-11-30"), "Envoyer par courriel", "imprimer n'est pas envoyer");
    let apercu = crate::outils::reussi(&crate::outils::route(&c, "envoi-apercu", serde_json::json!({"mois": "2026-11"}), "2026-11-30")).to_string();
    assert!(apercu.contains("imprimé le") && !apercu.contains("envoyé le"), "{}", apercu);

    let (r, c) = rejouer("treteaux-du-banc", &d.join("apres"));
    assert_eq!(bouton(&c, &r.fin.expect("un scenario sans geste").jour_de_paris().iso()), "Réenvoyer par courriel");
}

/// Les pieces de chaque envoi de documents du banc, ou `envoyer-documents` part le 01/12/2026 avec `charge`, avant la DSN.
fn pieces_parties(nom: &str, charge: serde_json::Value) -> Vec<serde_json::Value> {
    let d = crate::outils::dossier_de_test("aer", nom);
    let sc = d.join("scenario");
    std::fs::create_dir_all(&sc).unwrap();
    let envoyer = serde_json::json!({"compagnie": "fictives/ajoutee-les-treteaux-du-banc", "route": "envoyer-documents", "charge": charge, "ecrit": true, "ok": true}).to_string();
    let gestes = std::fs::read_to_string(crate::outils::rejeu::scenario("treteaux-du-banc").join("gestes.jsonl")).unwrap();
    let mut joues = String::new();
    for l in gestes.lines() {
        joues.push_str(&format!("{}\n", l));
        if l.contains("\"geste\":\"jour\",\"jour\":\"2026-12-01\"") {
            joues.push_str(&format!("{}\n", envoyer));
        }
    }
    std::fs::write(sc.join("gestes.jsonl"), joues).unwrap();
    let (_, c) = crate::outils::rejeu::rejouer_dossier(&sc, &d);
    let journal = std::fs::read_to_string(c.join("journal/depots.jsonl")).unwrap();
    journal.lines().map(|l| serde_json::from_str::<serde_json::Value>(l).unwrap()["ligne"].take()).filter(|l| l["quoi"] == "documents").map(|mut l| l["detail"]["salaries"][0]["pieces"].take()).collect()
}
