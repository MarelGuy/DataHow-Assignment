use std::error::Error;

use actix_web::{
    App, HttpResponse, HttpServer, Responder,
    dev::Server,
    web::{self, Data, Json},
};
use prometheus::{Encoder, TextEncoder, proto::MetricFamily};
use serde::Deserialize;

use crate::counter::{REGISTRY, UniqueIpCounterSharded};

mod counter;

// ``LogEntry`` represents a standard entry
#[derive(Deserialize, Debug)]
pub struct LogEntry {
    pub ip: String,
    pub timestamp: String,
    pub url: Option<String>,
}

// Handler function for /logs
async fn logs_handler(
    log_entry: Json<LogEntry>,
    counter: Data<UniqueIpCounterSharded>,
) -> Result<impl Responder, Box<dyn Error>> {
    counter.add_ip(log_entry.ip.clone()).await?;

    Ok(HttpResponse::Accepted().finish())
}

// Handler function for /metrics
async fn metrics_handler() -> impl Responder {
    let encoder: TextEncoder = TextEncoder::new();
    let metric_families: Vec<MetricFamily> = REGISTRY.gather();

    let mut buffer: Vec<u8> = vec![];

    encoder.encode(&metric_families, &mut buffer).unwrap();

    HttpResponse::Ok()
        .content_type(encoder.format_type())
        .body(buffer)
}

#[actix_web::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let counter_data: Data<UniqueIpCounterSharded> = Data::new(UniqueIpCounterSharded::new());

    // Logs server initialisation
    let logs_server: Server = HttpServer::new(move || {
        App::new()
            .app_data(counter_data.clone())
            .service(web::resource("/logs").route(web::post().to(logs_handler)))
    })
    .bind(("0.0.0.0", 5000))?
    .run();

    // Metrics server initialisation
    let metrics_server: Server = HttpServer::new(|| {
        App::new().service(web::resource("/metrics").route(web::get().to(metrics_handler)))
    })
    .bind(("0.0.0.0", 9102))?
    .run();

    println!("Logs server listening on http://0.0.0.0:5000");
    println!("Metrics server listening on http://0.0.0.0:9102");

    tokio::try_join!(logs_server, metrics_server)?;

    Ok(())
}
