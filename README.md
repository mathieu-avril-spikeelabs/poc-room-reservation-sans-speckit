# POC Réservation de salles (sans Spec Kit)

Essai comparatif : la même application de réservation de salles que `poc-room-reservation`, construite par des agents sans Spec Kit, à partir des mêmes descriptions de fonctionnalités et avec les mêmes règles de travail (TDD, `./check.sh`, CI, une PR par fonctionnalité).

Vérification complète : `./check.sh`.

## Interface web

Avec Node.js 22, lancer l'API et l'interface dans deux terminaux, puis ouvrir `http://localhost:5173` :

```bash
cargo run
```

```bash
cd frontend && npm ci && npm run dev
```

L'interface affiche les décisions de l'API sans redéfinir les règles métier. Vite relaie les requêtes `/api` vers `http://127.0.0.1:3000`.

## API

Lancer l'API sur `http://127.0.0.1:3000` : `cargo run`. Les salles sont définies dans `backend/src/main.rs` ; les réservations sont gardées en mémoire et perdues à l'arrêt.

| Requête | Effet |
|---|---|
| `GET /salles` | Liste des salles (`id`, `nom`, `capacite`) |
| `POST /salles/{id}/reservations` | Réserve la salle sur un créneau et renvoie le `numero` de réservation |
| `GET /salles/{id}/reservations?date=AAAA-MM-JJ` | Réservations de la salle ce jour-là, par heure de début |
| `DELETE /reservations/{numero}` | Annule une réservation non terminée (`204`) |

```bash
curl -X POST http://127.0.0.1:3000/salles/1/reservations \
  -H 'Content-Type: application/json' \
  -d '{"date":"2030-01-15","heure_debut":"09:00","heure_fin":"10:30","participants":3}'
```

Un refus renvoie `{"erreur": "…"}` : `400` requête ou format invalide, `404` salle ou numéro de réservation inconnu, `409` chevauchement ou annulation d'une réservation terminée, `422` capacité dépassée, aucun participant, ou créneau incohérent, non aligné sur 30 minutes (minutes à 00 ou 30) ou déjà terminé (heure locale du serveur).
