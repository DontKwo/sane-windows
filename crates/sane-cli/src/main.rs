fn main() {
    let raw_args: Vec<String> = std::env::args().skip(1).collect();
    let parsed = match sane_cli::parse_cli_args(&raw_args) {
        Ok(args) => args,
        Err(err) => {
            eprintln!("Error: {err}");
            std::process::exit(1);
        }
    };
    match sane_cli::execute_cli(&parsed) {
        Ok(code) => std::process::exit(code),
        Err(err) => {
            eprintln!("Error: {err}");
            std::process::exit(1);
        }
    }
}
