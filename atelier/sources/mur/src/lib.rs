//! Le mur : le dossier de la compagnie et le monde (les fichiers, l'horloge), lus et ecrits a un seul endroit. Il est
//! juste au-dessus de `engagement` : le calcul, en dessous, ne touche aucun fichier et recoit ses variables typees ;
//! seul le mur les lit dans le dossier de la compagnie et y ecrit ce que le calcul rend.
#![forbid(unsafe_code)]
