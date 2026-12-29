fn main() {
    #[cfg(target_os = "ios")]
    sf_app::platform::launch(sf_app::run);
}
