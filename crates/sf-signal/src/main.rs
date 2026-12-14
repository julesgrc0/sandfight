use sf_signal::{ServerConfig, serve};
use tokio::net::TcpListener;

struct Arguments {
    host: String,
    port: u16,
}

fn parse_arguments(mut arguments: impl Iterator<Item = String>) -> Result<Arguments, String> {
    let mut parsed = Arguments {
        host: "0.0.0.0".to_string(),
        port: 9000,
    };
    while let Some(flag) = arguments.next() {
        let value = arguments
            .next()
            .ok_or_else(|| format!("valeur manquante pour {flag}"))?;
        match flag.as_str() {
            "--host" => parsed.host = value,
            "--port" => {
                parsed.port = value
                    .parse()
                    .map_err(|_| format!("port invalide : {value}"))?;
            }
            _ => return Err(format!("option inconnue : {flag}")),
        }
    }
    Ok(parsed)
}

#[tokio::main]
async fn main() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    let arguments = match parse_arguments(std::env::args().skip(1)) {
        Ok(arguments) => arguments,
        Err(message) => {
            eprintln!("{message}\nusage : sf-signal [--host 0.0.0.0] [--port 9000]");
            std::process::exit(2);
        }
    };
    let listener = match TcpListener::bind((arguments.host.as_str(), arguments.port)).await {
        Ok(listener) => listener,
        Err(error) => {
            eprintln!("impossible d'\u{e9}couter : {error}");
            std::process::exit(1);
        }
    };
    match listener.local_addr() {
        Ok(address) => log::info!("sf-signal \u{e0} l'\u{e9}coute sur {address}"),
        Err(error) => log::warn!("adresse locale inconnue : {error}"),
    }
    if let Err(error) = serve(listener, ServerConfig::default()).await {
        eprintln!("serveur arr\u{ea}t\u{e9} : {error}");
        std::process::exit(1);
    }
}
