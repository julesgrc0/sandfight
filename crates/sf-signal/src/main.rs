use sf_signal::{ServerConfig, serve};
use tokio::net::TcpListener;

struct Arguments {
    host: String,
    port: u16,
    max_per_address: usize,
}

fn parse_arguments(mut arguments: impl Iterator<Item = String>) -> Result<Arguments, String> {
    let mut parsed = Arguments {
        host: "0.0.0.0".to_string(),
        port: 9000,
        max_per_address: ServerConfig::default().max_per_address,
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
            "--max-per-address" => {
                parsed.max_per_address = value
                    .parse()
                    .map_err(|_| format!("plafond invalide : {value}"))?;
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
            eprintln!(
                "{message}\nusage : sf-signal [--host 0.0.0.0] [--port 9000] [--max-per-address 64]"
            );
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
    let config = ServerConfig {
        max_per_address: arguments.max_per_address,
        ..ServerConfig::default()
    };
    if let Err(error) = serve(listener, config).await {
        eprintln!("serveur arr\u{ea}t\u{e9} : {error}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(line: &str) -> Result<Arguments, String> {
        parse_arguments(line.split_whitespace().map(str::to_string))
    }

    #[test]
    fn the_address_quota_is_an_option() {
        assert_eq!(parse("").unwrap().max_per_address, 64);
        assert_eq!(parse("--max-per-address 0").unwrap().max_per_address, 0);
        assert!(parse("--max-per-address beaucoup").is_err());
    }
}
