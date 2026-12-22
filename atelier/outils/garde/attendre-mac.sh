#!/bin/sh
# Attend les quatre programmes Mac de « Publier » (`fabriquer-mac`), d'ou qu'ils viennent : le premier depose suffit, Mac
# Apple ou secours, et personne n'attend un poste devenu inutile. Un Mac qui echoue arrete tout, meme si l'autre a
# compile le meme programme : une vraie faute ne se cache pas.
#
# « Un programme Mac manque » se lit dans `relancer.yml` : la raison d'un echec est sur le travail tombe, pas ici.
F="repos/$GITHUB_REPOSITORY/actions/runs/$GITHUB_RUN_ID"
PAUSE="${PAUSE:-20}"
finis=0
while :; do
    # Une reponse que GitHub n'a pas donnee se redemande au tour suivant.
    if postes="$(gh api "$F/attempts/$GITHUB_RUN_ATTEMPT/jobs?per_page=100" --jq '.jobs[]
            | select(.name | test("^(compiler|veiller|secours|encore)-mac")) | "\(.status) \(.conclusion) \(.name)"')" &&
        deposes="$(gh api "$F/artifacts?per_page=100" --jq '.artifacts[].name')"; then
        tombe="$(printf '%s\n' "$postes" | grep '^completed failure' | head -1)"
        if [ -n "$tombe" ]; then
            echo "::error::Un programme Mac manque, un poste a echoue (sa raison est sur lui) : ${tombe#completed failure }"
            exit 1
        fi
        manque=""
        for P in x86_64-apple-darwin-moteur x86_64-apple-darwin-puppetpaie aarch64-apple-darwin-moteur aarch64-apple-darwin-puppetpaie; do
            printf '%s\n' "$deposes" | grep -qxE "(mac|secours)-$P" || manque="$manque $P"
        done
        [ -z "$manque" ] && { echo "Les quatre programmes Mac sont la."; exit 0; }
        # Trois tours de suite sans personne au travail : un travail qui en attend un autre met un instant a paraitre.
        if printf '%s\n' "$postes" | grep -qv '^completed '; then finis=0; else finis=$((finis + 1)); fi
        if [ "$finis" -ge 3 ]; then
            echo "::error::Un programme Mac manque, et plus aucun Mac n'est demande :$manque"
            exit 1
        fi
        echo "Attendus :$manque"
    fi
    sleep "$PAUSE"
done
