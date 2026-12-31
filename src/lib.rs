//! Graft: an AI-first systems language.
//!
//! Pipeline: text -> lexer -> parser -> uniform tree -> checker / codegen / printer.
//! The tree has stable content hashes and addressable paths so an agent can edit
//! with structured patches instead of rewriting text.

pub mod asm;
pub mod ast;
pub mod bench_gen;
pub mod build;
pub mod check;
pub mod closure;
pub mod codegen;
pub mod defs;
pub mod diag;
mod elf;
pub mod guide;
pub mod hash;
pub mod hot;
pub mod ide;
mod inherent;
pub mod instance;
pub mod ir;
pub mod json;
mod layout;
pub mod lexer;
pub mod link;
pub mod lower;
pub mod lsp;
pub mod macros;
pub mod mcp;
mod names;
pub mod optimize;
pub mod package;
pub mod par;
pub mod parser;
pub mod patch;
mod pe;
pub mod prelude;
pub mod printer;
pub mod project;
mod projected;
pub mod repair;
pub mod runner;
pub mod serve;
pub mod session;
mod streams;
mod suggest;
pub mod template;
pub mod testing;
pub mod traits;
pub mod types;
