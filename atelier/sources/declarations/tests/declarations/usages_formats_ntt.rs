//! Les expressions des formats (regle 7) : chacune de celles que le cahier technique ecrit se lit
//! (`atelier/reference/norme-dsn/dsn-cahier-technique-2026.1-formats.txt`, et la table de chaque norme livree).

use declarations::formats::{self, Regex};

#[test]
fn toutes_les_expressions_de_la_table_se_compilent() {
    // Les tables de toutes les versions livrees (`norme-dsn-base.json`) : celle de 2027 porte des expressions que celle
    // de 2026 n'avait pas (S89.G00.88.008, entiere en 2027).
    for norme in declarations::norme::versions().unwrap() {
        let t = formats::table_de(&norme).unwrap();
        let mut n = 0;
        for f in t.formats.values() {
            for c in f.csl.iter().flatten() {
                Regex::compiler(c).unwrap();
                n += 1;
            }
        }
        assert!(n > 100, "{} : {}", norme.version, n);
    }
}
