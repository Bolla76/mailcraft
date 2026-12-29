// SPDX-FileCopyrightText: MailCraft contributors
// SPDX-License-Identifier: MIT OR Apache-2.0
use super::*;

const PRINCIPAL: &str = "https://dav.example.org/pal/ada%40example.org/";

fn answer(properties: &str, status: &str) -> String {
    format!(
        "<A:multistatus xmlns:A=\"DAV:\" xmlns:B=\"urn:ietf:params:xml:ns:caldav\"><A:response><A:href>/pal/ada@example.org/</A:href>\
         <A:propstat><A:prop>{properties}</A:prop><A:status>HTTP/1.1 {status}</A:status></A:propstat></A:response></A:multistatus>"
    )
}

fn set(hrefs: &[&str]) -> String {
    let all: String = hrefs.iter().map(|h| format!("<A:href>{h}</A:href>")).collect();
    format!("<B:calendar-user-address-set>{all}</B:calendar-user-address-set>")
}

fn read(body: &str) -> Option<Vec<String>> {
    addresses(body.as_bytes(), &Origin::parse("https://dav.example.org/").unwrap(), PRINCIPAL)
}

#[test]
fn the_mail_addresses_of_a_person_are_read() {
    let ada = set(&["MAILTO:ada@example.org", "/pal/ada%40example.org/", " mailto:ada%2Blists@example.org ", "urn:uuid:7"]);
    let expected = Some(vec!["ada@example.org".to_string(), "ada+lists@example.org".to_string()]);
    assert_eq!(read(&answer(&ada, "200 OK")), expected);
    assert_eq!(read(&answer(&format!("{ada}<B:calendar-user-type>individual</B:calendar-user-type>"), "200 OK")), expected);
}

#[test]
fn a_group_a_room_and_an_unknown_kind_are_no_person() {
    for kind in ["GROUP", "ROOM", "RESOURCE", "UNKNOWN", "X-TEAM"] {
        let body = format!("{}<B:calendar-user-type>{kind}</B:calendar-user-type>", set(&["mailto:team@example.org"]));
        assert_eq!(read(&answer(&body, "200 OK")), Some(Vec::new()), "{kind}");
    }
}

#[test]
fn what_is_no_plain_mail_address_is_left_out() {
    let odd = [
        "mailto:",
        "mailto:nobody",
        "mailto:a@example.org,b@example.org",
        "mailto:a@example.org?cc=b@example.org",
        "mailto:a%0D%0ABcc:b@example.org",
        "mailto:a%4",
        "mailto:%FF@example.org",
        "mailto:Ada &lt;a@example.org&gt;",
        "https://example.org/a@example.org",
        "a@example.org",
        "mailt\u{f6}:a@example.org",
    ];
    assert_eq!(read(&answer(&set(&odd), "200 OK")), Some(Vec::new()));
    let many: Vec<String> = (0..5_000).map(|n| format!("mailto:n{n}@example.org")).collect();
    let many: Vec<&str> = many.iter().map(String::as_str).collect();
    assert!(read(&answer(&set(&many), "200 OK")).is_none_or(|all| all.len() <= MAX_ADDRESSES));
}

#[test]
fn an_error_is_no_answer_and_a_server_that_has_none_says_so() {
    let ada = set(&["mailto:ada@example.org"]);
    assert_eq!(read(&answer(&ada, "404 Not Found")), Some(Vec::new()));
    assert_eq!(read(&answer(&ada, "503 Service Unavailable")), None);
    let refused = "<d:multistatus xmlns:d=\"DAV:\"><d:response><d:href>/pal/ada%40example.org/</d:href><d:status>HTTP/1.1 403 Forbidden</d:status></d:response></d:multistatus>";
    assert_eq!(read(refused), None);
    // About somebody else than was asked.
    assert_eq!(read(&answer(&ada, "200 OK").replace("/pal/ada@", "/pal/bob@")), None);
    for junk in ["", "<html>Sign in</html>", "\u{0}", "<d:multistatus xmlns:d=\"DAV:\"/>"] {
        assert_eq!(read(junk), None, "{junk:?}");
    }
}
