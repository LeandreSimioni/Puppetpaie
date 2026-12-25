#!/bin/bash
# Seances Claude dans le nuage seulement : le garde des donnees reelles (`atelier/.githooks/pre-commit`) juge chaque commit.
# Rien ne se compile a l'ouverture : une compilation attend le mot de Leandre (`atelier/AGENTS.md`, « La preuve d'un lot »).
# Le poste de Leandre, une installation ordinaire, n'est pas concerne.
set -euo pipefail

if [ "${CLAUDE_CODE_REMOTE:-}" != "true" ]; then
  exit 0
fi

git -C "$CLAUDE_PROJECT_DIR" config core.hooksPath atelier/.githooks || true
exit 0
