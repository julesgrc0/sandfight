mod cli;
mod ios;
mod mobile;
mod package;
mod run;
mod site;
mod web;

use cli::Command;

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match cli::parse(&args)? {
        Command::Ci => run::ci(),
        Command::Web { release } => web::build(release),
        Command::Sheets => run::sheets(),
        Command::Package => package::package(),
        Command::Site { release } => site::build(release),
        Command::AndroidLibs { release } => mobile::android_libs(release),
        Command::Android { release } => mobile::android(release),
        Command::Ios { simulator, release } => ios::ios(simulator, release),
    }
}
