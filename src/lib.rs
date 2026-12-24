// SPDX-FileCopyrightText: 2026 Julian Y. Richard Corbet
// SPDX-License-Identifier: LGPL-3.0-only WITH LGPL-3.0-linking-exception

//! Who the owner's people are and when there was last contact, derived from mail, events and address book
//! cards by fixed rules. No input, no output, nothing stored: a source turns what it reads into an [`Input`],
//! [`Book::build`] answers. The same input gives the same book, in whatever order it arrives.

#![forbid(unsafe_code)]

mod answers;
mod book;
pub mod names;
mod rules;
pub mod time;
mod types;

pub use answers::{Book, LeftOut, Organisation, Person, PersonAddress, Suggestion};
pub use rules::{Reason, Rules, RulesConfig, RulesError};
pub use types::*;

/// The example of the README is a test.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct Readme;
