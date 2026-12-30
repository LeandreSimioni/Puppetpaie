#!/bin/sh
# LE PROGRAMME DES ESSAIS, PUIS LA SUITE ENTIERE, fabriques une seule fois (atelier/docs/TESTER-ET-PUBLIER.md) :
#
#     sh atelier/outils/suite.sh
#
# Le programme est dans la cible, `essais/moteur-atelier`. Un rouge ne retient pas les autres ; il se dit a la fin.
cd "$(dirname "$0")/../sources" || exit 1
export RUST_MIN_STACK=134217728
rm -rf "${CARGO_TARGET_DIR:-target}/tmp"
cargo build --locked --profile essais -p atelier || exit 1
cargo test --locked --profile essais --no-fail-fast --workspace --exclude atelier --exclude onglet
