mod bench_dev;
mod budget;
mod checks;
mod children;
mod cli;
mod ios;
mod mobile;
mod net_stress;
mod package;
mod perf;
mod pipeline;
mod profile;
mod resident;
mod run;
mod shipped;
mod shots;
mod site;
mod slot;
mod state;
mod suite;
mod tree;
mod wasm_order;
mod watch;
mod web;

use cli::Command;

#[cfg(test)]
fn test_dir(label: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!("{label}-{}", std::process::id()))
}

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match cli::parse(&args)? {
        Command::Ci => run::ci(),
        Command::Test { quick, cached } => {
            let request = if quick {
                state::Request::TestQuick
            } else {
                state::Request::Test
            };
            pipeline::command(request, cached)
        }
        Command::Resident(command) => resident::run(command),
        Command::Slot(command) => slot::run(command),
        Command::Web { release } => web::run(release),
        Command::WebWatch => watch::run(),
        Command::BenchDev { write } => bench_dev::run(write),
        Command::NetStress { options } => net_stress::run(&options),
        Command::PerfCheck { update } => perf::check(update),
        Command::Sheets => run::sheets(),
        Command::Package => package::package(),
        Command::Site { release } => site::build(release),
        Command::Shots { options, build } => shots::run(&options, build),
        Command::AndroidLibs { release } => mobile::android_libs(release),
        Command::Android { release } => mobile::android(release),
        Command::Ios { simulator, release } => ios::ios(simulator, release),
        Command::Profile(command) => profile::run(command),
    }
}
