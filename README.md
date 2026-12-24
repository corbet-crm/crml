# crml

The library of the CRM family (the `l` letter): who your people are and when you last had contact, derived from mail, calendar and address book by fixed rules. It reads nothing and writes nothing: a source turns what it has read into an `Input`, `Book::build` answers. No model, no guessing; the same input gives the same answer in whatever order it arrives. The command line that uses it is [`crmc`](https://git.corbet.ch/corbet-crm/crmc).

## First example

```rust
use crml::{Book, Input, Mailbox, Message, Rules, RulesConfig, time};

let rules = Rules::new(&RulesConfig { own: vec!["me@example.org".into()], ..RulesConfig::default() })?;
let input = Input {
    messages: vec![Message {
        date: time::parse("2025-03-01"),
        from: vec![Mailbox::new(None, "me@example.org")],
        recipients: vec![Mailbox::new(Some("Ann Example"), "ann@example.com")],
        ..Message::default()
    }],
    ..Input::default()
};
let book = Book::build(input, &rules, time::parse("2026-01-01").unwrap());
assert_eq!(book.persons[0].name.as_deref(), Some("Ann Example"));
assert_eq!(book.persons[0].sent, 1);
# Ok::<(), crml::RulesError>(())
```

## The rules

| Rule | Detail |
|---|---|
| Who becomes a person | somebody the owner wrote to, or met in an event with both in it. Received mail alone creates nobody, but counts for a person who exists. An address book card alone is no contact |
| Own addresses | declared, with every plus form; never a person. A message from one of them, or one the source calls sent, is written by the owner |
| Not a person | role names in front of the @ (info, support, noreply, sales, ...), relay addresses of marketplaces and ticket systems, declared patterns. Built-in lists in `src/builtin.toml`, each extendable |
| Bulk mail | List-Id, List-Unsubscribe, Precedence bulk/list/junk, Auto-Submitted other than `no`: never counts as contact |
| Mass mail | a message or event with more than 20 other people creates nobody (declared: `mass`) |
| Events | cancelled, declined (by either side) and future events are no contact |
| Organisation | the registrable domain, never for private providers; its name from the address book |
| Same person | declared groups, or one address book card of a person with both addresses. The same full name on two addresses is only a suggestion |
| Names | quoted and encoded names are decoded; the address book card wins, else the most frequent spelling of the last two years, then the longest |
| Dates | a date that is missing or in the future: the contact counts, without a date |
| Twice read | mail with the same Message-ID and sender from two folders or sources is one mail |

## Build

```sh
cargo test --locked
```

## Licence

LGPL-3.0-only WITH LGPL-3.0-linking-exception. See `LICENSE`, `LICENSES/` and `REUSE.toml`.
