use backend::{Salle, application};

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let salles = [("Ampère", 4), ("Curie", 8), ("Pasteur", 20)]
        .into_iter()
        .zip(1..)
        .map(|((nom, capacite), id)| Salle {
            id,
            nom: nom.to_string(),
            capacite,
        })
        .collect();
    let ecouteur = tokio::net::TcpListener::bind("127.0.0.1:3000").await?;
    println!("API à l'écoute sur http://127.0.0.1:3000");
    axum::serve(
        ecouteur,
        application(salles, || chrono::Local::now().naive_local()),
    )
    .await
}
