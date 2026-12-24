// SPDX-FileCopyrightText: 2026 Julian Y. Richard Corbet
// SPDX-License-Identifier: LGPL-3.0-only WITH LGPL-3.0-linking-exception

//! The fixed rules: whose address is the owner's, which is no person, which domain names no organisation.

use serde::Deserialize;
use std::collections::{BTreeSet, HashSet};

const BUILTIN: &str = include_str!("builtin.toml");

/// How many people a message or event may have and still create somebody.
pub const MASS: usize = 20;

/// The declared part, as it stands in a configuration file. Every list adds to the built-in one.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RulesConfig {
    /// The owner's addresses. A plus part is implied.
    pub own: Vec<String>,
    /// Groups of addresses that are one person.
    pub same: Vec<Vec<String>>,
    pub roles: Vec<String>,
    pub relays: Vec<String>,
    /// Addresses that are persons whatever the lists say.
    pub people: Vec<String>,
    /// Further addresses that are no person (`*` allowed).
    pub not_people: Vec<String>,
    pub private_providers: Vec<String>,
    /// A message or event with more people than this creates nobody (20).
    pub mass: Option<usize>,
}

#[derive(Deserialize)]
struct Lists {
    roles: Vec<String>,
    relays: Vec<String>,
    private_providers: Vec<String>,
}

#[derive(Debug)]
pub struct RulesError(&'static str);

impl std::fmt::Display for RulesError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0)
    }
}

impl std::error::Error for RulesError {}

/// The rule that kept an address from being a person.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Reason {
    /// The address of a mailing list.
    List,
    /// A function in front of the @.
    Role,
    /// An address that passes mail on for somebody else.
    Relay,
    /// Declared as no person.
    Pattern,
    /// Only ever among more people than the limit.
    Mass,
}

#[derive(Debug, Clone)]
pub struct Rules {
    own: BTreeSet<String>,
    pub(crate) same: Vec<Vec<String>>,
    people: BTreeSet<String>,
    builtin_roles: Vec<String>,
    builtin_relays: Vec<String>,
    roles: Vec<String>,
    relays: Vec<String>,
    patterns: Vec<String>,
    providers: BTreeSet<String>,
    pub(crate) mass: usize,
}

/// An address as the rules compare it: lower case, no brackets or spaces. `None` for what is no address.
pub fn normalize(address: &str) -> Option<String> {
    let a = address
        .trim()
        .trim_start_matches('<')
        .trim_end_matches('>')
        .trim_end_matches('.')
        .to_lowercase();
    let (local, domain) = a.rsplit_once('@')?;
    (!local.is_empty() && !domain.is_empty() && !a.contains(char::is_whitespace)).then_some(a)
}

/// The address without its plus part.
fn base(address: &str) -> String {
    match address.rsplit_once('@') {
        Some((local, domain)) => {
            let local = local.split_once('+').map_or(local, |(l, _)| l);
            format!("{local}@{domain}")
        }
        None => address.to_owned(),
    }
}

/// Matches `text` against a pattern in which `*` stands for any run of characters.
fn matches(pattern: &str, text: &str) -> bool {
    let (p, t) = (pattern.as_bytes(), text.as_bytes());
    let (mut i, mut j, mut star) = (0, 0, None);
    while j < t.len() {
        if i < p.len() && p[i] == b'*' {
            star = Some((i, j));
            i += 1;
        } else if i < p.len() && p[i] == t[j] {
            i += 1;
            j += 1;
        } else if let Some((s, from)) = star {
            i = s + 1;
            j = from + 1;
            star = Some((s, j));
        } else {
            return false;
        }
    }
    p[i..].iter().all(|&c| c == b'*')
}

impl Rules {
    pub fn new(config: &RulesConfig) -> Result<Rules, RulesError> {
        let lists: Lists =
            toml::from_str(BUILTIN).map_err(|_| RulesError("the built-in lists are broken"))?;
        let lower = |v: &[String]| {
            v.iter()
                .map(|s| s.trim().to_lowercase())
                .collect::<Vec<_>>()
        };
        let address = |a: &String| {
            normalize(a).ok_or(RulesError(
                "a declared address (own, same or people) is not an address",
            ))
        };
        let mut own = BTreeSet::new();
        for a in &config.own {
            own.insert(base(&address(a)?));
        }
        let same = config
            .same
            .iter()
            .map(|g| g.iter().map(address).collect::<Result<Vec<_>, _>>())
            .collect::<Result<Vec<_>, _>>()?;
        let mut people = BTreeSet::new();
        for a in &config.people {
            people.insert(base(&address(a)?));
        }
        let mut providers: BTreeSet<String> = lists.private_providers.into_iter().collect();
        providers.extend(lower(&config.private_providers));
        Ok(Rules {
            own,
            same,
            people,
            builtin_roles: lists.roles,
            builtin_relays: lists.relays,
            roles: lower(&config.roles),
            relays: lower(&config.relays),
            patterns: lower(&config.not_people),
            providers,
            mass: config.mass.unwrap_or(MASS),
        })
    }

    /// Takes a normalized address.
    pub fn is_own(&self, address: &str) -> bool {
        self.own.contains(&base(address))
    }

    /// Why an address that is not the owner's is no person, `None` when it is one. `lists` are the list ids
    /// seen, `carded` the addresses one human being has on an address book card: such a card goes before the
    /// list ids and the built-in lists, not before what the configuration declares. Takes normalized values.
    pub(crate) fn kept_out(
        &self,
        address: &str,
        lists: &HashSet<String>,
        carded: &HashSet<String>,
    ) -> Option<Reason> {
        if self.people.contains(&base(address)) {
            return None;
        }
        let Some((local, domain)) = address.rsplit_once('@') else {
            return Some(Reason::Pattern);
        };
        let local = local.split_once('+').map_or(local, |(l, _)| l);
        let role = |list: &[String]| list.iter().any(|p| matches(p, local));
        let whole = |list: &[String]| list.iter().any(|p| matches(p, address));
        if !carded.contains(address) && lists.contains(&format!("{local}.{domain}")) {
            Some(Reason::List)
        } else if role(&self.roles) {
            Some(Reason::Role)
        } else if whole(&self.relays) {
            Some(Reason::Relay)
        } else if whole(&self.patterns) {
            Some(Reason::Pattern)
        } else if carded.contains(address) {
            None
        } else if role(&self.builtin_roles) {
            Some(Reason::Role)
        } else if whole(&self.builtin_relays) {
            Some(Reason::Relay)
        } else {
            None
        }
    }

    /// The registrable domain of an address, unless it is a private provider's.
    pub fn organisation_of(&self, address: &str) -> Option<String> {
        let (_, domain) = address.rsplit_once('@')?;
        let registrable = psl::domain_str(domain)?;
        (!self.providers.contains(registrable) && !self.providers.contains(domain))
            .then(|| registrable.to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_star_stands_for_any_run() {
        assert!(matches("*@marketplace.amazon.*", "x@marketplace.amazon.de"));
        assert!(matches("reply+*@*", "reply+abc@example.org"));
        assert!(matches("*-noreply", "shop-noreply"));
        assert!(!matches("info", "infos"));
        assert!(!matches("*@ricardo.ch", "a@ricardo.ch.example.org"));
    }
}
