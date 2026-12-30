use sf_lang::{fill, tr};

pub fn window_failure_message(detail: &str) -> String {
    fill(
        tr(
            "Sand Fight n'a pas pu ouvrir sa fenêtre ({0}). Vérifiez qu'un écran est disponible et que les pilotes graphiques sont à jour.",
        ),
        &[&detail],
    )
}

#[cfg(not(any(target_os = "emscripten", target_os = "android", target_os = "ios")))]
pub fn exit_on_panic<T>(run: impl FnOnce() -> T) -> T {
    use std::panic;

    let previous = panic::take_hook();
    panic::set_hook(Box::new(|info| {
        let payload = info.payload();
        let detail = payload
            .downcast_ref::<&str>()
            .copied()
            .or_else(|| payload.downcast_ref::<String>().map(String::as_str))
            .unwrap_or(tr("erreur inconnue"));
        eprintln!("{}", window_failure_message(detail));
        std::process::exit(1);
    }));
    let value = run();
    panic::set_hook(previous);
    value
}

#[cfg(any(target_os = "emscripten", target_os = "android", target_os = "ios"))]
pub fn exit_on_panic<T>(run: impl FnOnce() -> T) -> T {
    run()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failure_message_names_the_cause() {
        let message = window_failure_message("cause precise");
        assert!(message.contains("n'a pas pu ouvrir sa fenêtre"));
        assert!(message.contains("cause precise"));
    }

    #[test]
    fn guard_returns_the_value() {
        assert_eq!(exit_on_panic(|| 7), 7);
    }
}
