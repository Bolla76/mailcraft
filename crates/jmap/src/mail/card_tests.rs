// SPDX-FileCopyrightText: MailCraft contributors
// SPDX-License-Identifier: MIT OR Apache-2.0
//! A JSContact card read as a contact, made and patched (CS10).

use std::collections::BTreeSet;

use mailcraft_model::contact_sync::ContactField;
use mailcraft_model::remote::RemoteContact;
use mailcraft_model::{Labeled, PostalAddress};
use mailcraft_time::Date;
use proptest::prelude::*;
use serde_json::{Value, json};

use super::card::{made, patch, read};
use crate::connection::tests::any_json;

/// A card as another program wrote it, with what MailCraft doesn't show beside what it does.
fn ada() -> Value {
    json!({
        "@type": "Card", "version": "1.0", "id": "CC1", "uid": "urn:uuid:ada", "kind": "individual",
        "addressBookIds": {"AB1": true},
        "name": {"full": "Ada Lovelace", "components": [
            {"kind": "title", "value": "Countess"}, {"kind": "given", "value": "Ada"},
            {"kind": "given2", "value": "Augusta"}, {"kind": "surname", "value": "Lovelace"}], "isOrdered": true},
        "nicknames": {"k1": {"name": "Ada"}},
        "organizations": {"o1": {"name": "Analytical Engines", "units": [{"name": "Research"}]}},
        "titles": {"t1": {"name": "Programmer"}, "t2": {"name": "Lead", "kind": "role"}},
        "emails": {"e1": {"address": "ada@example.org", "contexts": {"work": true}, "pref": 1},
                   "e2": {"address": "ada@home.example", "contexts": {"private": true}}},
        "phones": {"p1": {"number": "+44 20 7946 0001", "features": {"mobile": true}}},
        "addresses": {"a1": {"components": [{"kind": "number", "value": "12"}, {"kind": "name", "value": "Engine Row"},
                       {"kind": "locality", "value": "London"}, {"kind": "postcode", "value": "N1"}, {"kind": "country", "value": "UK"},
                       {"kind": "apartment", "value": "3"}], "contexts": {"work": true}}},
        "links": {"l1": {"uri": "https://ada.example"}},
        "anniversaries": {"b1": {"kind": "birth", "date": {"@type": "PartialDate", "year": 1815, "month": 12, "day": 10}},
                          "w1": {"kind": "wedding", "date": {"@type": "PartialDate", "year": 1835, "month": 7, "day": 8}}},
        "notes": {"n1": {"note": "Met at the salon.", "author": {"name": "Zoe"}}},
        "keywords": {"VIP": true, "Friends": true},
        "imAddresses": {"i1": {"handle": "ada"}},
    })
}

#[test]
fn a_card_reads_as_the_contact_it_shows() {
    let c = read(&ada()).unwrap();
    assert_eq!(c.id, "CC1");
    assert_eq!((c.display_name.as_str(), c.first.as_str(), c.middle.as_str(), c.last.as_str()), ("Ada Lovelace", "Ada", "Augusta", "Lovelace"));
    assert_eq!(
        (c.nickname.as_str(), c.company.as_str(), c.department.as_str(), c.title.as_str()),
        ("Ada", "Analytical Engines", "Research", "Programmer")
    );
    assert_eq!(c.emails, vec![Labeled::new("work", "ada@example.org"), Labeled::new("home", "ada@home.example")]);
    assert_eq!(c.phones, vec![Labeled::new("mobile", "+44 20 7946 0001")]);
    assert_eq!(
        c.addresses,
        vec![PostalAddress {
            label: "work".into(),
            street: "12 Engine Row".into(),
            city: "London".into(),
            postal_code: "N1".into(),
            country: "UK".into(),
            ..Default::default()
        }]
    );
    assert_eq!(c.websites, vec!["https://ada.example".to_string()]);
    assert_eq!(c.birthday, Date::new(1815, 12, 10));
    assert_eq!(c.notes, "Met at the salon.");
    assert_eq!(c.categories, Some(vec!["Friends".to_string(), "VIP".to_string()]));
}

#[test]
fn a_group_is_no_contact_and_a_card_with_no_id_is_none() {
    assert!(read(&json!({"id": "G1", "kind": "group", "members": {"urn:uuid:ada": true}})).is_none());
    assert!(read(&json!({"id": "not an id!", "name": {"full": "X"}})).is_none());
    assert!(read(&json!("a string")).is_none());
}

#[test]
fn a_change_patches_only_the_properties_of_the_fields_changed_and_keeps_what_isnt_shown() {
    let server = ada();
    let mut values = read(&server).unwrap();
    // Nothing changed: nothing to send, whatever fields are named.
    assert!(patch(&server, &values, &ContactField::ALL.into_iter().collect()).is_empty());

    values.last = "King".into();
    values.emails.push(Labeled::new("", "countess@example.org"));
    values.phones = vec![Labeled::new("work", "+44 20 7946 0001")];
    values.notes = "Met at the salon. Wrote the first program.".into();
    let fields: BTreeSet<ContactField> = [ContactField::Last, ContactField::Emails, ContactField::Phones, ContactField::Notes].into();
    let p = patch(&server, &values, &fields);
    let keys: BTreeSet<&str> = p.keys().map(String::as_str).collect();
    assert_eq!(keys, ["emails", "name", "notes", "phones"].into());
    // The name keeps its title part and its full name; only the parts MailCraft keeps change.
    assert_eq!(p["name"]["full"], "Ada Lovelace");
    let parts = p["name"]["components"].as_array().unwrap();
    assert!(parts.contains(&json!({"kind": "title", "value": "Countess"})));
    assert!(parts.contains(&json!({"kind": "surname", "value": "King"})));
    assert!(!parts.iter().any(|p| p["value"] == "Lovelace"));
    // The addresses the card had keep their keys and what else they hold (the preference); the new one
    // gets a key of its own.
    assert_eq!(p["emails"]["e1"], server["emails"]["e1"]);
    assert_eq!(p["emails"]["e2"], server["emails"]["e2"]);
    assert_eq!(p["emails"].as_object().unwrap().len(), 3);
    assert!(p["emails"].as_object().unwrap().values().any(|e| e == &json!({"address": "countess@example.org"})));
    // The number, relabelled, is the same entry with its context instead of its feature.
    assert_eq!(p["phones"], json!({"p1": {"number": "+44 20 7946 0001", "contexts": {"work": true}}}));
    // The one note's text changes; its author stays.
    assert_eq!(p["notes"], json!({"n1": {"note": "Met at the salon. Wrote the first program.", "author": {"name": "Zoe"}}}));
    // A field not named is not sent, though it differs.
    values.company = "Babbage & Co".into();
    assert!(!patch(&server, &values, &fields).contains_key("organizations"));
}

#[test]
fn emptied_fields_take_their_entries_away_and_others_stay() {
    let server = ada();
    let mut values = read(&server).unwrap();
    (values.title, values.department, values.birthday, values.categories) = (String::new(), String::new(), None, Some(vec![]));
    let fields: BTreeSet<ContactField> = [ContactField::Title, ContactField::Department, ContactField::Birthday, ContactField::Categories].into();
    let p = patch(&server, &values, &fields);
    // The role stays; the job title goes.
    assert_eq!(p["titles"], json!({"t2": {"name": "Lead", "kind": "role"}}));
    assert_eq!(p["organizations"], json!({"o1": {"name": "Analytical Engines"}}));
    // The wedding stays.
    assert_eq!(p["anniversaries"], json!({"w1": server["anniversaries"]["w1"]}));
    assert_eq!(p["keywords"], Value::Null);
}

#[test]
fn a_new_contact_is_a_whole_card_in_its_address_book() {
    let values = mailcraft_model::remote::RemoteContact {
        first: "Bo".into(),
        last: "Park".into(),
        emails: vec![Labeled::new("work", "bo@example.org")],
        birthday: Date::new(1990, 2, 3),
        categories: Some(vec!["Team".into()]),
        ..Default::default()
    };
    let card = made(&values, "AB7", "urn:uuid:x");
    assert_eq!(card["@type"], "Card");
    assert_eq!(card["uid"], "urn:uuid:x");
    assert_eq!(card["addressBookIds"], json!({"AB7": true}));
    assert_eq!(card["emails"], json!({"e1": {"address": "bo@example.org", "contexts": {"work": true}}}));
    assert_eq!(card["keywords"], json!({"Team": true}));
    assert!(!card.contains_key("notes") && !card.contains_key("id"));
    // It reads back as what was sent.
    let mut back = read(&Value::Object(card.into_iter().chain([("id".to_string(), json!("CC9"))]).collect())).unwrap();
    back.id.clear();
    assert_eq!(back, values);
}

proptest! {
    #[test]
    fn whatever_a_server_sends_reads_and_patches_without_panicking(card in any_json(), other in any_json()) {
        let _ = read(&card);
        let values = read(&other).unwrap_or_default();
        let _ = patch(&card, &values, &ContactField::ALL.into_iter().collect());
        let _ = super::card::books_of(&card);
    }
}

#[test]
fn a_relabelled_entry_keeps_the_contexts_and_features_mailcraft_does_not_label_with() {
    let mut server = ada();
    server["emails"]["e1"]["contexts"] = json!({"work": true, "billing": true});
    server["phones"]["p1"]["features"] = json!({"mobile": true, "text": true});
    let mut values = read(&server).unwrap();
    values.emails[0].label = "home".into();
    values.phones[0].label = "fax".into();
    let p = patch(&server, &values, &[ContactField::Emails, ContactField::Phones].into());
    assert_eq!(p["emails"]["e1"]["contexts"], json!({"private": true, "billing": true}));
    assert_eq!(p["phones"]["p1"]["features"], json!({"fax": true, "text": true}));
}

#[test]
fn entries_past_those_read_are_kept_by_a_change_of_the_rest() {
    let mut server = ada();
    let emails: serde_json::Map<String, Value> = (0..70).map(|n| (format!("x{n:02}"), json!({"address": format!("a{n}@example.org")}))).collect();
    server["emails"] = Value::Object(emails);
    let keywords: serde_json::Map<String, Value> = (0..70).map(|n| (format!("k{n:02}"), json!(true))).collect();
    server["keywords"] = Value::Object(keywords);
    let mut values = read(&server).unwrap();
    assert_eq!(values.emails.len(), 64);
    values.emails.push(Labeled::new("", "new@example.org"));
    values.categories.as_mut().unwrap().push("New".into());
    let p = patch(&server, &values, &[ContactField::Emails, ContactField::Categories].into());
    let sent = p["emails"].as_object().unwrap();
    assert_eq!(sent.len(), 71, "the 70 the server had and the new one");
    assert_eq!(sent["x69"], json!({"address": "a69@example.org"}));
    let words = p["keywords"].as_object().unwrap();
    assert_eq!(words.len(), 71);
    assert!(words.contains_key("k69") && words.contains_key("New"));
}

#[test]
fn a_changed_name_part_writes_that_part_alone() {
    let server = ada();
    // The queued values have an older first name; only the surname was changed here.
    let mut values = read(&server).unwrap();
    (values.first, values.last) = ("Old".into(), "King".into());
    let p = patch(&server, &values, &[ContactField::Last].into());
    let parts = p["name"]["components"].as_array().unwrap();
    assert!(parts.contains(&json!({"kind": "given", "value": "Ada"})));
    assert!(parts.contains(&json!({"kind": "surname", "value": "King"})));
    assert!(!parts.iter().any(|p| p["value"] == "Old"));
}

#[test]
fn a_changed_display_name_alone_patches_the_full_name_only() {
    let server = ada();
    let mut values = read(&server).unwrap();
    values.display_name = "Countess Lovelace".into();
    let p = patch(&server, &values, &[ContactField::DisplayName].into());
    assert_eq!(p, serde_json::Map::from_iter([("name/full".to_string(), json!("Countess Lovelace"))]));
}

#[test]
fn an_organisation_with_neither_name_nor_units_goes() {
    let mut server = ada();
    server["organizations"] = json!({"o1": {"name": "Analytical Engines", "sortAs": "Engines"}});
    let mut values = read(&server).unwrap();
    values.company.clear();
    let p = patch(&server, &values, &[ContactField::Company].into());
    assert_eq!(p["organizations"], Value::Null);
}

#[test]
fn an_edited_address_keeps_the_parts_mailcraft_does_not_show() {
    let server = ada();
    let mut values = read(&server).unwrap();
    values.addresses[0].street = "14 Engine Row".into();
    let p = patch(&server, &values, &[ContactField::Addresses].into());
    let a1 = &p["addresses"]["a1"];
    let parts = a1["components"].as_array().unwrap();
    assert!(parts.contains(&json!({"kind": "apartment", "value": "3"})));
    assert!(parts.contains(&json!({"kind": "name", "value": "14 Engine Row"})));
    assert!(parts.contains(&json!({"kind": "locality", "value": "London"})));
    assert_eq!(a1["contexts"], json!({"work": true}));
    assert_eq!(p["addresses"].as_object().unwrap().len(), 1);
}

/// A card with two addresses in one town, each with an apartment MailCraft doesn't show.
fn two_addresses(contexts: [&str; 2]) -> Value {
    let at = |street: &str, flat: &str, context: &str| {
        json!({"components": [{"kind": "name", "value": street}, {"kind": "locality", "value": "Kingston upon Hull"},
            {"kind": "apartment", "value": flat}], "contexts": {context: true}})
    };
    json!({"id": "CC1", "addressBookIds": {"AB1": true}, "name": {"full": "Ada"},
        "addresses": {"a1": at("1 Mill Lane", "A", contexts[0]), "a2": at("2 Engine Row", "B", contexts[1])}})
}

/// The apartments of `server`'s addresses once `change` is saved, by key.
fn flats(server: &Value, change: impl Fn(&mut Vec<PostalAddress>)) -> Vec<(String, String)> {
    let mut values = read(server).unwrap();
    change(&mut values.addresses);
    let p = patch(server, &values, &[ContactField::Addresses].into());
    let flat = |a: &Value| {
        let part = a["components"].as_array().unwrap().iter().find(|c| c["kind"] == "apartment");
        part.map_or(String::new(), |part| part["value"].as_str().unwrap().to_string())
    };
    p["addresses"].as_object().unwrap().iter().map(|(k, a)| (k.clone(), flat(a))).collect()
}

#[test]
fn an_address_edited_as_another_is_removed_keeps_its_own_hidden_parts() {
    let is = |key: &str, flat: &str| (key.to_string(), flat.to_string());
    let (apart, both_home) = (two_addresses(["private", "work"]), two_addresses(["private", "private"]));

    // The first removed, the second edited: the one most like it, also where both have one label.
    for server in [&apart, &both_home] {
        let got = flats(server, |a| {
            a.remove(0);
            a[0].street = "22 Engine Row".into();
        });
        assert_eq!(got, [is("a2", "B")]);
    }
    // Its label changed with it: still the one its street is like.
    let got = flats(&apart, |a| {
        a.remove(0);
        (a[0].street, a[0].label) = ("22 Engine Row".into(), "home".into());
    });
    assert_eq!(got, [is("a2", "B")]);
    // Its street another in the same town, with its label kept: a new address, taking nothing.
    let got = flats(&apart, |a| {
        a.remove(0);
        a[0].street = "5 Station Lane".into();
    });
    assert_eq!(got, [is("a3", "")]);
    // Where it looks like neither, it is a new one, whatever its label.
    let moved = |label: &'static str| {
        move |a: &mut Vec<PostalAddress>| *a = vec![PostalAddress { label: label.into(), street: "9 Quay".into(), ..Default::default() }]
    };
    assert_eq!(flats(&apart, moved("work")), [is("a3", "")]);
    assert_eq!(flats(&apart, moved("other")), [is("a3", "")]);
    assert_eq!(flats(&both_home, moved("home")), [is("a3", "")]);
    // The first removed, the second edited and one added: the new one gets nothing of the first.
    let got = flats(&apart, |a| {
        a[0] = PostalAddress { label: "other".into(), street: "9 Quay".into(), ..Default::default() };
        a[1].street = "22 Engine Row".into();
    });
    assert_eq!(got, [is("a2", "B"), is("a3", "")]);
    // Both edited beyond recognition: two new addresses, taking nothing.
    let got = flats(&both_home, |a| a.iter_mut().for_each(|a| (a.street, a.city) = ("9 Quay".into(), "Bath".into())));
    assert_eq!(got, [is("a3", ""), is("a4", "")]);
    // Only the town changed, or only the label: still the one it was.
    let got = flats(&apart, |a| a[0].city = "Hull".into());
    assert_eq!(got, [is("a1", "A"), is("a2", "B")]);
    let got = flats(&apart, |a| a[0].label = "other".into());
    assert_eq!(got, [is("a1", "A"), is("a2", "B")]);
}

/// The apartments once the address `removed` of two at home in one town goes and the other's street
/// becomes `street`: which one it was is a guess, so it is a new one, and neither's flat goes to it.
fn one_removed_the_other_rewritten(removed: usize, street: &str) {
    let got = flats(&two_addresses(["private", "private"]), |a| {
        a.remove(removed);
        a[0].street = street.into();
    });
    assert_eq!(got, [("a3".to_string(), String::new())], "{street}");
}

#[test]
fn a_shared_town_alone_pairs_no_address_with_another() {
    one_removed_the_other_rewritten(1, "9 Quay");
}

#[test]
fn a_shared_town_and_street_ending_pair_no_address_with_another() {
    one_removed_the_other_rewritten(0, "5 Station Lane");
}

#[test]
fn a_shared_town_pairs_no_address_with_the_other_either_way() {
    one_removed_the_other_rewritten(1, "7 Ropery Row");
}

#[test]
fn an_address_as_much_like_two_pairs_with_neither() {
    let at = |flat: &str| {
        json!({"components": [{"kind": "name", "value": "1 Mill Lane"}, {"kind": "locality", "value": "Kingston upon Hull"},
            {"kind": "apartment", "value": flat}], "contexts": {"private": true}})
    };
    let server = json!({"id": "CC1", "addressBookIds": {"AB1": true}, "name": {"full": "Ada"}, "addresses": {"a1": at("A"), "a2": at("B")}});
    let got = flats(&server, |a| {
        a.remove(1);
        a[0].street = "1 Mill Lanes".into();
    });
    assert_eq!(got, [("a3".to_string(), String::new())]);
}

/// A card with addresses at home in Kingston upon Hull: each a street, a postcode and an apartment
/// MailCraft doesn't show (an empty street or postcode left out), keyed `a1`, `a2`… in order.
fn at_home(addresses: &[(&str, &str, &str)]) -> Value {
    let at = |(street, postcode, flat): &(&str, &str, &str)| {
        let mut parts = vec![json!({"kind": "locality", "value": "Kingston upon Hull"}), json!({"kind": "apartment", "value": flat})];
        for (kind, value) in [("name", street), ("postcode", postcode)].into_iter().filter(|(_, v)| !v.is_empty()) {
            parts.push(json!({"kind": kind, "value": value}));
        }
        json!({"components": parts, "contexts": {"private": true}})
    };
    let all: serde_json::Map<String, Value> = addresses.iter().enumerate().map(|(n, a)| (format!("a{}", n + 1), at(a))).collect();
    json!({"id": "CC1", "addressBookIds": {"AB1": true}, "name": {"full": "Ada"}, "addresses": all})
}

#[test]
fn an_address_as_much_like_two_takes_neither_by_its_label_when_one_is_added() {
    let server = at_home(&[("1 Mill Lane", "", "A"), ("1 Mill Lane", "", "B")]);
    for label in ["home", "other"] {
        let got = flats(&server, |a| {
            a.remove(0);
            a[0].street = "1 Mill Lanes".into();
            a.push(PostalAddress { label: label.into(), street: "9 Quay".into(), ..Default::default() });
        });
        assert!(got.iter().all(|(_, flat)| flat != "A"), "{label}: {got:?}");
        assert!(!got.iter().any(|(key, _)| key == "a1" || key == "a2"), "{label}: {got:?}");
    }
}

#[test]
fn an_address_whose_best_match_went_to_another_and_next_two_tie_is_new() {
    let server = at_home(&[("12 Mill Lane", "", "A"), ("1 Mill Lane", "", "B"), ("1 Mill Lane", "", "C")]);
    let got = flats(&server, |a| {
        a.truncate(2);
        (a[0].street, a[1].street) = ("12 Mill Lanes".into(), "2 Mill Lane".into());
    });
    let is = |key: &str, flat: &str| (key.to_string(), flat.to_string());
    assert_eq!(got, [is("a1", "A"), is("a4", "")]);
}

#[test]
fn with_no_street_only_the_same_postcode_pairs_an_address() {
    let is = |key: &str, flat: &str| (key.to_string(), flat.to_string());
    let server = at_home(&[("", "HU1 1AA", "A"), ("", "HU9 9ZZ", "B")]);
    // The first removed, the second's postcode changed: the town is no address, so it is new.
    let got = flats(&server, |a| {
        a.remove(0);
        a[0].postal_code = "HU1 9AB".into();
    });
    assert_eq!(got, [is("a3", "")]);
    // The second removed, the first's town changed under the same postcode: still the first.
    let got = flats(&server, |a| {
        a.remove(1);
        a[0].city = "Hull".into();
    });
    assert_eq!(got, [is("a1", "A")]);
}

#[test]
fn an_entry_of_hidden_parts_alone_is_like_no_address() {
    let server = json!({"id": "CC1", "addressBookIds": {"AB1": true}, "name": {"full": "Ada"}, "addresses": {
        "a1": {"components": [{"kind": "apartment", "value": "A"}], "contexts": {"private": true}},
        "a2": {"components": [{"kind": "name", "value": "2 Engine Row"}, {"kind": "apartment", "value": "B"}], "contexts": {"work": true}}}});
    let got = flats(&server, |a| a.push(PostalAddress { label: "other".into(), city: "Kingston upon Hull".into(), ..Default::default() }));
    let is = |key: &str, flat: &str| (key.to_string(), flat.to_string());
    assert_eq!(got, [is("a2", "B"), is("a3", "")]);
}

/// What `server`'s addresses say once `change` is saved: each one's street, the key it has (`new` for
/// one the server didn't have) and its apartment, in order of street.
fn kept(server: &Value, change: impl Fn(&mut Vec<PostalAddress>)) -> Vec<(String, String, String)> {
    let mut values = read(server).unwrap();
    change(&mut values.addresses);
    let p = patch(server, &values, &[ContactField::Addresses].into());
    let part = |a: &Value, kind: &str| {
        let part = a["components"].as_array().unwrap().iter().find(|c| c["kind"] == kind);
        part.map_or(String::new(), |part| part["value"].as_str().unwrap().to_string())
    };
    let had = server["addresses"].as_object().unwrap();
    let mut out: Vec<_> = p["addresses"]
        .as_object()
        .unwrap()
        .iter()
        .map(|(k, a)| (part(a, "name"), if had.contains_key(k) { k.clone() } else { "new".into() }, part(a, "apartment")))
        .collect();
    out.sort();
    out
}

#[test]
fn an_address_freed_by_a_guess_goes_to_no_other_by_its_label() {
    let server = at_home(&[("12 Mill Lane", "", "A"), ("1 Mill Lane", "", "B"), ("1 Mill Lane", "", "C")]);
    let got = flats(&server, |a| {
        a.truncate(2);
        (a[0].street, a[1].street) = ("12 Mill Lanes".into(), "2 Mill Lane".into());
        a.push(PostalAddress { label: "home".into(), street: "9 Quay".into(), ..Default::default() });
    });
    let is = |key: &str, flat: &str| (key.to_string(), flat.to_string());
    assert_eq!(got, [is("a1", "A"), is("a4", ""), is("a5", "")]);
}

#[test]
fn an_address_removed_and_one_added_with_its_label_gives_the_new_one_nothing() {
    let got = flats(&two_addresses(["private", "work"]), |a| {
        a.remove(0);
        a.push(PostalAddress { label: "home".into(), street: "9 Quay".into(), ..Default::default() });
    });
    let is = |key: &str, flat: &str| (key.to_string(), flat.to_string());
    assert_eq!(got, [is("a2", "B"), is("a3", "")]);
}

#[test]
fn the_order_of_the_addresses_saved_does_not_change_which_is_which() {
    let at = |street: &str| PostalAddress { label: "home".into(), street: street.into(), ..Default::default() };
    let cases: [(Value, Vec<PostalAddress>); 2] = [
        (at_home(&[("1 Mill Lane", "", "A"), ("2 Engine Row", "", "B")]), vec![at("1 Mill Lanex"), at("1 Mill Laney")]),
        (
            at_home(&[("12 Mill Lane", "", "A"), ("1 Mill Lane", "", "B"), ("1 Mill Lane", "", "C")]),
            vec![at("12 Mill Lanes"), at("2 Mill Lane"), at("9 Quay")],
        ),
    ];
    for (server, wanted) in cases {
        let forward = kept(&server, |a| *a = wanted.clone());
        let backward = kept(&server, |a| *a = wanted.iter().rev().cloned().collect());
        assert_eq!(forward, backward);
        assert!(forward.iter().all(|(street, key, flat)| key == "new" && flat.is_empty() || street.starts_with("12 Mill")), "{forward:?}");
    }
}

#[test]
fn of_two_copies_of_one_address_one_kept_is_a_guess_and_both_kept_stay() {
    let server = at_home(&[("1 Mill Lane", "", "A"), ("1 Mill Lane", "", "B")]);
    let is = |key: &str, flat: &str| (key.to_string(), flat.to_string());
    let got = flats(&server, |a| a.push(PostalAddress { label: "other".into(), street: "9 Quay".into(), ..Default::default() }));
    assert_eq!(got, [is("a1", "A"), is("a2", "B"), is("a3", "")]);
    let got = flats(&server, |a| {
        a.remove(0);
    });
    assert_eq!(got, [is("a3", "")]);
}

/// `server`'s `property` once `change` is saved, each entry as text with its key (`new` for one the
/// server didn't have), in order.
fn settled(server: &Value, property: &str, field: ContactField, change: impl Fn(&mut RemoteContact)) -> Vec<String> {
    let mut values = read(server).unwrap();
    change(&mut values);
    let p = patch(server, &values, &[field].into());
    let had = server[property].as_object().unwrap();
    let mut out: Vec<String> =
        p[property].as_object().unwrap().iter().map(|(k, e)| format!("{} {e}", if had.contains_key(k) { k.as_str() } else { "new" })).collect();
    out.sort();
    out
}

#[test]
fn a_street_as_like_two_is_a_guess_whatever_the_label() {
    let at = |street: &str, flat: &str, context: &str| {
        json!({"components": [{"kind": "name", "value": street}, {"kind": "locality", "value": "Kingston upon Hull"},
            {"kind": "apartment", "value": flat}], "contexts": {context: true}})
    };
    let server = json!({"id": "CC1", "addressBookIds": {"AB1": true}, "name": {"full": "Ada"},
        "addresses": {"a1": at("1 Mill Lane", "A", "private"), "a2": at("2 Mill Lane", "B", "work")}});
    let got = flats(&server, |a| {
        a.remove(0);
        (a[0].street, a[0].label) = ("3 Mill Lane".into(), "home".into());
    });
    assert_eq!(got, [("a3".to_string(), String::new())]);
}

#[test]
fn copies_whose_pairing_is_a_guess_go_to_no_other_address() {
    let at = |flat: &str, context: &str| json!({"components": [{"kind": "name", "value": "1 Mill Lane"}, {"kind": "apartment", "value": flat}], "contexts": {context: true}});
    let server = json!({"id": "CC1", "addressBookIds": {"AB1": true}, "name": {"full": "Ada"},
        "addresses": {"a1": at("A", "private"), "a2": at("B", "work")}});
    let at = |label: &str, street: &str| PostalAddress { label: label.into(), street: street.into(), ..Default::default() };
    let wanted = [at("other", "1 Mill Lane"), at("home", "1 Mill Lanes")];
    let forward = settled(&server, "addresses", ContactField::Addresses, |v| v.addresses = wanted.to_vec());
    let backward = settled(&server, "addresses", ContactField::Addresses, |v| v.addresses = wanted.iter().rev().cloned().collect());
    assert_eq!(forward, backward);
    assert!(forward.iter().all(|e| e.starts_with("new ") && !e.contains("apartment")), "{forward:?}");
}

#[test]
fn copies_of_a_phone_both_relabelled_are_new_whatever_their_order() {
    let server = json!({"id": "CC1", "addressBookIds": {"AB1": true}, "name": {"full": "Ada"}, "phones": {
        "p1": {"number": "123", "contexts": {"private": true}, "hidden": "A"},
        "p2": {"number": "123", "contexts": {"work": true}, "hidden": "B"}}});
    let wanted = [Labeled::new("mobile", "123"), Labeled::new("fax", "123")];
    let forward = settled(&server, "phones", ContactField::Phones, |v| v.phones = wanted.to_vec());
    let backward = settled(&server, "phones", ContactField::Phones, |v| v.phones = wanted.iter().rev().cloned().collect());
    assert_eq!(forward, backward);
    assert!(forward.iter().all(|e| e.starts_with("new ") && !e.contains("hidden")), "{forward:?}");
}

#[test]
fn of_two_copies_of_an_email_one_kept_takes_neither_hidden_member() {
    let server = json!({"id": "CC1", "addressBookIds": {"AB1": true}, "name": {"full": "Ada"}, "emails": {
        "e1": {"address": "ada@example.org", "contexts": {"work": true}, "hidden": "A"},
        "e2": {"address": "ada@example.org", "contexts": {"work": true}, "hidden": "B"}}});
    let got = settled(&server, "emails", ContactField::Emails, |v| v.emails = vec![Labeled::new("work", "ada@example.org")]);
    assert_eq!(got.len(), 1);
    assert!(got.iter().all(|e| e.starts_with("new ") && !e.contains("hidden")), "{got:?}");
}

#[test]
fn a_cleared_full_name_on_a_name_with_no_parts_takes_the_name_away() {
    let server = json!({"id": "CC1", "addressBookIds": {"AB1": true}, "name": {"full": "Ada"}});
    let mut values = read(&server).unwrap();
    values.display_name.clear();
    assert_eq!(patch(&server, &values, &[ContactField::DisplayName].into()), serde_json::Map::from_iter([("name".to_string(), Value::Null)]));
    // With parts, the full name alone goes.
    let mut values = read(&ada()).unwrap();
    values.display_name.clear();
    assert_eq!(patch(&ada(), &values, &[ContactField::DisplayName].into()), serde_json::Map::from_iter([("name/full".to_string(), Value::Null)]));
}

#[test]
fn a_cleared_birthday_keeps_a_birth_entry_it_never_showed() {
    let mut server = ada();
    server["anniversaries"]["b2"] = json!({"kind": "birth", "date": {"@type": "PartialDate", "month": 12, "day": 10}, "place": {"full": "London"}});
    let mut values = read(&server).unwrap();
    values.birthday = None;
    let p = patch(&server, &values, &[ContactField::Birthday].into());
    let left = p["anniversaries"].as_object().unwrap();
    assert!(!left.contains_key("b1") && left.contains_key("b2") && left.contains_key("w1"), "{left:?}");
}

#[test]
fn notes_past_those_read_stay_through_an_edit_and_a_clear() {
    let mut server = ada();
    let notes: serde_json::Map<String, Value> = (0..65).map(|n| (format!("n{n:02}"), json!({"note": format!("note {n}")}))).collect();
    server["notes"] = Value::Object(notes);
    let mut values = read(&server).unwrap();
    values.notes = "one".into();
    let p = patch(&server, &values, &[ContactField::Notes].into());
    let sent = p["notes"].as_object().unwrap();
    assert_eq!(sent["n64"], json!({"note": "note 64"}));
    assert_eq!(sent.len(), 2, "the unread one and the edited text: {sent:?}");
    values.notes.clear();
    let p = patch(&server, &values, &[ContactField::Notes].into());
    assert_eq!(p["notes"], json!({"n64": {"note": "note 64"}}));

    // Many more than are read: the edited text is under a key the next read shows.
    let mut server = ada();
    let notes: serde_json::Map<String, Value> = (0..129).map(|n| (format!("n{n:03}"), json!({"note": format!("note {n}")}))).collect();
    server["notes"] = Value::Object(notes);
    let mut values = read(&server).unwrap();
    values.notes = "edited".into();
    let p = patch(&server, &values, &[ContactField::Notes].into());
    server["notes"] = p["notes"].clone();
    assert!(read(&server).unwrap().notes.contains("edited"));
    assert!(server["notes"].as_object().unwrap().contains_key("n128"));
}

#[test]
fn a_corrected_birthday_keeps_its_place() {
    let mut server = ada();
    server["anniversaries"]["b1"]["place"] = json!({"full": "London"});
    let mut values = read(&server).unwrap();
    values.birthday = Date::new(1815, 12, 11);
    let p = patch(&server, &values, &[ContactField::Birthday].into());
    assert_eq!(p["anniversaries"]["b1"]["place"], json!({"full": "London"}));
    assert_eq!(p["anniversaries"]["b1"]["date"]["day"], 11);
    assert_eq!(p["anniversaries"]["w1"], server["anniversaries"]["w1"]);
}
