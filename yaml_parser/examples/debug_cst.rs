use std::{env, fs};

fn main() {
    let file = fs::read_to_string(env::args().nth(1).unwrap()).unwrap();
    let arena = yaml_parser::Arena::new();
    match yaml_parser::parse(&file, &arena) {
        Ok(tree) => println!("{tree:#?}"),
        Err(err) => eprintln!("{err}"),
    };
}
