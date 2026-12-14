mod cli;
mod run;
mod serve;
mod web;

use cli::Command;

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match cli::parse(&args)? {
        Command::Ci => run::ci(),
        Command::Web { release } => web::build(release),
        Command::Serve { port } => serve::serve(port),
        Command::Sheets => run::sheets(),
    }
}
