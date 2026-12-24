// SPDX-FileCopyrightText: 2026 Julian Y. Richard Corbet
// SPDX-License-Identifier: LGPL-3.0-only WITH LGPL-3.0-linking-exception

//! What a [`crate::Book`] holds.

use crate::rules::Reason;
use crate::types::{Interaction, Pointer};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PersonAddress {
    pub address: String,
    pub sent: usize,
    pub received: usize,
    pub meetings: usize,
    pub last: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Person {
    /// The first of the person's addresses in alphabetic order.
    pub id: String,
    pub name: Option<String>,
    /// The most recently used first.
    pub addresses: Vec<PersonAddress>,
    pub phones: Vec<String>,
    pub title: Option<String>,
    pub cards: Vec<Pointer>,
    /// The registrable domain of the organisation.
    pub organisation: Option<String>,
    pub first: Option<i64>,
    pub last: Option<i64>,
    pub sent: usize,
    pub received: usize,
    pub meetings: usize,
    /// Newest first; what has no date comes last.
    pub timeline: Vec<Interaction>,
}

impl Person {
    pub fn contacts(&self) -> usize {
        self.sent + self.received + self.meetings
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Organisation {
    pub domain: String,
    /// From the address book, when a card of one of its people names it.
    pub name: Option<String>,
    /// Ids of people.
    pub people: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Suggestion {
    pub name: String,
    /// One address of each person or lone sender carrying that name.
    pub addresses: Vec<String>,
    pub reason: &'static str,
}

/// An address the owner wrote to or met that a rule keeps from being a person.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeftOut {
    pub address: String,
    pub reason: Reason,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Book {
    /// In the order of their ids.
    pub persons: Vec<Person>,
    pub organisations: Vec<Organisation>,
    pub suggestions: Vec<Suggestion>,
    /// In the order of the addresses.
    pub left_out: Vec<LeftOut>,
    /// Addresses that sent mail a source calls sent, but that are not declared as own.
    pub undeclared_own: Vec<String>,
}
