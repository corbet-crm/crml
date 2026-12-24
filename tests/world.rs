// SPDX-FileCopyrightText: 2026 Julian Y. Richard Corbet
// SPDX-License-Identifier: LGPL-3.0-only WITH LGPL-3.0-linking-exception

//! A made-up world of sixty people, and the promise that the order of the input changes nothing.

use crml::*;

const FIRST: [&str; 10] = [
    "Ada", "Ben", "Cleo", "Dan", "Eva", "Finn", "Gina", "Hugo", "Ida", "Jan",
];
const LAST: [&str; 6] = ["Adler", "Berg", "Cole", "Dorn", "Egger", "Frei"];
const DOMAINS: [&str; 4] = [
    "acme.example",
    "globex.example",
    "initech.example",
    "gmail.com",
];

fn address(i: usize) -> String {
    format!("{}.{}@{}", FIRST[i % 10], LAST[i / 10], DOMAINS[i % 4]).to_lowercase()
}

fn world() -> Input {
    let start = time::parse("2022-01-01").unwrap();
    let mut input = Input::default();
    let mut n = 0;
    let mut push = |input: &mut Input, day: usize, from: Mailbox, to: Vec<Mailbox>| {
        n += 1;
        input.messages.push(Message {
            pointer: Pointer {
                source: "mail".into(),
                id: format!("{n:05}"),
                message_id: Some(format!("{n}@example.org")),
            },
            date: Some(start + day as i64 * 86_400),
            from: vec![from],
            recipients: to,
            ..Message::default()
        });
    };
    let me = || Mailbox::new(Some("Me Myself"), "me@example.org");
    for i in 0..60 {
        let name = format!("{} {}", FIRST[i % 10], LAST[i / 10]);
        let them = || Mailbox::new(Some(&name), &address(i));
        for k in 0..(1 + i % 5) {
            push(&mut input, i * 20 + k, me(), vec![them()]);
            if i % 2 == 0 {
                push(&mut input, i * 20 + k + 1, them(), vec![me()]);
            }
        }
        if i % 7 == 0 {
            input.events.push(Event {
                pointer: Pointer {
                    source: "cal".into(),
                    id: format!("e{i}"),
                    message_id: Some(format!("e{i}")),
                },
                start: Some(start + 1300 * 86_400 + i as i64),
                participants: vec![
                    Participant {
                        mailbox: me(),
                        declined: false,
                        unanswered: false,
                    },
                    Participant {
                        mailbox: them(),
                        declined: false,
                        unanswered: false,
                    },
                ],
                cancelled: false,
            });
        }
        if i % 9 == 0 {
            input.cards.push(Card {
                pointer: Pointer {
                    source: "book".into(),
                    id: format!("c{i}"),
                    message_id: None,
                },
                individual: true,
                name: Some(name.clone()),
                emails: vec![address(i), format!("private{i}@gmx.de")],
                organisation: Some("Acme".into()),
                ..Card::default()
            });
        }
    }
    for i in 0..300 {
        let shop = Mailbox::new(Some("Some Shop"), &format!("offer{i}@shop.example"));
        push(&mut input, i, shop, vec![me()]);
    }
    input
}

fn shuffle<T>(list: &mut [T], mut seed: u64) {
    for i in (1..list.len()).rev() {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        list.swap(i, (seed >> 33) as usize % (i + 1));
    }
}

#[test]
fn sixty_people_in_any_order() {
    let rules = Rules::new(&RulesConfig {
        own: vec!["me@example.org".into()],
        ..RulesConfig::default()
    })
    .unwrap();
    let now = time::parse("2026-06-01").unwrap();
    let book = Book::build(world(), &rules, now);
    assert_eq!(book.persons.len(), 60);
    assert_eq!(book.organisations.len(), 3);
    assert!(book.suggestions.is_empty());
    assert_eq!(
        book.organisations
            .iter()
            .map(|o| o.people.len())
            .sum::<usize>(),
        45
    );
    for seed in 1..20 {
        let mut input = world();
        shuffle(&mut input.messages, seed);
        shuffle(&mut input.events, seed);
        shuffle(&mut input.cards, seed);
        assert_eq!(Book::build(input, &rules, now), book, "seed {seed}");
    }
}
