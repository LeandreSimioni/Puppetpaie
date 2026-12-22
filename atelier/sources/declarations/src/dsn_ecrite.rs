//! LA TRACE D'UNE DSN ECRITE : ce que le moteur a mis dans l'en-tete d'une DSN qu'il a fabriquee (la mensuelle,
//! `dsn::fabriquer` ; un signalement, `fctu`, `signalement`, `amorcage`), notee a cote d'elle au journal des pieces
//! ecrites (`compagnie::pieces_ecrites`). Ce que le moteur a ecrit se lit dans ce qu'il a note, jamais en relisant son
//! fichier par le lecteur des DSN venues d'ailleurs (`dsn_lue`), qui ne sert qu'a elles. Restent sur le fichier les deux
//! controles avant depot (`usages`, `formats` : regle 7) et les octets qui partent.

use droit::fiche::Nic;
use droit::nature_declaration::NatureDeLaDeclaration;
use droit::natures::NumeroDOrdre;
use droit::type_declaration::TypeDeLaDeclaration;
use socle::date::Jour;
use socle::mode::Mode;
use socle::mois::{Mois, MoisOuJour};

/// CE QUE LE MOTEUR A MIS DANS UNE DSN QU'IL A ECRITE, tel qu'il l'a mis : la nature de la declaration (S20.G00.05.001),
/// la nature de l'envoi (S10.G00.00.005 : test ou reel), le type (.002) et le numero d'ordre (.004), ce qu'elle declare
/// (le mois principal d'une mensuelle, .005 ; le jour de l'evenement d'un signalement), le jour de sa constitution
/// (.007) et l'etablissement (S21.G00.11.001).
///
/// Trace d'une DSN écrite : ce que le moteur a mis dans l'en-tête d'une DSN qu'il a fabriquée, mensuelle ou signalement
/// : sa nature, son envoi, son type, son numéro d'ordre, le mois ou le jour de l'événement qu'elle déclare, sa date de
/// constitution, son établissement ; rendue avec son texte par sa fabrication, `dsn::Fabriquee.trace`, et notée avec
/// elle au journal des pièces écrites, `compagnie::pieces_ecrites::PieceNotee`. Le dépôt, l'ordre des dépôts, la
/// refabrication et l'horloge la lisent par une seule fonction, `compagnie::pieces_ecrites::trace_de_la_dsn`, jamais en
/// relisant le fichier par le lecteur des DSN venues d'ailleurs, `dsn_lue` ; seule cette fonction lit l'en-tête d'une
/// DSN écrite avant que sa trace se note, ou d'une DSN posée à la main, sans rien écrire : sa trace s'écrit quand un
/// geste la refait.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TraceDeLaDsn {
    pub nature: NatureDeLaDeclaration,
    pub envoi: Mode,
    #[serde(rename = "type")]
    pub type_declaration: TypeDeLaDeclaration,
    pub ordre: NumeroDOrdre,
    pub declare: MoisOuJour,
    pub constitution: Jour,
    pub etablissement: Nic,
}

impl TraceDeLaDsn {
    /// Le mois qu'elle declare : le mois principal d'une mensuelle, celui de l'evenement d'un signalement.
    pub fn mois(&self) -> Mois {
        self.declare.mois()
    }

    pub fn est_signalement(&self) -> bool {
        self.nature.signalement_envoye()
    }

    /// Le jour de l'evenement d'un signalement ; aucun pour une mensuelle.
    pub fn evenement(&self) -> Option<Jour> {
        match self.declare {
            MoisOuJour::Jour(j) => Some(j),
            MoisOuJour::Mois(_) => None,
        }
    }

    /// LA TRACE QUE DIT L'EN-TETE D'UNE DSN LUE (`dsn_lue::lire`) : une DSN que le moteur a ecrite avant de noter sa
    /// trace, ou une DSN venue d'ailleurs posee dans les sorties d'un mois. `None` si l'en-tete ne dit pas tout ce
    /// qu'une trace porte. `compagnie::pieces_ecrites::trace_de_la_dsn` est son seul lecteur.
    /// L'evenement se relit comme la fabrication l'ecrit, selon la nature : la fin du contrat (S21.G00.62.001) d'un
    /// signalement de fin (`fctu`), meme s'il reporte un arret ; le dernier jour travaille (S21.G00.60.002) d'un arret
    /// ou d'une reprise (`signalement`) ; le debut du contrat (S21.G00.40.001) d'un amorcage, ou sa constitution pour
    /// un changement de logiciel, sans contrat (`amorcage`).
    pub fn de_l_en_tete(lue: &crate::dsn_lue::DsnLue) -> Option<TraceDeLaDsn> {
        let nature = lue.nature_declaration?;
        let premier = |f: fn(&crate::dsn_lue::ContratDeclare) -> Option<Jour>| lue.contrats.iter().find_map(f);
        let declare = match nature {
            NatureDeLaDeclaration::SignalementFinDeContrat => MoisOuJour::Jour(premier(|c| c.fin_declaree)?),
            NatureDeLaDeclaration::SignalementArret | NatureDeLaDeclaration::SignalementReprise => {
                MoisOuJour::Jour(premier(|c| c.dernier_jour_travaille)?)
            }
            NatureDeLaDeclaration::SignalementAmorcage => MoisOuJour::Jour(match lue.contrats.first() {
                Some(c) => c.periode.debut(),
                None => lue.depot?,
            }),
            NatureDeLaDeclaration::Mensuelle | NatureDeLaDeclaration::Substitution | NatureDeLaDeclaration::SignalementDpae => {
                MoisOuJour::Mois(lue.mois?)
            }
        };
        Some(TraceDeLaDsn {
            nature,
            envoi: lue.nature_envoi?,
            type_declaration: lue.type_declaration?,
            ordre: lue.ordre?,
            declare,
            constitution: lue.depot?,
            etablissement: lue.etablissement()?.clone(),
        })
    }
}
