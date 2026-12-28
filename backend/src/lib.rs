use std::sync::{Arc, Mutex};

use axum::{
    Json, Router,
    extract::{
        Path, Query, State,
        rejection::{JsonRejection, QueryRejection},
    },
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::get,
};
use chrono::{NaiveDate, NaiveDateTime, NaiveTime, Timelike};
use serde::{Deserialize, Serialize, Serializer};

#[derive(Clone, Serialize)]
pub struct Salle {
    pub id: u32,
    pub nom: String,
    pub capacite: u32,
}

#[derive(Clone, Serialize)]
struct Reservation {
    salle_id: u32,
    date: NaiveDate,
    #[serde(serialize_with = "serialiser_heure")]
    heure_debut: NaiveTime,
    #[serde(serialize_with = "serialiser_heure")]
    heure_fin: NaiveTime,
    participants: u32,
}

/// Dates et heures restent des textes ici, pour répondre en français si leur format est invalide.
#[derive(Deserialize)]
struct DemandeReservation {
    date: String,
    heure_debut: String,
    heure_fin: String,
    participants: u32,
}

#[derive(Deserialize)]
struct Journee {
    date: String,
}

struct Etat {
    /// Donne l'heure locale courante ; injectée pour que les tests la fixent.
    horloge: fn() -> NaiveDateTime,
    salles: Vec<Salle>,
    reservations: Mutex<Vec<Reservation>>,
}

impl Etat {
    /// `id` est le texte reçu dans l'URL : un identifiant non numérique est une salle inconnue.
    fn salle(&self, id: &str) -> Result<&Salle, Erreur> {
        id.parse()
            .ok()
            .and_then(|id: u32| self.salles.iter().find(|salle| salle.id == id))
            .ok_or_else(|| Erreur(StatusCode::NOT_FOUND, "Salle inconnue.".to_string()))
    }
}

struct Erreur(StatusCode, String);

impl IntoResponse for Erreur {
    fn into_response(self) -> Response {
        #[derive(Serialize)]
        struct Corps {
            erreur: String,
        }
        (self.0, Json(Corps { erreur: self.1 })).into_response()
    }
}

pub fn application(salles: Vec<Salle>, horloge: fn() -> NaiveDateTime) -> Router {
    Router::new()
        .route("/salles", get(lister_salles))
        .route("/salles/{id}/reservations", get(consulter).post(reserver))
        .with_state(Arc::new(Etat {
            horloge,
            salles,
            reservations: Mutex::default(),
        }))
}

async fn lister_salles(State(etat): State<Arc<Etat>>) -> Json<Vec<Salle>> {
    Json(etat.salles.clone())
}

async fn reserver(
    State(etat): State<Arc<Etat>>,
    Path(id): Path<String>,
    demande: Result<Json<DemandeReservation>, JsonRejection>,
) -> Result<(StatusCode, Json<Reservation>), Erreur> {
    let salle = etat.salle(&id)?;
    let Json(demande) = demande.map_err(|_| {
        Erreur(
            StatusCode::BAD_REQUEST,
            "Corps de requête invalide : objet JSON attendu avec « date », « heure_debut », \
             « heure_fin » (textes) et « participants » (entier positif)."
                .to_string(),
        )
    })?;
    let reservation = Reservation {
        salle_id: salle.id,
        date: lire_date(&demande.date)?,
        heure_debut: lire_heure(&demande.heure_debut)?,
        heure_fin: lire_heure(&demande.heure_fin)?,
        participants: demande.participants,
    };
    let refus = |message: String| Err(Erreur(StatusCode::UNPROCESSABLE_ENTITY, message));
    if reservation.heure_fin <= reservation.heure_debut {
        return refus("L'heure de fin doit être postérieure à l'heure de début.".to_string());
    }
    if [reservation.heure_debut, reservation.heure_fin]
        .iter()
        .any(|heure| heure.minute() % 30 != 0)
    {
        return refus(
            "Créneau non aligné : les heures de début et de fin doivent tomber sur une tranche \
             de 30 minutes (minutes à 00 ou 30)."
                .to_string(),
        );
    }
    if reservation.date.and_time(reservation.heure_fin) <= (etat.horloge)() {
        return refus(
            "Créneau dans le passé : la réservation doit se terminer après l'heure actuelle."
                .to_string(),
        );
    }
    if reservation.participants == 0 {
        return refus("Il faut au moins un participant.".to_string());
    }
    if reservation.participants > salle.capacite {
        return refus(format!(
            "La salle « {} » accueille au plus {} participants ({} demandés).",
            salle.nom, salle.capacite, reservation.participants
        ));
    }

    // Le verrou couvre la vérification et l'ajout : deux demandes simultanées ne peuvent pas
    // obtenir le même créneau.
    let mut reservations = etat.reservations.lock().unwrap();
    if let Some(existante) = reservations.iter().find(|r| {
        r.salle_id == reservation.salle_id
            && r.date == reservation.date
            && r.heure_debut < reservation.heure_fin
            && reservation.heure_debut < r.heure_fin
    }) {
        return Err(Erreur(
            StatusCode::CONFLICT,
            format!(
                "La salle « {} » est déjà réservée de {} à {}.",
                salle.nom,
                existante.heure_debut.format(FORMAT_HEURE),
                existante.heure_fin.format(FORMAT_HEURE)
            ),
        ));
    }
    reservations.push(reservation.clone());
    Ok((StatusCode::CREATED, Json(reservation)))
}

async fn consulter(
    State(etat): State<Arc<Etat>>,
    Path(id): Path<String>,
    journee: Result<Query<Journee>, QueryRejection>,
) -> Result<Json<Vec<Reservation>>, Erreur> {
    let salle = etat.salle(&id)?;
    let Query(journee) = journee.map_err(|_| {
        Erreur(
            StatusCode::BAD_REQUEST,
            "Paramètre « date » obligatoire (format attendu : AAAA-MM-JJ).".to_string(),
        )
    })?;
    let date = lire_date(&journee.date)?;
    let mut reservations: Vec<_> = etat
        .reservations
        .lock()
        .unwrap()
        .iter()
        .filter(|r| r.salle_id == salle.id && r.date == date)
        .cloned()
        .collect();
    reservations.sort_by_key(|r| r.heure_debut);
    Ok(Json(reservations))
}

const FORMAT_DATE: &str = "%Y-%m-%d";
const FORMAT_HEURE: &str = "%H:%M";

// chrono tolère des variantes (« 9:00 », espaces) : la comparaison avec le texte reformaté
// impose le format exact.
fn lire_date(texte: &str) -> Result<NaiveDate, Erreur> {
    NaiveDate::parse_from_str(texte, FORMAT_DATE)
        .ok()
        .filter(|date| date.format(FORMAT_DATE).to_string() == texte)
        .ok_or_else(|| {
            Erreur(
                StatusCode::BAD_REQUEST,
                format!("Date invalide : « {texte} » (format attendu : AAAA-MM-JJ)."),
            )
        })
}

fn lire_heure(texte: &str) -> Result<NaiveTime, Erreur> {
    NaiveTime::parse_from_str(texte, FORMAT_HEURE)
        .ok()
        .filter(|heure| heure.format(FORMAT_HEURE).to_string() == texte)
        .ok_or_else(|| {
            Erreur(
                StatusCode::BAD_REQUEST,
                format!("Heure invalide : « {texte} » (format attendu : HH:MM)."),
            )
        })
}

fn serialiser_heure<S: Serializer>(heure: &NaiveTime, sortie: S) -> Result<S::Ok, S::Error> {
    sortie.collect_str(&heure.format(FORMAT_HEURE))
}
