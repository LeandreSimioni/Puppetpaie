//! UNE FENETRE PAR INSTALLATION (`compagnie::instance`) : deux installations s'ouvrent cote a cote sur un
//! poste, chacune a son creneau (son verrou et le port de sa page) ; la meme, relancee, ramene sa fenetre devant ; le
//! port d'une installation reste le meme d'un lancement a l'autre (retenu dans `.fenetre.json`), et un creneau pris par
//! un autre programme ou par une copie de l'installation se saute. Sur une plage de ports a ces essais (jamais celle du
//! poste, 7330-7429), dans des installations de test.

use std::path::Path;

use crate::outils::dossier_de_test;

