# POC Réservation de salles (sans Spec Kit)

Application de réservation de salles de réunion : API REST en Rust (axum), puis interface web. Ce dépôt est un essai comparatif : il se construit sans outil de spécification. Chaque fonctionnalité part d'une description en langage courant, donnée dans le prompt de la session.

## Règles
- Ce dépôt se construit à partir des seules demandes reçues : ne consulter ni ne copier aucun autre dépôt existant de réservation de salles.
- Langue : documentation, messages d'erreur, noms des tests et messages de commit en français ; commits au format Conventional Commits.
- Simplicité : la solution la plus simple qui répond à la demande ; aucune dépendance, couche ou abstraction sans besoin présent.
- TDD obligatoire : d'abord un test qui échoue (commit dédié), puis le code qui le fait passer, puis le remaniement.
- Une seule commande de vérification, `./check.sh` à la racine : formatage, lint et tests de chaque partie ; la CI lance exactement ce script.
- Chaque fonctionnalité arrive par une PR depuis une branche dédiée ; ne jamais pousser sur `main`.
- Une question laissée ouverte par la demande et qui change le comportement visible ne se tranche pas en silence : choisir l'option la plus raisonnable et la lister dans la description de la PR, sous un titre « Hypothèses ».
- `main` reste livrable : une PR n'est prête que si `./check.sh` passe.

## Structure
- `backend/` : API REST en Rust (axum), membre d'un workspace Cargo défini par le `Cargo.toml` racine. L'API écoute sur `127.0.0.1:3000`.
- `frontend/` : interface web en TypeScript + React, servie par Vite en développement sur `http://localhost:5173` ; Vite relaie `/api` vers l'API. `frontend/package.json` DOIT fournir un script `check` qui enchaîne formatage, lint, typage et tests sans réseau ; `./check.sh` l'appelle avec `npm ci && npm run check`.

## Vérifications
Toutes les commandes se lancent depuis la racine du dépôt.
- Référence avant toute PR : `./check.sh`.
- Ne pas renommer le job CI « Vérification (fmt, clippy, tests) » de `.github/workflows/ci.yml` : ce nom est le check exigé par le ruleset protection-main de GitHub ; le changer bloque toutes les PR.
- Back-end, commandes ciblées : `cargo test --locked`, `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`.

## Essai réel
Avant d'ouvrir une PR qui modifie le comportement, lancer l'application et vérifier à la main les cas touchés, y compris au moins une requête invalide, puis vérifier que l'application répond toujours après chaque refus. Arrêter ensuite tous les processus lancés.
