use axum::Router;

pub struct Salle {
    pub id: u32,
    pub nom: String,
    pub capacite: u32,
}

pub fn application(_salles: Vec<Salle>) -> Router {
    Router::new()
}
