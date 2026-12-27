use serde_json::json;

use super::*;

fn number(field: Field, op: Op, value: u32) -> Condition {
    Condition {
        field,
        op,
        value: Value::Number(value),
        to: None,
    }
}

fn text(field: Field, op: Op, value: &str) -> Condition {
    Condition {
        field,
        op,
        value: Value::Text(value.to_string()),
        to: None,
    }
}

fn range(field: Field, from: u32, to: u32) -> Condition {
    Condition {
        to: Some(to),
        ..number(field, Op::Range, from)
    }
}

fn one(condition: Condition) -> Rules {
    Rules {
        conditions: vec![condition],
        ..Rules::default()
    }
}

/// Each condition on a text or the year with the native object it is.
fn text_and_year_conditions() -> Vec<(Condition, Json)> {
    vec![
        (
            text(Field::Genre, Op::Is, "Jazz"),
            json!({"is":{"genre":"Jazz"}}),
        ),
        (
            text(Field::Genre, Op::IsNot, "Jazz"),
            json!({"isNot":{"genre":"Jazz"}}),
        ),
        (
            text(Field::Artist, Op::Contains, "Ada"),
            json!({"contains":{"artist":"Ada"}}),
        ),
        (
            text(Field::Artist, Op::Is, "Ada"),
            json!({"is":{"artist":"Ada"}}),
        ),
        (
            text(Field::Album, Op::Contains, "Moon"),
            json!({"contains":{"album":"Moon"}}),
        ),
        (
            text(Field::Album, Op::Is, "Moons"),
            json!({"is":{"album":"Moons"}}),
        ),
        (
            text(Field::Title, Op::Contains, "Light"),
            json!({"contains":{"title":"Light"}}),
        ),
        (
            range(Field::Year, 1990, 1999),
            json!({"inTheRange":{"year":[1990,1999]}}),
        ),
        (
            number(Field::Year, Op::AtLeast, 1990),
            json!({"gt":{"year":1989}}),
        ),
        (
            number(Field::Year, Op::AtMost, 1990),
            json!({"inTheRange":{"year":[1,1990]}}),
        ),
    ]
}

/// The conditions on what a listener did with a song, and on its tempo.
fn other_conditions() -> Vec<(Condition, Json)> {
    let loved = Condition {
        field: Field::Loved,
        op: Op::Is,
        value: Value::Flag(false),
        to: None,
    };
    vec![
        (loved, json!({"is":{"loved":false}})),
        (
            number(Field::Stars, Op::AtLeast, 4),
            json!({"gt":{"rating":3}}),
        ),
        (
            number(Field::LastPlayed, Op::InTheLast, 30),
            json!({"inTheLast":{"lastplayed":30}}),
        ),
        (
            number(Field::LastPlayed, Op::NotInTheLast, 365),
            json!({"notInTheLast":{"lastplayed":365}}),
        ),
        (
            number(Field::PlayCount, Op::MoreThan, 2),
            json!({"gt":{"playcount":2}}),
        ),
        (
            number(Field::PlayCount, Op::LessThan, 2),
            json!({"lt":{"playcount":2}}),
        ),
        (
            number(Field::Added, Op::InTheLast, 7),
            json!({"inTheLast":{"dateadded":7}}),
        ),
        (
            number(Field::Bpm, Op::AtLeast, 100),
            json!({"gt":{"bpm":99}}),
        ),
        (
            number(Field::Bpm, Op::AtMost, 100),
            json!({"lt":{"bpm":101}}),
        ),
        (
            range(Field::Bpm, 90, 120),
            json!({"inTheRange":{"bpm":[90,120]}}),
        ),
    ]
}

#[test]
fn every_condition_goes_both_ways() {
    let every = text_and_year_conditions()
        .into_iter()
        .chain(other_conditions());

    for (condition, native) in every {
        let rules = one(condition);
        let written = rules.to_native().expect("complete");

        assert_eq!(written["all"][0], native);
        assert_eq!(Rules::from_native(&written), Some(rules), "{native}");
    }
}

#[test]
fn any_sort_order_and_limit_go_both_ways() {
    let rules = Rules {
        all: Match::Any,
        conditions: vec![
            text(Field::Genre, Op::Is, "Jazz"),
            number(Field::Stars, Op::AtLeast, 1),
        ],
        sort: Sort::Random,
        order: Order::Desc,
        limit: Some(50),
    };
    let native = rules.to_native().expect("complete");

    assert_eq!(
        native,
        json!({"any":[{"is":{"genre":"Jazz"}},{"gt":{"rating":0}}],"sort":"random","order":"desc","limit":50})
    );
    assert_eq!(Rules::from_native(&native), Some(rules));
}

#[test]
fn what_is_not_said_is_the_usual() {
    let rules = Rules::from_native(&json!({"all":[{"is":{"genre":"Folk"}}]})).expect("understood");

    assert_eq!(rules.sort, Sort::Title);
    assert_eq!(rules.order, Order::Asc);
    assert_eq!(rules.limit, None);
}

/// What klang cannot say is left alone, not cut to what it can.
#[test]
fn foreign_rules_are_not_understood() {
    let folk = json!({"is":{"genre":"Folk"}});
    let foreign = [
        json!(null),
        json!({}),
        json!({"all":[]}),
        json!({"all":[folk], "any":[folk]}),
        json!({"all":[{"any":[folk]}]}),
        json!({"all":[{"is":{"comment":"x"}}]}),
        json!({"all":[{"startsWith":{"title":"A"}}]}),
        json!({"all":[{"is":{"year":2000}}]}),
        json!({"all":[{"is":{"genre":"A","artist":"B"}}]}),
        json!({"all":[{"is":{"genre":7}}]}),
        json!({"all":[{"inTheRange":{"year":[2000]}}]}),
        // Takes songs without a year too, which "at most" does not.
        json!({"all":[{"lt":{"year":1991}}]}),
        // More than the editor's fields can hold.
        json!({"all":[folk], "limit":2_147_483_648_u32}),
        json!({"all":[{"gt":{"playcount":2_147_483_648_u32}}]}),
        json!({"all":[folk], "sort":"year,title"}),
        json!({"all":[folk], "sort":"-year"}),
        json!({"all":[folk], "order":"sideways"}),
        json!({"all":[folk], "offset":3}),
        json!({"all":[folk], "limitPercent":10}),
        json!({"all":[folk], "limit":"ten"}),
    ];

    for rules in foreign {
        assert_eq!(Rules::from_native(&rules), None, "{rules}");
    }
}

#[test]
fn incomplete_rules_are_not_written() {
    let incomplete = [
        Rules::default(),
        one(text(Field::Genre, Op::Is, "  ")),
        one(number(Field::Stars, Op::AtLeast, 0)),
        one(number(Field::Stars, Op::AtLeast, 6)),
        one(number(Field::LastPlayed, Op::InTheLast, 0)),
        one(number(Field::Year, Op::AtLeast, 0)),
        one(range(Field::Year, 2000, 1990)),
        one(number(Field::Year, Op::Range, 2000)),
        one(number(Field::PlayCount, Op::LessThan, 0)),
        // An operator the field has not.
        one(text(Field::Title, Op::Is, "x")),
        one(text(Field::Year, Op::AtLeast, "x")),
        Rules {
            limit: Some(0),
            ..one(text(Field::Genre, Op::Is, "Folk"))
        },
    ];

    for rules in incomplete {
        assert_eq!(rules.to_native(), None, "{rules:?}");
    }
}

/// The form the window and the wire use.
#[test]
fn the_window_reads_rules_as_json() {
    let rules = one(range(Field::Year, 1990, 1999));
    let said = json!({"match":"all","conditions":[{"field":"year","op":"range","value":1990,"to":1999}],"sort":"title","order":"asc","limit":null});

    assert_eq!(serde_json::to_value(&rules).unwrap(), said);
    assert_eq!(serde_json::from_value::<Rules>(said).unwrap(), rules);
}
