fn main() {
    if std::env::args().nth(1).as_deref() == Some("--create-local-agent") {
        match orquestra_ade_lib::create_local_agent_from_stdin() {
            Ok(result) => println!("{result}"),
            Err(error) => {
                eprintln!("{error}");
                std::process::exit(1);
            }
        }
    } else {
        orquestra_ade_lib::run();
    }
}
