# yaml_parser

[![Crates.io](https://img.shields.io/crates/v/yaml_parser?style=flat-square)](https://crates.io/crates/yaml_parser)
[![docs.rs](https://img.shields.io/docsrs/yaml_parser?style=flat-square)](https://docs.rs/yaml_parser)

Semi-tolerant YAML concrete syntax tree parser.

## Usage

```rust
let arena = yaml_parser::Arena::new();
match yaml_parser::parse(&code, &arena) {
    Ok(tree) => println!("{tree:#?}"),
    Err(err) => eprintln!("{err}"),
};
```

It produces a concrete syntax tree if succeeded, which lives in the arena.
Keep one arena around to reuse its memory for every file, and drop it to free that memory.
Its nodes and tokens can be walked in any direction, and the text of a token is a slice of the code.

If you need to build AST from CST, use `ast` module:

```rust
use yaml_parser::AstNode;

let root = yaml_parser::ast::Root::cast(tree).unwrap();
dbg!(root);
```

## Tests

Tests come from [official test suite](https://github.com/yaml/yaml-test-suite).

## License

MIT License

Copyright (c) 2024-present Pig Fang
