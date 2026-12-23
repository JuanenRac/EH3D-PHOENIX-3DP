// =============================================================================
// EH3D-PHOENIX-3DP - crates/p3dp-link/src/digest.rs
// Copyright (C) 2026 JuanenRac (Electro Hobby 3D) <electrohobby3d@gmail.com>
// GPL-3.0-or-later - see LICENSE
// =============================================================================
//! HTTP Digest authentication (RFC 7616 with MD5), which the public description of PrusaLink gives as one of its two ways in. [`DigestTransport`] wraps any transport: it
//! answers the challenge of a `401` and keeps it for the next requests. The password never travels, only a hash of it; the rest of the request travels in the clear on
//! plain HTTP all the same.

use crate::error::LinkError;
use crate::transport::{HttpRequest, HttpResponse, HttpTransport, Method};
use p3dp_core::Secret;
use p3dp_formats::md5::md5;
use std::time::{SystemTime, UNIX_EPOCH};

/// The longest challenge that is read.
const MAX_CHALLENGE: usize = 2048;

/// What a server asks in its challenge.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Challenge {
    pub realm: String,
    pub nonce: String,
    pub opaque: Option<String>,
    /// Whether the server offers `qop=auth`.
    pub qop_auth: bool,
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn hash(text: &str) -> String {
    hex(&md5(text.as_bytes()))
}

/// The `name=value` pairs after `Digest `, with the quotes of a value taken off.
fn params(text: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut chars = text.chars().peekable();
    loop {
        while chars.peek().is_some_and(|c| *c == ',' || c.is_whitespace()) {
            chars.next();
        }
        let mut name = String::new();
        while chars.peek().is_some_and(|c| *c != '=' && *c != ',') {
            name.extend(chars.next());
        }
        if chars.next() != Some('=') {
            if name.is_empty() {
                return out;
            }
            continue;
        }
        let mut value = String::new();
        if chars.peek() == Some(&'"') {
            chars.next();
            while let Some(c) = chars.next() {
                match c {
                    '"' => break,
                    '\\' => value.extend(chars.next()),
                    c => value.push(c),
                }
            }
        } else {
            while chars.peek().is_some_and(|c| *c != ',') {
                value.extend(chars.next());
            }
        }
        out.push((
            name.trim().to_ascii_lowercase(),
            value.trim_end().to_string(),
        ));
    }
}

/// A value that may go inside quotes in a header.
fn quotable(value: &str) -> bool {
    value.len() <= 512
        && !value
            .chars()
            .any(|c| c == '"' || c == '\\' || c.is_control())
}

impl Challenge {
    /// Reads the value of a `WWW-Authenticate` header. `None` for another scheme, another algorithm than MD5, or a challenge that cannot be answered safely.
    pub fn parse(header: &str) -> Option<Challenge> {
        if header.len() > MAX_CHALLENGE || !header.get(..7)?.eq_ignore_ascii_case("digest ") {
            return None;
        }
        let all = params(&header[7..]);
        let get = |k: &str| all.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone());
        if get("algorithm").is_some_and(|a| !a.eq_ignore_ascii_case("md5")) {
            return None;
        }
        let qop = get("qop");
        let qop_auth = qop
            .as_deref()
            .is_some_and(|q| q.split(',').any(|w| w.trim().eq_ignore_ascii_case("auth")));
        if qop.is_some() && !qop_auth {
            return None;
        }
        let c = Challenge {
            realm: get("realm")?,
            nonce: get("nonce")?,
            opaque: get("opaque"),
            qop_auth,
        };
        (quotable(&c.realm) && quotable(&c.nonce) && c.opaque.as_deref().is_none_or(quotable))
            .then_some(c)
    }

    /// The value of the `Authorization` header for one request. `count` is how many requests have used this nonce, from 1.
    pub fn answer(
        &self,
        user: &str,
        password: &Secret,
        method: Method,
        path: &str,
        count: u32,
        cnonce: &str,
    ) -> String {
        let ha1 = hash(&format!("{user}:{}:{}", self.realm, password.expose()));
        let ha2 = hash(&format!("{}:{path}", method.name()));
        let nc = format!("{count:08x}");
        let response = if self.qop_auth {
            hash(&format!("{ha1}:{}:{nc}:{cnonce}:auth:{ha2}", self.nonce))
        } else {
            hash(&format!("{ha1}:{}:{ha2}", self.nonce))
        };
        let mut h = format!(
            "Digest username=\"{user}\", realm=\"{}\", nonce=\"{}\", uri=\"{path}\", response=\"{response}\"",
            self.realm, self.nonce
        );
        if self.qop_auth {
            h.push_str(&format!(", qop=auth, nc={nc}, cnonce=\"{cnonce}\""));
        }
        if let Some(o) = &self.opaque {
            h.push_str(&format!(", opaque=\"{o}\""));
        }
        h
    }
}

/// A transport that signs in with Digest.
pub struct DigestTransport<T: HttpTransport> {
    inner: T,
    user: String,
    password: Secret,
    challenge: Option<Challenge>,
    count: u32,
    /// A harmless path that is asked for the challenge before a request with a body, so that a file is not sent twice.
    probe: String,
}

impl<T: HttpTransport> DigestTransport<T> {
    pub fn new(
        inner: T,
        user: &str,
        password: Secret,
        probe: &str,
    ) -> Result<DigestTransport<T>, LinkError> {
        if user.is_empty() || user.len() > 64 || !quotable(user) || user.contains(':') {
            return Err(LinkError::Invalid(
                "the user name of the printer is not allowed: 1 to 64 characters, no quotes and no colon"
                    .to_string(),
            ));
        }
        Ok(DigestTransport {
            inner,
            user: user.to_string(),
            password,
            challenge: None,
            count: 0,
            probe: probe.to_string(),
        })
    }

    pub fn inner(&self) -> &T {
        &self.inner
    }

    fn signed(&mut self, req: &HttpRequest) -> Result<HttpResponse, LinkError> {
        let Some(c) = &self.challenge else {
            return self.inner.send(req);
        };
        self.count = self.count.wrapping_add(1);
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let cnonce = hash(&format!("{now}:{}:{}", self.count, c.nonce));
        let value = c.answer(
            &self.user,
            &self.password,
            req.method,
            &req.path,
            self.count,
            &cnonce[..16],
        );
        self.inner
            .send(&req.clone().header("Authorization", &value))
    }

    /// Takes the challenge of a `401`, if it has one that can be answered.
    fn learn(&mut self, r: &HttpResponse) -> bool {
        if r.status != 401 {
            return false;
        }
        let Some(c) = r.challenge.as_deref().and_then(Challenge::parse) else {
            return false;
        };
        self.challenge = Some(c);
        self.count = 0;
        true
    }
}

impl<T: HttpTransport> HttpTransport for DigestTransport<T> {
    fn send(&mut self, req: &HttpRequest) -> Result<HttpResponse, LinkError> {
        if self.password.is_empty() {
            return self.inner.send(req);
        }
        if self.challenge.is_none() && !req.body.is_empty() {
            let probe = HttpRequest::new(Method::Get, &self.probe);
            let r = self.inner.send(&probe)?;
            self.learn(&r);
        }
        let r = self.signed(req)?;
        // a 401 did nothing on the printer, so the request may be sent once more with the new challenge
        if self.learn(&r) {
            return self.signed(req);
        }
        Ok(r)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    #[test]
    fn the_example_of_the_rfc_gives_the_response_of_the_rfc() {
        let c = Challenge::parse(
            r#"Digest realm="testrealm@host.com", qop="auth,auth-int", nonce="dcd98b7102dd2f0e8b11d0f600bfb0c093", opaque="5ccc069c403ebaf9f0171e9517f40e41""#,
        )
        .unwrap();
        let h = c.answer(
            "Mufasa",
            &Secret::new("Circle Of Life"),
            Method::Get,
            "/dir/index.html",
            1,
            "0a4f113b",
        );
        assert!(
            h.contains(r#"response="6629fae49393a05397450978507c4ef1""#),
            "{h}"
        );
        assert!(h.contains("nc=00000001") && h.contains("opaque="), "{h}");
        assert!(!h.contains("Circle"), "{h}");
    }

    #[test]
    fn a_challenge_that_cannot_be_answered_is_not_taken() {
        for bad in [
            "Basic realm=\"x\"",
            "Digest nonce=\"n\"",
            "Digest realm=\"r\"",
            "Digest realm=\"r\", nonce=\"n\", algorithm=SHA-256",
            "Digest realm=\"r\", nonce=\"n\", qop=\"auth-int\"",
            "Digest realm=\"r\\\"x\", nonce=\"n\"",
        ] {
            assert!(Challenge::parse(bad).is_none(), "{bad}");
        }
        let plain = Challenge::parse("digest realm=r, nonce=n, algorithm=MD5").unwrap();
        assert!(!plain.qop_auth);
        let h = plain.answer("u", &Secret::new("p"), Method::Put, "/a", 1, "c");
        assert!(!h.contains("qop") && !h.contains("cnonce"), "{h}");
    }

    struct Script {
        replies: VecDeque<HttpResponse>,
        seen: Vec<HttpRequest>,
    }

    impl HttpTransport for Script {
        fn send(&mut self, req: &HttpRequest) -> Result<HttpResponse, LinkError> {
            self.seen.push(req.clone());
            self.replies.pop_front().ok_or(LinkError::NoConnection)
        }
    }

    fn reply(status: u16, challenge: Option<&str>) -> HttpResponse {
        HttpResponse {
            status,
            body: Vec::new(),
            challenge: challenge.map(str::to_string),
        }
    }

    const ASK: Option<&str> = Some("Digest realm=\"Printer API\", nonce=\"abc\", qop=\"auth\"");

    fn digest(replies: Vec<HttpResponse>) -> DigestTransport<Script> {
        let script = Script {
            replies: replies.into(),
            seen: Vec::new(),
        };
        DigestTransport::new(script, "maker", Secret::new("pw-1"), "/api/version").unwrap()
    }

    #[test]
    fn a_challenge_is_answered_once_and_kept_for_the_next_request() {
        let mut t = digest(vec![reply(401, ASK), reply(200, None), reply(200, None)]);
        let get = HttpRequest::new(Method::Get, "/api/v1/status");
        assert_eq!(t.send(&get).unwrap().status, 200);
        assert_eq!(t.send(&get).unwrap().status, 200);
        let seen = &t.inner().seen;
        assert_eq!(seen.len(), 3);
        assert!(seen[0].header_value("authorization").is_none());
        assert!(seen[2]
            .header_value("authorization")
            .unwrap()
            .contains("nc=00000002"));
    }

    #[test]
    fn a_wrong_password_is_tried_twice_at_most_and_stays_a_401() {
        let mut t = digest(vec![reply(401, ASK), reply(401, ASK), reply(200, None)]);
        let get = HttpRequest::new(Method::Get, "/api/v1/status");
        assert_eq!(t.send(&get).unwrap().status, 401);
        assert_eq!(t.inner().seen.len(), 2);
    }

    #[test]
    fn a_body_is_sent_only_after_the_challenge_is_known() {
        let mut t = digest(vec![reply(401, ASK), reply(201, None)]);
        let put =
            HttpRequest::new(Method::Put, "/api/v1/files/local/a.gcode").body(b"G28".to_vec());
        assert_eq!(t.send(&put).unwrap().status, 201);
        let seen = &t.inner().seen;
        assert_eq!(seen[0].path, "/api/version");
        assert!(seen[0].body.is_empty());
        assert!(seen[1].header_value("authorization").is_some());
    }

    #[test]
    fn a_user_name_that_would_break_the_header_is_refused() {
        for bad in ["", "a\"b", "a:b", "a\nb"] {
            let script = Script {
                replies: VecDeque::new(),
                seen: Vec::new(),
            };
            assert!(DigestTransport::new(script, bad, Secret::new("x"), "/").is_err());
        }
    }
}
