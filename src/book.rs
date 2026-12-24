// SPDX-FileCopyrightText: 2026 Julian Y. Richard Corbet
// SPDX-License-Identifier: LGPL-3.0-only WITH LGPL-3.0-linking-exception

//! The rules applied: from what was read to people, their contact, organisations and suggestions.

use crate::names;
use crate::rules::{Reason, Rules, normalize};
use crate::types::*;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

/// Older dates are a broken clock, not contact.
const EARLIEST: i64 = 0;
/// How far ahead of `now` a mail date may be.
const SLACK: i64 = 2 * 86_400;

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

/// One mail or event, reduced to who it is contact with.
struct Contact {
    when: Option<i64>,
    kind: Kind,
    pointer: Pointer,
    with: Vec<(String, Direction)>,
}

#[derive(Default)]
struct Join {
    index: HashMap<String, usize>,
    names: Vec<String>,
    parent: Vec<usize>,
}

impl Join {
    fn id(&mut self, address: &str) -> usize {
        if let Some(&i) = self.index.get(address) {
            return i;
        }
        let i = self.parent.len();
        self.index.insert(address.to_owned(), i);
        self.names.push(address.to_owned());
        self.parent.push(i);
        i
    }

    fn root(&mut self, mut i: usize) -> usize {
        while self.parent[i] != i {
            self.parent[i] = self.parent[self.parent[i]];
            i = self.parent[i];
        }
        i
    }

    fn join(&mut self, a: &str, b: &str) {
        let (a, b) = (self.id(a), self.id(b));
        let (a, b) = (self.root(a), self.root(b));
        self.parent[a.max(b)] = a.min(b);
    }
}

#[derive(Default)]
struct Spellings(HashMap<String, Vec<(String, Option<i64>)>>);

impl Spellings {
    fn add(&mut self, address: &str, name: Option<&str>, when: Option<i64>) {
        if let Some(name) = name.and_then(names::clean) {
            self.0
                .entry(address.to_owned())
                .or_default()
                .push((name, when));
        }
    }

    fn of<'a>(&'a self, addresses: impl IntoIterator<Item = &'a str>, now: i64) -> Option<String> {
        let all = addresses
            .into_iter()
            .filter_map(|a| self.0.get(a))
            .flatten()
            .map(|(n, w)| (n.as_str(), *w));
        names::preferred(all, now)
    }
}

/// A list id as it is compared: what stands in the angle brackets, lower case.
fn list_key(raw: &str) -> String {
    let inner = raw.rsplit_once('<').map_or(raw, |(_, rest)| {
        rest.split_once('>').map_or(rest, |(id, _)| id)
    });
    inner.trim().trim_end_matches('.').to_lowercase()
}

/// The addresses of cards of one human being. An address that cards of different names share is nobody's own.
fn carded(cards: &[Card]) -> HashSet<String> {
    let mut names: HashMap<String, BTreeSet<String>> = HashMap::new();
    for card in cards.iter().filter(|c| c.individual) {
        let name = card
            .name
            .as_deref()
            .and_then(names::clean)
            .unwrap_or_default();
        for address in card.emails.iter().filter_map(|a| normalize(a)) {
            names
                .entry(address)
                .or_default()
                .insert(name.to_lowercase());
        }
    }
    names
        .into_iter()
        .filter(|(_, names)| names.len() == 1)
        .map(|(address, _)| address)
        .collect()
}

/// The same mail read from two folders or sources is one mail.
fn merge(mut messages: Vec<Message>) -> Vec<Message> {
    messages.sort_by(|a, b| a.pointer.cmp(&b.pointer));
    let mut seen: HashMap<(String, String), usize> = HashMap::new();
    let mut out: Vec<Message> = Vec::with_capacity(messages.len());
    for m in messages {
        let key = m
            .pointer
            .message_id
            .as_deref()
            .filter(|id| !id.is_empty())
            .map(|id| {
                let from = m.from.first().and_then(|f| normalize(&f.address));
                (id.to_owned(), from.unwrap_or_default())
            });
        let Some(key) = key else {
            out.push(m);
            continue;
        };
        match seen.get(&key) {
            None => {
                seen.insert(key, out.len());
                out.push(m);
            }
            Some(&i) => {
                let kept = &mut out[i];
                kept.sent |= m.sent;
                kept.list_id = kept.list_id.take().or(m.list_id);
                kept.list_unsubscribe |= m.list_unsubscribe;
                kept.precedence = kept.precedence.take().or(m.precedence);
                kept.auto_submitted = kept.auto_submitted.take().or(m.auto_submitted);
                kept.date = match (kept.date, m.date) {
                    (Some(a), Some(b)) => Some(a.min(b)),
                    (a, b) => a.or(b),
                };
                kept.from.extend(m.from);
                kept.recipients.extend(m.recipients);
            }
        }
    }
    out
}

impl Book {
    /// `now` decides which dates are in the future and which spellings are recent.
    pub fn build(input: Input, rules: &Rules, now: i64) -> Book {
        let Input {
            messages,
            mut events,
            mut cards,
        } = input;
        let sane = |date: Option<i64>| date.filter(|d| (EARLIEST..=now + SLACK).contains(d));
        let mut spellings = Spellings::default();
        let mut creating: BTreeSet<String> = BTreeSet::new();
        let mut contacts: Vec<Contact> = Vec::new();
        let mut undeclared: BTreeSet<String> = BTreeSet::new();
        // senders nobody wrote to, kept only to suggest that they are somebody known
        let mut senders: BTreeSet<String> = BTreeSet::new();
        // of the written to and met: who a rule keeps out, and who was only among very many
        let mut kept_out: BTreeMap<String, Reason> = BTreeMap::new();
        let mut among_many: BTreeSet<String> = BTreeSet::new();
        let lists: HashSet<String> = messages
            .iter()
            .filter_map(|m| m.list_id.as_deref().map(list_key))
            .collect();
        let carded = carded(&cards);
        // the same addresses come again and again: each is judged once
        let judged: RefCell<HashMap<String, Option<Reason>>> = RefCell::default();
        let why = |address: &str| {
            if let Some(&known) = judged.borrow().get(address) {
                return known;
            }
            let reason = rules.kept_out(address, &lists, &carded);
            judged.borrow_mut().insert(address.to_owned(), reason);
            reason
        };
        let is_person = |address: &str| !rules.is_own(address) && why(address).is_none();

        for m in merge(messages) {
            let when = sane(m.date);
            let from: Vec<(String, Option<&str>)> = m
                .from
                .iter()
                .filter_map(|f| Some((normalize(&f.address)?, f.name.as_deref())))
                .collect();
            let by_owner = from.iter().any(|(a, _)| rules.is_own(a));
            let written = m.sent || by_owner;
            // what the owner wrote stays contact also when a copy came back through a list
            if if written {
                m.is_automatic()
            } else {
                m.is_bulk()
            } {
                continue;
            }
            let mut with: Vec<(String, Direction)> = Vec::new();
            if written {
                if m.sent && !by_owner {
                    undeclared.extend(from.iter().map(|(a, _)| a.clone()));
                }
                let mut others: BTreeSet<String> = BTreeSet::new();
                let mut targets: BTreeSet<String> = BTreeSet::new();
                for r in &m.recipients {
                    let Some(address) = normalize(&r.address) else {
                        continue;
                    };
                    if rules.is_own(&address) {
                        continue;
                    }
                    match why(&address) {
                        None => {
                            spellings.add(&address, r.name.as_deref(), when);
                            targets.insert(address.clone());
                        }
                        Some(reason) => {
                            kept_out.insert(address.clone(), reason);
                        }
                    }
                    others.insert(address);
                }
                if others.len() <= rules.mass {
                    creating.extend(targets.iter().cloned());
                } else {
                    among_many.extend(targets.iter().cloned());
                }
                with.extend(targets.into_iter().map(|a| (a, Direction::Sent)));
            } else {
                for (address, name) in from {
                    if is_person(&address) {
                        spellings.add(&address, name, when);
                        senders.insert(address.clone());
                        if !with.iter().any(|(a, _)| *a == address) {
                            with.push((address, Direction::Received));
                        }
                    }
                }
            }
            if !with.is_empty() {
                contacts.push(Contact {
                    when,
                    kind: Kind::Mail,
                    pointer: m.pointer,
                    with,
                });
            }
        }

        events.sort_by(|a, b| a.pointer.cmp(&b.pointer));
        let mut held: BTreeSet<(String, Option<i64>)> = BTreeSet::new();
        // a cancellation in one calendar holds for every copy of the event
        let cancelled: BTreeSet<(String, Option<i64>)> = events
            .iter()
            .filter(|e| e.cancelled)
            .filter_map(|e| Some((e.pointer.message_id.clone()?, e.start)))
            .collect();
        for e in events {
            if e.cancelled || e.start.is_some_and(|s| s > now) {
                continue;
            }
            if let Some(uid) = &e.pointer.message_id {
                let key = (uid.clone(), e.start);
                if cancelled.contains(&key) || !held.insert(key) {
                    continue;
                }
            }
            let when = sane(e.start);
            let present: Vec<(String, Option<&str>)> = e
                .participants
                .iter()
                .filter(|p| !p.declined)
                .filter_map(|p| Some((normalize(&p.mailbox.address)?, p.mailbox.name.as_deref())))
                .collect();
            if !present.iter().any(|(a, _)| rules.is_own(a)) {
                continue;
            }
            let others: BTreeSet<&String> = present
                .iter()
                .map(|(a, _)| a)
                .filter(|a| !rules.is_own(a))
                .collect();
            let mass = others.len() > rules.mass;
            let mut with: Vec<(String, Direction)> = Vec::new();
            for (address, name) in &present {
                if let Some(reason) = why(address).filter(|_| !rules.is_own(address)) {
                    kept_out.insert(address.clone(), reason);
                } else if !rules.is_own(address) && !with.iter().any(|(a, _)| a == address) {
                    spellings.add(address, *name, when);
                    if mass {
                        among_many.insert(address.clone());
                    } else {
                        creating.insert(address.clone());
                    }
                    with.push((address.clone(), Direction::Met));
                }
            }
            if !with.is_empty() {
                contacts.push(Contact {
                    when,
                    kind: Kind::Meeting,
                    pointer: e.pointer,
                    with,
                });
            }
        }

        cards.sort_by(|a, b| a.pointer.cmp(&b.pointer));
        let mut join = Join::default();
        for address in &creating {
            join.id(address);
        }
        for group in &rules.same {
            let group: Vec<&String> = group.iter().filter(|a| is_person(a)).collect();
            for a in group.iter().skip(1) {
                join.join(group[0], a);
            }
        }
        let card_addresses: Vec<Vec<String>> = cards
            .iter()
            .map(|c| {
                c.emails
                    .iter()
                    .filter_map(|a| normalize(a))
                    .filter(|a| is_person(a))
                    .collect()
            })
            .collect();
        for (card, addresses) in cards.iter().zip(&card_addresses) {
            if card.individual {
                for a in addresses.iter().skip(1) {
                    join.join(&addresses[0], a);
                }
            }
        }

        // the groups of addresses that hold somebody written to or met
        let mut groups: BTreeMap<usize, BTreeSet<String>> = BTreeMap::new();
        for i in 0..join.parent.len() {
            let root = join.root(i);
            groups
                .entry(root)
                .or_default()
                .insert(join.names[i].clone());
        }
        let mut groups: Vec<BTreeSet<String>> = groups
            .into_values()
            .filter(|g| g.iter().any(|a| creating.contains(a)))
            .collect();
        groups.sort_by(|a, b| a.first().cmp(&b.first()));
        let of_address: HashMap<&str, usize> = groups
            .iter()
            .enumerate()
            .flat_map(|(i, g)| g.iter().map(move |a| (a.as_str(), i)))
            .collect();

        let mut timelines: Vec<Vec<Interaction>> = vec![Vec::new(); groups.len()];
        let mut per_address: HashMap<&str, PersonAddress> = of_address
            .keys()
            .map(|&a| {
                let empty = PersonAddress {
                    address: a.to_owned(),
                    sent: 0,
                    received: 0,
                    meetings: 0,
                    last: None,
                };
                (a, empty)
            })
            .collect();
        for contact in contacts {
            // two addresses of one person in one mail are one contact
            let mut touched: BTreeMap<usize, (Direction, Vec<String>)> = BTreeMap::new();
            for (address, direction) in contact.with {
                let Some(&group) = of_address.get(address.as_str()) else {
                    continue;
                };
                if let Some(a) = per_address.get_mut(address.as_str()) {
                    match direction {
                        Direction::Sent => a.sent += 1,
                        Direction::Received => a.received += 1,
                        Direction::Met => a.meetings += 1,
                    }
                    a.last = a.last.max(contact.when);
                }
                touched
                    .entry(group)
                    .or_insert_with(|| (direction, Vec::new()))
                    .1
                    .push(address);
            }
            for (group, (direction, mut who)) in touched {
                who.sort();
                timelines[group].push(Interaction {
                    when: contact.when,
                    direction,
                    kind: contact.kind,
                    pointer: contact.pointer.clone(),
                    who,
                });
            }
        }

        let mut cards_of: Vec<Vec<usize>> = vec![Vec::new(); groups.len()];
        for (c, addresses) in card_addresses.iter().enumerate() {
            let owners: BTreeSet<usize> = addresses
                .iter()
                .filter_map(|a| of_address.get(a.as_str()).copied())
                .collect();
            if cards[c].individual {
                for g in owners {
                    cards_of[g].push(c);
                }
            }
        }

        let mut persons = Vec::with_capacity(groups.len());
        let mut organisation_names: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for ((group, mut timeline), own_cards) in groups.iter().zip(timelines).zip(cards_of) {
            timeline.sort_by(|a, b| {
                b.when
                    .cmp(&a.when)
                    .then_with(|| a.pointer.cmp(&b.pointer))
                    .then_with(|| a.direction.cmp(&b.direction))
            });
            let mut addresses: Vec<PersonAddress> = group
                .iter()
                .filter_map(|a| per_address.remove(a.as_str()))
                .collect();
            addresses.sort_by(|a, b| {
                let count = |x: &PersonAddress| x.sent + x.received + x.meetings;
                b.last
                    .cmp(&a.last)
                    .then_with(|| count(b).cmp(&count(a)))
                    .then_with(|| a.address.cmp(&b.address))
            });
            let mine = || own_cards.iter().map(|&c| &cards[c]);
            // the address book is kept by hand: its name wins over what headers say
            let card_name = mine()
                .filter_map(|c| c.name.as_deref().and_then(names::clean))
                .max_by(|a, b| (a.chars().count(), b).cmp(&(b.chars().count(), a)));
            let name = card_name.or_else(|| spellings.of(group.iter().map(String::as_str), now));
            let organisation = addresses
                .iter()
                .find_map(|a| rules.organisation_of(&a.address));
            if let Some(domain) = &organisation {
                let names = organisation_names.entry(domain.clone()).or_default();
                // a card names the organisation of the person, so it names this domain only if it holds an address of it
                for card in mine() {
                    let holds = card
                        .emails
                        .iter()
                        .filter_map(|a| normalize(a))
                        .any(|a| rules.organisation_of(&a).as_ref() == Some(domain));
                    if let (true, Some(org)) = (holds, &card.organisation) {
                        names.push(org.clone());
                    }
                }
            }
            let phones: BTreeSet<String> = mine().flat_map(|c| c.phones.iter().cloned()).collect();
            let dated = || timeline.iter().filter_map(|i| i.when);
            let count = |d: Direction| timeline.iter().filter(|i| i.direction == d).count();
            persons.push(Person {
                id: group.first().cloned().unwrap_or_default(),
                name,
                phones: phones.into_iter().collect(),
                title: mine().filter_map(|c| c.title.clone()).next(),
                cards: mine().map(|c| c.pointer.clone()).collect(),
                organisation,
                first: dated().min(),
                last: dated().max(),
                sent: count(Direction::Sent),
                received: count(Direction::Received),
                meetings: count(Direction::Met),
                addresses,
                timeline,
            });
        }

        let mut organisations: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for p in &persons {
            if let Some(domain) = &p.organisation {
                organisations
                    .entry(domain.clone())
                    .or_default()
                    .push(p.id.clone());
            }
        }
        let organisations = organisations
            .into_iter()
            .map(|(domain, people)| {
                let name = organisation_names
                    .get(&domain)
                    .and_then(|all| most_frequent(all));
                Organisation {
                    domain,
                    name,
                    people,
                }
            })
            .collect();

        for address in among_many {
            if !of_address.contains_key(address.as_str()) {
                kept_out.insert(address, Reason::Mass);
            }
        }
        let left_out = kept_out
            .into_iter()
            .map(|(address, reason)| LeftOut { address, reason })
            .collect();

        let suggestions = suggest(&persons, &senders, &of_address, &spellings, now);
        Book {
            persons,
            organisations,
            suggestions,
            left_out,
            undeclared_own: undeclared.into_iter().collect(),
        }
    }
}

/// The most frequent spelling, then the longest, then the first in order.
fn most_frequent(all: &[String]) -> Option<String> {
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for n in all {
        *counts.entry(n).or_default() += 1;
    }
    counts
        .into_iter()
        .rev()
        .max_by_key(|(n, c)| (*c, n.chars().count()))
        .map(|(n, _)| n.to_owned())
}

/// The same full name on two addresses that are not known to be one person.
fn suggest(
    persons: &[Person],
    senders: &BTreeSet<String>,
    of_address: &HashMap<&str, usize>,
    spellings: &Spellings,
    now: i64,
) -> Vec<Suggestion> {
    let mut by_name: BTreeMap<String, (String, BTreeSet<String>)> = BTreeMap::new();
    for p in persons {
        let Some(name) = &p.name else { continue };
        // the name of the person and the preferred spelling on each address
        let spelled = p
            .addresses
            .iter()
            .filter_map(|a| spellings.of([a.address.as_str()], now));
        let keys: BTreeSet<String> = spelled
            .chain([name.clone()])
            .filter_map(|n| names::full_name_key(&n))
            .collect();
        for key in keys {
            let entry = by_name
                .entry(key)
                .or_insert_with(|| (name.clone(), BTreeSet::new()));
            entry.1.insert(p.id.clone());
        }
    }
    for address in senders
        .iter()
        .filter(|a| !of_address.contains_key(a.as_str()))
    {
        let Some(name) = spellings.of([address.as_str()], now) else {
            continue;
        };
        if let Some(entry) = names::full_name_key(&name).and_then(|k| by_name.get_mut(&k)) {
            entry.1.insert(address.clone());
        }
    }
    by_name
        .into_values()
        .filter(|(_, addresses)| addresses.len() > 1)
        .map(|(name, addresses)| Suggestion {
            name,
            addresses: addresses.into_iter().collect(),
            reason: "the same full name on different addresses",
        })
        .collect()
}
