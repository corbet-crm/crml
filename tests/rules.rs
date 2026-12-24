// SPDX-FileCopyrightText: 2026 Julian Y. Richard Corbet
// SPDX-License-Identifier: LGPL-3.0-only WITH LGPL-3.0-linking-exception

//! One test for every rule and every trap.

use crml::*;

fn now() -> i64 {
    time::parse("2026-06-01").unwrap()
}

fn config() -> RulesConfig {
    RulesConfig {
        own: vec!["Me@example.org".into(), "owner@example.net".into()],
        ..RulesConfig::default()
    }
}

fn book(config: RulesConfig, input: Input) -> Book {
    Book::build(input, &Rules::new(&config).unwrap(), now())
}

fn boxes(list: &[&str]) -> Vec<Mailbox> {
    list.iter().map(|a| Mailbox::new(None, a)).collect()
}

fn mail(id: &str, date: &str, from: &str, to: &[&str]) -> Message {
    Message {
        pointer: Pointer {
            source: "s".into(),
            id: id.into(),
            message_id: Some(format!("{id}@example.org")),
        },
        date: time::parse(date),
        from: boxes(&[from]),
        recipients: boxes(to),
        ..Message::default()
    }
}

fn sent(id: &str, date: &str, to: &[&str]) -> Message {
    mail(id, date, "me@example.org", to)
}

fn event(id: &str, date: &str, who: &[&str]) -> Event {
    Event {
        pointer: Pointer {
            source: "c".into(),
            id: id.into(),
            message_id: Some(format!("uid-{id}")),
        },
        start: time::parse(date),
        participants: who
            .iter()
            .map(|a| Participant {
                mailbox: Mailbox::new(None, a),
                declined: false,
                unanswered: false,
            })
            .collect(),
        cancelled: false,
    }
}

fn card(id: &str, name: &str, emails: &[&str]) -> Card {
    Card {
        pointer: Pointer {
            source: "a".into(),
            id: id.into(),
            message_id: None,
        },
        individual: true,
        name: Some(name.into()),
        emails: emails.iter().map(|e| (*e).into()).collect(),
        ..Card::default()
    }
}

fn mails(messages: Vec<Message>) -> Input {
    Input {
        messages,
        ..Input::default()
    }
}

fn ids(book: &Book) -> Vec<&str> {
    book.persons.iter().map(|p| p.id.as_str()).collect()
}

#[test]
fn received_mail_alone_creates_nobody_but_counts_for_a_person_who_exists() {
    let b = book(
        config(),
        mails(vec![
            mail(
                "1",
                "2025-01-01",
                "stranger@example.com",
                &["me@example.org"],
            ),
            mail("2", "2025-01-02", "ann@example.com", &["me@example.org"]),
            sent("3", "2025-01-03", &["ann@example.com"]),
        ]),
    );
    assert_eq!(ids(&b), ["ann@example.com"]);
    let ann = &b.persons[0];
    assert_eq!((ann.sent, ann.received), (1, 1));
    assert_eq!(ann.first, time::parse("2025-01-02"));
    assert_eq!(ann.last, time::parse("2025-01-03"));
}

#[test]
fn the_owner_is_never_a_person_in_any_spelling() {
    let b = book(
        config(),
        mails(vec![
            sent(
                "1",
                "2025-01-01",
                &[
                    "me@example.org",
                    "ME+notes@Example.org",
                    "owner+x@example.net",
                    "bo@example.com",
                ],
            ),
            mail(
                "2",
                "2025-01-02",
                "me+list@example.org",
                &["me@example.org"],
            ),
        ]),
    );
    assert_eq!(ids(&b), ["bo@example.com"]);
}

#[test]
fn a_meeting_creates_a_person_only_with_both_in_it_and_taking_place() {
    let mut cancelled = event("2", "2025-02-02", &["me@example.org", "cy@example.com"]);
    cancelled.cancelled = true;
    let mut declined = event("3", "2025-02-03", &["me@example.org", "di@example.com"]);
    declined.participants[1].declined = true;
    let mut not_going = event("4", "2025-02-04", &["me@example.org", "ed@example.com"]);
    not_going.participants[0].declined = true;
    let input = Input {
        events: vec![
            event("1", "2025-02-01", &["Me+cal@example.org", "bo@example.com"]),
            cancelled,
            declined,
            not_going,
            event("5", "2025-02-05", &["fay@example.com", "gil@example.com"]),
            event("6", "2027-01-01", &["me@example.org", "hal@example.com"]),
        ],
        ..Input::default()
    };
    let b = book(config(), input);
    assert_eq!(ids(&b), ["bo@example.com"]);
    assert_eq!(b.persons[0].meetings, 1);
}

#[test]
fn roles_relays_and_declared_patterns_are_no_persons() {
    let mut c = config();
    c.not_people = vec!["*@robots.example.com".into()];
    c.roles = vec!["frontdesk".into()];
    let b = book(
        c,
        mails(vec![sent(
            "1",
            "2025-01-01",
            &[
                "info@example.com",
                "Support+42@example.com",
                "noreply@example.com",
                "shop-noreply@example.com",
                "abc123@marketplace.amazon.de",
                "reply+xyz@reply.github.com",
                "a@robots.example.com",
                "frontdesk@example.com",
                "infos.smith@example.com",
            ],
        )]),
    );
    assert_eq!(ids(&b), ["infos.smith@example.com"]);
}

#[test]
fn office_words_keep_offices_out_and_surnames_in() {
    let offices = [
        "vorstand",
        "kanzlei",
        "kanzlei-mueller",
        "zahnarztpraxis",
        "praxis.berg",
        "mailings",
        "chor-request",
        "webshop",
        "kinderbetreuung",
        "infozentrum",
        "verein-admin",
        "das.sekretariat",
        "unser-hochschulteam",
        "max-planck-institut",
    ];
    let people = [
        "j.kanzleiter",
        "kanzleiter",
        "kanzler",
        "anna.vorstandt",
        "admiraal",
        "eve.request",
        "bo.instituto",
    ];
    let all: Vec<String> = offices
        .iter()
        .chain(&people)
        .map(|local| format!("{local}@example.com"))
        .collect();
    let all: Vec<&str> = all.iter().map(String::as_str).collect();
    let messages = all
        .chunks(10)
        .enumerate()
        .map(|(i, some)| sent(&i.to_string(), "2025-01-01", some))
        .collect();
    let b = book(config(), mails(messages));
    let mut expected: Vec<String> = people.iter().map(|p| format!("{p}@example.com")).collect();
    expected.sort();
    let mut found = ids(&b);
    found.sort();
    assert_eq!(found, expected);
}

#[test]
fn an_address_on_the_cards_of_two_people_joins_nobody() {
    let mut a = card("1", "Ada Berg", &["ada@example.com", "house@example.com"]);
    let mut b = card("2", "Bo Berg", &["bo@example.com", "house@example.com"]);
    a.phones = vec!["1".into()];
    b.phones = vec!["2".into()];
    // the same person written the other way round, and a card without a name, share nothing with anybody
    let c = card("3", "Cy Dahl", &["cy@example.com", "cy@example.net"]);
    let d = card("4", "Dahl, Cy", &["cy@example.net"]);
    let mut unnamed = card("5", "", &["cy@example.com"]);
    unnamed.name = None;
    let input = Input {
        messages: vec![sent(
            "1",
            "2025-01-01",
            &[
                "ada@example.com",
                "bo@example.com",
                "house@example.com",
                "cy@example.com",
                "cy@example.net",
            ],
        )],
        cards: vec![a, b, c, d, unnamed],
        ..Input::default()
    };
    let book = book(config(), input);
    assert_eq!(
        ids(&book),
        [
            "ada@example.com",
            "bo@example.com",
            "cy@example.com",
            "house@example.com"
        ]
    );
    let phones: Vec<usize> = book.persons.iter().map(|p| p.phones.len()).collect();
    assert_eq!(phones, [1, 1, 0, 0]);
    assert_eq!(book.persons[3].name, None);
}

#[test]
fn a_card_goes_before_a_list_id() {
    let mut claimed = mail("2", "2025-01-02", "x@example.net", &["me@example.org"]);
    claimed.list_id = Some("<ann.example.com>".into());
    let input = Input {
        messages: vec![sent("1", "2025-01-01", &["ann@example.com"]), claimed],
        cards: vec![card("1", "Ann Example", &["ann@example.com"])],
        ..Input::default()
    };
    assert_eq!(ids(&book(config(), input)), ["ann@example.com"]);
}

#[test]
fn a_meeting_needs_the_owners_yes_and_a_copy_without_contact_holds_nothing() {
    let who = ["me@example.org", "eve@example.com"];
    let mut unanswered = event("1", "2025-02-01", &who);
    unanswered.participants[0].unanswered = true;
    let stranger = book(
        config(),
        Input {
            events: vec![unanswered.clone()],
            ..Input::default()
        },
    );
    assert!(stranger.persons.is_empty());
    // a guest who has not answered the owner is met all the same
    let mut guest = event("2", "2025-02-02", &who);
    guest.participants[1].unanswered = true;
    // the same event in another calendar, where the owner said yes
    let mut accepted = event("3", "2025-02-01", &who);
    accepted.pointer.message_id = unanswered.pointer.message_id.clone();
    // and a copy without the other one, read first, hides nobody
    let mut alone = event("0", "2025-02-01", &["me@example.org"]);
    alone.pointer.message_id = unanswered.pointer.message_id.clone();
    let b = book(
        config(),
        Input {
            events: vec![alone, unanswered, guest, accepted],
            ..Input::default()
        },
    );
    assert_eq!(b.persons[0].meetings, 2);
}

#[test]
fn names_are_cut_and_lose_what_cannot_be_seen() {
    let hidden = "A\u{202e}n\u{200b}n\u{e0041}\u{2066} Example\u{feff}";
    assert_eq!(names::clean(hidden).as_deref(), Some("Ann Example"));
    let long = "x".repeat(100_000);
    assert_eq!(names::clean(&long).map(|n| n.len()), Some(500));
    assert_eq!(names::clean("\u{200b}\u{202e}"), None);
}

#[test]
fn bulk_mail_is_no_contact() {
    let base = |id: &str| mail(id, "2025-01-01", "ann@example.com", &["me@example.org"]);
    let mut list = base("1");
    list.list_id = Some("news.example.com".into());
    let mut unsubscribe = base("2");
    unsubscribe.list_unsubscribe = true;
    let mut precedence = base("3");
    precedence.precedence = Some("Junk".into());
    let mut auto = sent("4", "2025-01-01", &["ann@example.com"]);
    auto.auto_submitted = Some("auto-replied".into());
    let mut by_hand = sent("5", "2025-03-01", &["ann@example.com"]);
    by_hand.auto_submitted = Some("no".into());
    by_hand.precedence = Some("first-class".into());
    let b = book(
        config(),
        mails(vec![list, unsubscribe, precedence, auto, by_hand]),
    );
    assert_eq!((b.persons[0].sent, b.persons[0].received), (1, 0));
    assert_eq!(b.persons[0].first, time::parse("2025-03-01"));
}

#[test]
fn mail_to_more_than_twenty_creates_nobody_but_counts() {
    let many: Vec<String> = (0..21).map(|i| format!("p{i}@example.com")).collect();
    let many: Vec<&str> = many.iter().map(String::as_str).collect();
    let mass = sent("1", "2025-01-01", &many);
    assert!(book(config(), mails(vec![mass.clone()])).persons.is_empty());
    assert_eq!(
        book(config(), mails(vec![sent("2", "2025-01-01", &many[..20])]))
            .persons
            .len(),
        20
    );
    let b = book(
        config(),
        mails(vec![mass, sent("3", "2025-02-01", &["p1@example.com"])]),
    );
    assert_eq!(ids(&b), ["p1@example.com"]);
    assert_eq!(b.persons[0].sent, 2);
    let mut c = config();
    c.mass = Some(1);
    assert!(
        book(c, mails(vec![sent("4", "2025-01-01", &many[..2])]))
            .persons
            .is_empty()
    );
}

#[test]
fn organisations_come_from_the_registrable_domain_and_never_from_a_provider() {
    let mut c = config();
    c.private_providers = vec!["mail.example".into()];
    let mut work = card("1", "Ann", &["ann@sales.example.co.uk"]);
    work.organisation = Some("Example Ltd".into());
    let mut input = mails(vec![sent(
        "1",
        "2025-01-01",
        &[
            "ann@sales.example.co.uk",
            "bo@example.co.uk",
            "cy@gmail.com",
            "di@mail.example",
        ],
    )]);
    input.cards = vec![work];
    let b = book(c, input);
    assert_eq!(b.organisations.len(), 1);
    assert_eq!(b.organisations[0].domain, "example.co.uk");
    assert_eq!(b.organisations[0].name.as_deref(), Some("Example Ltd"));
    assert_eq!(
        b.organisations[0].people,
        ["ann@sales.example.co.uk", "bo@example.co.uk"]
    );
}

#[test]
fn declared_pairs_and_one_card_make_one_person_with_three_addresses() {
    let mut c = config();
    c.same = vec![vec!["jo@example.com".into(), "JO@example.net".into()]];
    let mut input = mails(vec![
        sent("1", "2025-01-01", &["jo@example.com", "jo@example.net"]),
        mail("2", "2025-04-01", "jo@old.example", &["me@example.org"]),
    ]);
    input.cards = vec![card("1", "Jo Long", &["jo@example.net", "jo@old.example"])];
    let b = book(c, input);
    assert_eq!(b.persons.len(), 1);
    let jo = &b.persons[0];
    assert_eq!(jo.name.as_deref(), Some("Jo Long"));
    let addresses: Vec<&str> = jo.addresses.iter().map(|a| a.address.as_str()).collect();
    assert_eq!(
        addresses,
        ["jo@old.example", "jo@example.com", "jo@example.net"]
    );
    // one mail to two of the addresses is one contact
    assert_eq!((jo.sent, jo.received), (1, 1));
    assert_eq!(jo.timeline[1].who, ["jo@example.com", "jo@example.net"]);
}

#[test]
fn a_group_card_joins_nothing_and_a_card_alone_is_no_contact() {
    let mut group = card("1", "Board", &["ann@example.com", "bo@example.com"]);
    group.individual = false;
    let mut input = mails(vec![sent(
        "1",
        "2025-01-01",
        &["ann@example.com", "bo@example.com"],
    )]);
    input.cards = vec![group, card("2", "Nobody Yet", &["new@example.com"])];
    assert_eq!(
        ids(&book(config(), input)),
        ["ann@example.com", "bo@example.com"]
    );
}

#[test]
fn the_same_full_name_is_only_a_suggestion() {
    let named = |id: &str, from: &str, name: &str| {
        let mut m = mail(id, "2025-01-01", from, &["me@example.org"]);
        m.from[0].name = Some(name.into());
        m
    };
    let mut to_two = sent("1", "2025-01-01", &[]);
    to_two.recipients = vec![
        Mailbox::new(Some("Sam Park"), "sam@example.com"),
        Mailbox::new(Some("\"Park, Sam\""), "sam.park@example.net"),
        Mailbox::new(Some("Kim"), "kim@example.com"),
        Mailbox::new(Some("Kim"), "kim@example.net"),
    ];
    let b = book(
        config(),
        mails(vec![
            to_two,
            named("2", "s.park@example.org.test", "sam  park"),
            named("3", "x@example.com", "Other One"),
        ]),
    );
    assert_eq!(b.persons.len(), 4, "two people with one name stay two");
    assert_eq!(b.suggestions.len(), 1);
    assert_eq!(
        b.suggestions[0].addresses,
        [
            "s.park@example.org.test",
            "sam.park@example.net",
            "sam@example.com"
        ]
    );
}

#[test]
fn addresses_compare_without_case_and_a_broken_date_still_counts() {
    let mut broken = sent("2", "not a date", &["ANN@Example.com"]);
    broken.date = None;
    let future = sent("3", "2090-01-01", &["ann@example.com"]);
    let mut c = config();
    c.own = vec!["ME@EXAMPLE.ORG".into()];
    let b = book(
        c,
        mails(vec![
            sent("1", "2025-01-01", &["Ann@EXAMPLE.com"]),
            broken,
            future,
        ]),
    );
    let ann = &b.persons[0];
    assert_eq!(ann.sent, 3);
    assert_eq!(ann.first, ann.last);
    assert_eq!(ann.last, time::parse("2025-01-01"));
    assert_eq!(ann.timeline[0].when, time::parse("2025-01-01"));
    assert_eq!(ann.timeline[2].when, None);
}

#[test]
fn one_mail_read_twice_is_one_contact() {
    let mut copy = sent("9", "2025-01-01", &["ann@example.com"]);
    copy.pointer = Pointer {
        source: "other".into(),
        id: "x".into(),
        message_id: Some("1@example.org".into()),
    };
    let b = book(
        config(),
        mails(vec![copy, sent("1", "2025-01-01", &["ann@example.com"])]),
    );
    assert_eq!(b.persons[0].sent, 1);
    assert_eq!(b.persons[0].timeline[0].pointer.source, "other");
}

#[test]
fn a_sent_folder_from_an_undeclared_address_is_reported() {
    let mut m = mail("1", "2025-01-01", "alias@example.org", &["ann@example.com"]);
    m.sent = true;
    let b = book(config(), mails(vec![m]));
    assert_eq!(b.undeclared_own, ["alias@example.org"]);
    assert_eq!(b.persons[0].sent, 1);
}

#[test]
fn a_declared_entry_that_is_no_address_is_refused_without_echoing_it() {
    let mut c = config();
    c.own.push("secretname".into());
    let error = Rules::new(&c).unwrap_err().to_string();
    assert!(!error.contains("secretname"));
}

fn reasons(book: &Book) -> Vec<(&str, Reason)> {
    book.left_out
        .iter()
        .map(|l| (l.address.as_str(), l.reason))
        .collect()
}

#[test]
fn a_mailing_list_is_no_person() {
    let mut post = mail(
        "1",
        "2025-01-01",
        "ann@example.com",
        &["club@lists.example.org.test"],
    );
    post.list_id = Some("The Club <Club.lists.example.org.test>".into());
    let b = book(
        config(),
        mails(vec![
            post,
            sent(
                "2",
                "2025-01-02",
                &["CLUB@lists.example.org.test", "ann@example.com"],
            ),
        ]),
    );
    assert_eq!(ids(&b), ["ann@example.com"]);
    assert_eq!(reasons(&b), [("club@lists.example.org.test", Reason::List)]);
}

#[test]
fn the_owners_mail_stays_contact_when_a_copy_came_back_through_a_list() {
    let mine = sent(
        "1",
        "2025-01-01",
        &["club@lists.example.com", "ann@example.com"],
    );
    let mut copy = mine.clone();
    copy.pointer.id = "1-copy".into();
    copy.sent = false;
    copy.list_id = Some("<club.lists.example.com>".into());
    copy.list_unsubscribe = true;
    copy.precedence = Some("list".into());
    let b = book(config(), mails(vec![mine, copy]));
    assert_eq!(ids(&b), ["ann@example.com"]);
    assert_eq!(b.persons[0].sent, 1);
}

#[test]
fn role_names_in_german_french_and_italian_and_more_relays() {
    let out = [
        "kundenservice@example.com",
        "it-support-team@example.com",
        "büro@example.com",
        "zentrales.pruefamt@example.com",
        "mathe-fachschaft@example.com",
        "bewerbungen@example.com",
        "serviceclient@example.com",
        "segreteria.scuola@example.com",
        "newsletter-unsubscribe@example.com",
        "member-4711@example.com",
    ];
    let relayed = [
        "a1@kontakt.mobile.de",
        "a2@domaindiscreet.com",
        "a3@mail.responsys.net",
        "a4@x.oraclecloud.com",
        "a5@support.example.com",
    ];
    let mut to: Vec<&str> = out.iter().chain(&relayed).copied().collect();
    to.push("buerom@example.com");
    let b = book(config(), mails(vec![sent("1", "2025-01-01", &to)]));
    assert_eq!(ids(&b), ["buerom@example.com"]);
    assert_eq!(
        b.left_out
            .iter()
            .filter(|l| l.reason == Reason::Role)
            .count(),
        out.len()
    );
    assert_eq!(
        b.left_out
            .iter()
            .filter(|l| l.reason == Reason::Relay)
            .count(),
        relayed.len()
    );
}

#[test]
fn declared_people_and_a_persons_card_outweigh_the_lists() {
    let mut c = config();
    c.people = vec!["Info@example.com".into()];
    c.not_people = vec!["*@robots.example.com".into()];
    let mut input = mails(vec![
        sent(
            "1",
            "2025-01-01",
            &[
                "info@example.com",
                "mail@jane-doe.example",
                "office@firm.example",
                "kontakt@bo.example",
                "info@robots.example.com",
            ],
        ),
        mail(
            "2",
            "2025-01-02",
            "mail@jane-doe.example",
            &["me@example.org"],
        ),
    ]);
    let mut shop = card("3", "A Shop", &["kontakt@bo.example"]);
    shop.individual = false;
    input.cards = vec![
        card("1", "Jane Doe", &["mail@jane-doe.example"]),
        // one address on the cards of two people is nobody's own
        card("2", "Cy One", &["office@firm.example"]),
        card("4", "Di Two", &["office@firm.example"]),
        shop,
        // a card does not outweigh what the configuration says
        card("5", "Robot", &["info@robots.example.com"]),
    ];
    let b = book(c, input);
    assert_eq!(ids(&b), ["info@example.com", "mail@jane-doe.example"]);
    assert_eq!((b.persons[1].sent, b.persons[1].received), (1, 1));
    assert_eq!(
        reasons(&b),
        [
            ("info@robots.example.com", Reason::Pattern),
            ("kontakt@bo.example", Reason::Role),
            ("office@firm.example", Reason::Role),
        ]
    );
}

#[test]
fn only_what_was_written_to_or_met_is_listed_as_left_out() {
    let many: Vec<String> = (0..21).map(|i| format!("p{i:02}@example.com")).collect();
    let many: Vec<&str> = many.iter().map(String::as_str).collect();
    let mut input = mails(vec![
        sent("1", "2025-01-01", &many),
        sent("2", "2025-02-01", &["p00@example.com"]),
        mail(
            "3",
            "2025-02-01",
            "noreply@example.com",
            &["me@example.org"],
        ),
    ]);
    input.events = vec![event(
        "1",
        "2025-01-01",
        &["me@example.org", "info@example.net"],
    )];
    let b = book(config(), input);
    assert_eq!(b.left_out.len(), 21);
    assert_eq!(reasons(&b)[0], ("info@example.net", Reason::Role));
    assert!(
        b.left_out[1..]
            .iter()
            .all(|l| l.reason == Reason::Mass && l.address != "p00@example.com")
    );
}
