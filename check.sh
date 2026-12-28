#!/usr/bin/env bash
# Vérifications complètes du dépôt : formatage, lint et tests de chaque partie.
# La CI exécute ce même script. Il s'arrête à la première erreur.
set -euo pipefail
cd "$(dirname "$0")"

# Back-end : vérifié dès que le workspace Cargo existe.
if [ -f Cargo.toml ]; then
  echo "==> Back-end (Rust)"
  cargo fmt --check
  cargo clippy --all-targets --locked -- -D warnings
  cargo test --locked
fi

# Front-end : vérifié dès qu'il existe. Convention : le script npm « check » enchaîne
# formatage, lint, typage et tests (voir CLAUDE.md).
if [ -f frontend/package.json ]; then
  echo "==> Front-end"
  (cd frontend && npm ci && npm run check)
fi

echo "==> Toutes les vérifications passent"
