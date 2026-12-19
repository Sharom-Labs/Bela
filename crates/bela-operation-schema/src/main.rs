use std::process::ExitCode;

fn main() -> ExitCode {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    let result = match args.as_slice() {
        [command] if command == "manifest" => bela_operation_schema::manifest(),
        [command, name] if command == "explain-declaration" => {
            bela_operation_schema::explain_declaration(name)
        }
        [command, root] if command == "generate" || command == "check-generated" => {
            bela_operation_schema::surfaces(std::path::Path::new(root), command == "generate")
        }
        _ => {
            Err("usage: bela-operation-schema manifest | explain-declaration <id-or-name> | generate <root> | check-generated <root>".into())
        }
    };
    match result {
        Ok(output) => {
            print!("{output}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
