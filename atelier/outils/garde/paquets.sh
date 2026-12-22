#!/bin/sh
# Pose des paquets Ubuntu sur un poste de GitHub, sans jamais y rester bloque : le 22/12/2026, une seule de ces poses,
# de trente secondes d'ordinaire, a retenu « Publier » plus de vingt-cinq minutes, sans fin prevue. Un essai a cinq
# minutes en tout ; quatre essais, puis l'echec se dit.
#
#     sh atelier/outils/garde/paquets.sh <paquet>...
essai=1
while [ "$essai" -le 4 ]; do
    if sudo timeout -k 10 300 sh -c '
        export DEBIAN_FRONTEND=noninteractive
        R="-o Acquire::Retries=2 -o Acquire::http::Timeout=30 -o Acquire::https::Timeout=30 -o DPkg::Lock::Timeout=60"
        apt-get $R update -q && apt-get $R install -y -q "$@"' sh "$@"; then
        exit 0
    fi
    echo "::warning::Les paquets ne sont pas venus (essai $essai sur 4) : $*"
    # Un essai coupe en pleine pose laisse parfois `dpkg`, qui garde son verrou : il s'arrete, et la pose se reprend.
    sudo pkill -KILL -x dpkg
    sudo timeout -k 10 60 dpkg --configure -a
    essai=$((essai + 1))
done
echo "::error::Les paquets ne viennent pas, apres quatre essais : $*"
exit 1
