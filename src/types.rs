// SPDX-FileCopyrightText: 2026 Julian Y. Richard Corbet
// SPDX-License-Identifier: LGPL-3.0-only WITH LGPL-3.0-linking-exception

//! What a source hands in. The shapes follow JSContact (RFC 9553) where it has one.

/// A name and an address as a header or an event writes them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mailbox {
    pub name: Option<String>,
    pub address: String,
}

impl Mailbox {
    pub fn new(name: Option<&str>, address: &str) -> Mailbox {
        Mailbox {
            name: name.map(str::to_owned),
            address: address.to_owned(),
        }
    }
}

/// Where a thing was read, so that it can be found again.
#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Pointer {
    /// The configured name of the source.
    pub source: String,
    /// The id inside that source.
    pub id: String,
    /// The Message-ID of a mail, the UID of an event or card.
    pub message_id: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct Message {
    pub pointer: Pointer,
    /// Seconds since 1970; `None` when the source has no usable date.
    pub date: Option<i64>,
    pub from: Vec<Mailbox>,
    /// To, Cc and Bcc.
    pub recipients: Vec<Mailbox>,
    /// The source says the owner wrote it. A message from a declared own address counts as written too.
    pub sent: bool,
    /// The `List-Id` header, with or without its angle brackets.
    pub list_id: Option<String>,
    pub list_unsubscribe: bool,
    pub precedence: Option<String>,
    pub auto_submitted: Option<String>,
}

impl Message {
    /// Mail that says it went to many or was written by a machine.
    pub fn is_bulk(&self) -> bool {
        let word = |v: &Option<String>| v.as_deref().map(|v| v.trim().to_ascii_lowercase());
        self.list_id.is_some()
            || self.list_unsubscribe
            || matches!(
                word(&self.precedence).as_deref(),
                Some("bulk" | "list" | "junk")
            )
            || self.is_automatic()
    }

    /// Mail that says a machine wrote it.
    pub fn is_automatic(&self) -> bool {
        self.auto_submitted.as_deref().is_some_and(|v| {
            let v = v.trim().to_ascii_lowercase();
            !v.is_empty() && !v.starts_with("no")
        })
    }
}

#[derive(Debug, Clone, Default)]
pub struct Participant {
    pub mailbox: Mailbox,
    pub declined: bool,
    /// Invited and has said neither yes nor maybe; an invitation that keeps no answer counts as not answered.
    /// Never set for the organiser, nor where the event names none. It matters for the owner only: a guest of
    /// the owner who has not answered is still met.
    pub unanswered: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Event {
    pub pointer: Pointer,
    pub start: Option<i64>,
    /// Everybody in the event, the organiser and the owner included.
    pub participants: Vec<Participant>,
    pub cancelled: bool,
}

/// An address book card.
#[derive(Debug, Clone, Default)]
pub struct Card {
    pub pointer: Pointer,
    /// A card of one human being (JSContact kind `individual`, the default); only these join addresses.
    pub individual: bool,
    pub name: Option<String>,
    pub emails: Vec<String>,
    pub phones: Vec<String>,
    pub organisation: Option<String>,
    pub title: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct Input {
    pub messages: Vec<Message>,
    pub events: Vec<Event>,
    pub cards: Vec<Card>,
}

impl Input {
    pub fn extend(&mut self, other: Input) {
        self.messages.extend(other.messages);
        self.events.extend(other.events);
        self.cards.extend(other.cards);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Direction {
    /// The owner wrote to the person.
    Sent,
    /// The person wrote.
    Received,
    /// Both were in an event.
    Met,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Mail,
    Meeting,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Interaction {
    pub when: Option<i64>,
    pub direction: Direction,
    pub kind: Kind,
    pub pointer: Pointer,
    /// The person's addresses that took part.
    pub who: Vec<String>,
}
