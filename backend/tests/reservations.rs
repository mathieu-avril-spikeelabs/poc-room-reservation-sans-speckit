use std::sync::atomic::{AtomicI64, Ordering};

use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode},
};
use backend::{Salle, application};
use chrono::{NaiveDate, NaiveDateTime, TimeDelta};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;

/// Heure courante des tests : le 15 janvier 2030 à 07:30.
fn maintenant() -> NaiveDateTime {
    NaiveDate::from_ymd_opt(2030, 1, 15)
        .unwrap()
        .and_hms_opt(7, 30, 0)
        .unwrap()
}

fn application_de_test() -> Router {
    application_avec_horloge(maintenant)
}

fn application_avec_horloge(horloge: fn() -> NaiveDateTime) -> Router {
    application(
        vec![
            Salle {
                id: 1,
                nom: "Ampère".to_string(),
                capacite: 4,
            },
            Salle {
                id: 2,
                nom: "Curie".to_string(),
                capacite: 8,
            },
        ],
        horloge,
    )
}

async fn envoyer(app: &Router, requete: Request<Body>) -> (StatusCode, Value) {
    let reponse = app.clone().oneshot(requete).await.unwrap();
    let statut = reponse.status();
    let octets = reponse.into_body().collect().await.unwrap().to_bytes();
    (
        statut,
        serde_json::from_slice(&octets).unwrap_or(Value::Null),
    )
}

async fn lire(app: &Router, uri: &str) -> (StatusCode, Value) {
    envoyer(app, Request::get(uri).body(Body::empty()).unwrap()).await
}

async fn annuler(app: &Router, numero: &str) -> (StatusCode, Value) {
    let uri = format!("/reservations/{numero}");
    envoyer(app, Request::delete(uri).body(Body::empty()).unwrap()).await
}

async fn poster(app: &Router, uri: &str, corps: String) -> (StatusCode, Value) {
    let requete = Request::post(uri)
        .header("content-type", "application/json")
        .body(Body::from(corps))
        .unwrap();
    envoyer(app, requete).await
}

fn demande(date: &str, debut: &str, fin: &str, participants: u32) -> String {
    json!({"date": date, "heure_debut": debut, "heure_fin": fin, "participants": participants})
        .to_string()
}

async fn reserver(app: &Router, salle: u32, debut: &str, fin: &str) -> (StatusCode, Value) {
    let uri = format!("/salles/{salle}/reservations");
    poster(app, &uri, demande("2030-01-15", debut, fin, 2)).await
}

#[tokio::test]
async fn liste_les_salles_avec_nom_et_capacite() {
    let (statut, corps) = lire(&application_de_test(), "/salles").await;
    assert_eq!(statut, StatusCode::OK);
    assert_eq!(
        corps,
        json!([
            {"id": 1, "nom": "Ampère", "capacite": 4},
            {"id": 2, "nom": "Curie", "capacite": 8},
        ])
    );
}

#[tokio::test]
async fn reserve_une_salle_libre() {
    let (statut, corps) = reserver(&application_de_test(), 1, "09:00", "10:30").await;
    assert_eq!(statut, StatusCode::CREATED);
    assert_eq!(
        corps,
        json!({
            "numero": 1,
            "salle_id": 1,
            "date": "2030-01-15",
            "heure_debut": "09:00",
            "heure_fin": "10:30",
            "participants": 2,
        })
    );
}

#[tokio::test]
async fn refuse_tout_chevauchement_sur_la_meme_salle() {
    let app = application_de_test();
    reserver(&app, 1, "09:00", "11:00").await;
    for (debut, fin) in [
        ("09:00", "11:00"),
        ("08:00", "09:30"),
        ("10:30", "12:00"),
        ("09:30", "10:30"),
        ("08:00", "12:00"),
    ] {
        let (statut, corps) = reserver(&app, 1, debut, fin).await;
        assert_eq!(statut, StatusCode::CONFLICT, "{debut}-{fin}");
        assert_eq!(
            corps,
            json!({"erreur": "La salle « Ampère » est déjà réservée de 09:00 à 11:00."})
        );
    }
}

#[tokio::test]
async fn accepte_les_creneaux_qui_ne_se_chevauchent_pas() {
    let app = application_de_test();
    reserver(&app, 1, "09:00", "11:00").await;
    // Créneaux contigus, puis même créneau sur une autre salle.
    for (salle, debut, fin) in [
        (1, "08:00", "09:00"),
        (1, "11:00", "12:00"),
        (2, "09:00", "11:00"),
    ] {
        let (statut, _) = reserver(&app, salle, debut, fin).await;
        assert_eq!(statut, StatusCode::CREATED, "salle {salle}, {debut}-{fin}");
    }
    // Même créneau, même salle, un autre jour.
    let corps = demande("2030-01-16", "09:00", "11:00", 2);
    let (statut, _) = poster(&app, "/salles/1/reservations", corps).await;
    assert_eq!(statut, StatusCode::CREATED);
}

#[tokio::test]
async fn refuse_un_nombre_de_participants_superieur_a_la_capacite() {
    let app = application_de_test();
    let uri = "/salles/1/reservations";
    let (statut, corps) = poster(&app, uri, demande("2030-01-15", "09:00", "10:00", 5)).await;
    assert_eq!(statut, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        corps,
        json!({"erreur": "La salle « Ampère » accueille au plus 4 participants (5 demandés)."})
    );
    // Le refus n'occupe pas le créneau ; la capacité exacte est acceptée.
    let (statut, _) = poster(&app, uri, demande("2030-01-15", "09:00", "10:00", 4)).await;
    assert_eq!(statut, StatusCode::CREATED);
}

#[tokio::test]
async fn refuse_une_reservation_sans_participant() {
    let corps = demande("2030-01-15", "09:00", "10:00", 0);
    let (statut, corps) = poster(&application_de_test(), "/salles/1/reservations", corps).await;
    assert_eq!(statut, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(corps, json!({"erreur": "Il faut au moins un participant."}));
}

#[tokio::test]
async fn refuse_une_fin_qui_ne_suit_pas_le_debut() {
    let app = application_de_test();
    for (debut, fin) in [("10:00", "10:00"), ("10:00", "09:00")] {
        let (statut, corps) = reserver(&app, 1, debut, fin).await;
        assert_eq!(statut, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(
            corps,
            json!({"erreur": "L'heure de fin doit être postérieure à l'heure de début."})
        );
    }
}

#[tokio::test]
async fn refuse_une_salle_inconnue() {
    let app = application_de_test();
    let corps = demande("2030-01-15", "09:00", "10:00", 2);
    for id in ["99", "abc"] {
        let uri = format!("/salles/{id}/reservations");
        let (statut, reponse) = poster(&app, &uri, corps.clone()).await;
        assert_eq!(statut, StatusCode::NOT_FOUND);
        assert_eq!(reponse, json!({"erreur": "Salle inconnue."}));
    }
}

#[tokio::test]
async fn refuse_une_date_ou_une_heure_invalide() {
    let app = application_de_test();
    for (date, debut, fin, erreur) in [
        (
            "2030-02-30",
            "09:00",
            "10:00",
            "Date invalide : « 2030-02-30 » (format attendu : AAAA-MM-JJ).",
        ),
        (
            "15/01/2030",
            "09:00",
            "10:00",
            "Date invalide : « 15/01/2030 » (format attendu : AAAA-MM-JJ).",
        ),
        (
            "2030-01-15",
            "9:00",
            "10:00",
            "Heure invalide : « 9:00 » (format attendu : HH:MM).",
        ),
        (
            "2030-01-15",
            "09:00",
            "24:00",
            "Heure invalide : « 24:00 » (format attendu : HH:MM).",
        ),
    ] {
        let corps = demande(date, debut, fin, 2);
        let (statut, corps) = poster(&app, "/salles/1/reservations", corps).await;
        assert_eq!(statut, StatusCode::BAD_REQUEST);
        assert_eq!(corps, json!({"erreur": erreur}));
    }
}

#[tokio::test]
async fn refuse_un_corps_illisible_avec_un_message_en_francais() {
    let app = application_de_test();
    for corps in [
        "{",
        "{}",
        r#"{"date":"2030-01-15","heure_debut":"09:00","heure_fin":"10:00","participants":-1}"#,
    ] {
        let (statut, corps) = poster(&app, "/salles/1/reservations", corps.to_string()).await;
        assert_eq!(statut, StatusCode::BAD_REQUEST);
        assert_eq!(
            corps,
            json!({"erreur": "Corps de requête invalide : objet JSON attendu avec « date », « heure_debut », « heure_fin » (textes) et « participants » (entier positif)."})
        );
    }
}

#[tokio::test]
async fn consulte_les_reservations_d_une_salle_pour_une_journee() {
    let app = application_de_test();
    reserver(&app, 1, "14:00", "15:00").await;
    reserver(&app, 1, "09:00", "10:00").await;
    // Ni l'autre salle ni l'autre jour ne doivent apparaître.
    reserver(&app, 2, "11:00", "12:00").await;
    let autre_jour = demande("2030-01-16", "09:00", "10:00", 2);
    poster(&app, "/salles/1/reservations", autre_jour).await;

    let (statut, corps) = lire(&app, "/salles/1/reservations?date=2030-01-15").await;
    assert_eq!(statut, StatusCode::OK);
    let attendue = |numero: u32, debut: &str, fin: &str| {
        json!({
            "numero": numero,
            "salle_id": 1,
            "date": "2030-01-15",
            "heure_debut": debut,
            "heure_fin": fin,
            "participants": 2,
        })
    };
    assert_eq!(
        corps,
        json!([attendue(2, "09:00", "10:00"), attendue(1, "14:00", "15:00")])
    );
}

#[tokio::test]
async fn consulte_une_journee_sans_reservation() {
    let app = application_de_test();
    let (statut, corps) = lire(&app, "/salles/1/reservations?date=2030-01-15").await;
    assert_eq!(statut, StatusCode::OK);
    assert_eq!(corps, json!([]));
}

#[tokio::test]
async fn refuse_la_consultation_d_une_salle_inconnue() {
    let app = application_de_test();
    let (statut, corps) = lire(&app, "/salles/99/reservations?date=2030-01-15").await;
    assert_eq!(statut, StatusCode::NOT_FOUND);
    assert_eq!(corps, json!({"erreur": "Salle inconnue."}));
}

#[tokio::test]
async fn refuse_la_consultation_sans_date_valide() {
    let app = application_de_test();
    for (parametres, erreur) in [
        (
            "",
            "Paramètre « date » obligatoire (format attendu : AAAA-MM-JJ).",
        ),
        (
            "?date=demain",
            "Date invalide : « demain » (format attendu : AAAA-MM-JJ).",
        ),
    ] {
        let uri = format!("/salles/1/reservations{parametres}");
        let (statut, corps) = lire(&app, &uri).await;
        assert_eq!(statut, StatusCode::BAD_REQUEST);
        assert_eq!(corps, json!({"erreur": erreur}));
    }
}

#[tokio::test]
async fn refuse_un_creneau_non_aligne_sur_trente_minutes() {
    let app = application_de_test();
    for (debut, fin) in [("09:15", "10:00"), ("09:00", "09:45"), ("09:01", "09:31")] {
        let (statut, corps) = reserver(&app, 1, debut, fin).await;
        assert_eq!(statut, StatusCode::UNPROCESSABLE_ENTITY, "{debut}-{fin}");
        assert_eq!(
            corps,
            json!({"erreur": "Créneau non aligné : les heures de début et de fin doivent tomber sur une tranche de 30 minutes (minutes à 00 ou 30)."})
        );
    }
    // Durée minimale : une tranche de 30 minutes.
    let (statut, _) = reserver(&app, 1, "09:30", "10:00").await;
    assert_eq!(statut, StatusCode::CREATED);
}

#[tokio::test]
async fn refuse_un_creneau_dans_le_passe() {
    let app = application_de_test();
    // La veille, puis une fin antérieure et une fin égale à l'heure courante.
    for (date, debut, fin) in [
        ("2030-01-14", "09:00", "10:00"),
        ("2030-01-15", "06:00", "07:00"),
        ("2030-01-15", "07:00", "07:30"),
    ] {
        let corps = demande(date, debut, fin, 2);
        let (statut, corps) = poster(&app, "/salles/1/reservations", corps).await;
        assert_eq!(
            statut,
            StatusCode::UNPROCESSABLE_ENTITY,
            "{date} {debut}-{fin}"
        );
        assert_eq!(
            corps,
            json!({"erreur": "Créneau dans le passé : la réservation doit se terminer après l'heure actuelle."})
        );
    }
}

#[tokio::test]
async fn accepte_un_creneau_en_cours() {
    let (statut, _) = reserver(&application_de_test(), 1, "07:00", "08:00").await;
    assert_eq!(statut, StatusCode::CREATED);
}

#[tokio::test]
async fn attribue_un_numero_unique_jamais_reutilise() {
    let app = application_de_test();
    let (_, premiere) = reserver(&app, 1, "09:00", "10:00").await;
    let (_, deuxieme) = reserver(&app, 2, "09:00", "10:00").await;
    assert_eq!(premiere["numero"], 1);
    assert_eq!(deuxieme["numero"], 2);
    // Annuler la dernière réservation ne libère pas son numéro.
    annuler(&app, "2").await;
    let (_, troisieme) = reserver(&app, 2, "09:00", "10:00").await;
    assert_eq!(troisieme["numero"], 3);
}

#[tokio::test]
async fn annule_une_reservation_et_libere_son_creneau() {
    let app = application_de_test();
    reserver(&app, 1, "09:00", "10:00").await;
    let (_, conservee) = reserver(&app, 1, "10:00", "11:00").await;

    let (statut, corps) = annuler(&app, "1").await;
    assert_eq!(statut, StatusCode::NO_CONTENT);
    assert_eq!(corps, Value::Null);

    let (_, journee) = lire(&app, "/salles/1/reservations?date=2030-01-15").await;
    assert_eq!(journee, json!([conservee]));
    let (statut, _) = reserver(&app, 1, "09:00", "10:00").await;
    assert_eq!(statut, StatusCode::CREATED);
}

#[tokio::test]
async fn refuse_d_annuler_un_numero_inconnu() {
    let app = application_de_test();
    reserver(&app, 1, "09:00", "10:00").await;
    annuler(&app, "1").await;
    // Déjà annulée, jamais attribué, non numérique.
    for numero in ["1", "99", "abc"] {
        let (statut, corps) = annuler(&app, numero).await;
        assert_eq!(statut, StatusCode::NOT_FOUND);
        assert_eq!(
            corps,
            json!({"erreur": format!("Aucune réservation ne porte le numéro « {numero} ».")})
        );
    }
}

#[tokio::test]
async fn refuse_d_annuler_une_reservation_terminee_mais_accepte_une_reservation_en_cours() {
    // Minutes écoulées depuis 07:30.
    static MINUTES: AtomicI64 = AtomicI64::new(0);
    fn horloge() -> NaiveDateTime {
        maintenant() + TimeDelta::minutes(MINUTES.load(Ordering::Relaxed))
    }
    let app = application_avec_horloge(horloge);
    let (_, terminee) = reserver(&app, 1, "08:00", "09:00").await;
    reserver(&app, 2, "08:00", "09:30").await;

    // 09:00 : la première se termine à l'instant, la seconde est en cours.
    MINUTES.store(90, Ordering::Relaxed);
    let (statut, corps) = annuler(&app, "1").await;
    assert_eq!(statut, StatusCode::CONFLICT);
    assert_eq!(
        corps,
        json!({"erreur": "La réservation n° 1 est déjà terminée : elle ne peut plus être annulée."})
    );
    let (_, journee) = lire(&app, "/salles/1/reservations?date=2030-01-15").await;
    assert_eq!(journee, json!([terminee]));
    let (statut, _) = annuler(&app, "2").await;
    assert_eq!(statut, StatusCode::NO_CONTENT);
}
