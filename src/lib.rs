//! Graft: an AI-first systems language, milestone 1.
//!
//! Pipeline: text -> lexer -> parser -> uniform tree -> checker / codegen / printer.
//! The tree has stable content hashes and addressable paths so an agent can edit
//! with structured patches instead of rewriting text.

pub mod asm;
pub mod ast;
pub mod bench_gen;
pub mod builtins;
pub mod check;
mod check_aggregate;
mod check_struct;
pub mod codegen;
pub mod diag;
mod elf;
pub mod hash;
pub mod ide;
pub mod ir;
pub mod json;
pub mod lexer;
pub mod link;
pub mod lower;
pub mod optimize;
pub mod ownership;
pub mod par;
pub mod parser;
pub mod patch;
mod pe;
pub mod prelude;
pub mod printer;
pub mod project;
pub mod runner;
pub mod serve;
pub mod session;
mod suggest;
pub mod types;
