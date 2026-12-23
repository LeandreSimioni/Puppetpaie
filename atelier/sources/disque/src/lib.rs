//! LE DISQUE ET LE RESEAU, la seule crate du bas qui y touche : les fichiers lus, ecrits, effaces et verrouilles, leur
//! lecture en leur forme, une fois par geste, ce que chaque systeme fait autrement, le garde-fou du reseau. Le droit et le
//! calcul ne la prennent pas : ils recoivent des valeurs, et le compilateur le tient.

pub mod ecriture;
pub mod fichiers;
pub mod forme;
pub mod garde_reseau;
pub mod lecture_xlsx;
#[cfg(any(windows, unix, target_os = "wasi"))]
pub mod systeme;
pub mod verrou;
