//! qBittorrent, the torrent client, asked through its web UI API signed in as the account
//! lemonfiber wrote for this adapter.

use std::sync::Arc;
use std::time::Duration;

use lemonfiber_adapter_kit::credential::{Account, AccountHolding};
use lemonfiber_adapter_kit::endpoint::{form_encoded, Endpoint};
use lemonfiber_adapter_kit::signing::{CountedBy, Held, Judged, Limits, Session, Signing};
use lemonfiber_ports::http::{Http, Method, Request, Response};
use lemonfiber_ports::service::Failure;
use serde_json::{Map, Value};

mod fetching;
mod filing;
mod landing;
mod peering;
mod seeding;
mod throttling;
mod transfers;

/// What every failure is blamed on.
pub const SERVICE: &str = "qbittorrent";

const API: &str = "/api/v2";

const LOGIN: &str = "/auth/login";

const VERSION: &str = "/app/version";

const PREFERENCES: &str = "/app/preferences";

const SET_PREFERENCES: &str = "/app/setPreferences";

const TORRENTS: &str = "/torrents/info";

const SIGNED_OUT: u16 = 403;

const SIGNED_IN: u16 = 204;

const REFUSED: u16 = 401;

const TAKEN: &str = "Ok.";

const FAILS: &str = "Fails.";

const SET_COOKIE: &str = "set-cookie";

const COOKIE: &str = "Cookie";

const NO_CREDENTIAL: &str = "this adapter holds no credential for qBittorrent";

const UNREAD_SIGN_IN: &str =
    "qBittorrent said neither that it took the sign-in nor that it did not";

/// When qBittorrent bans whoever signs in: at the fifth wrong password in a row, for an hour, and it
/// forgets fewer only once it takes one or is started again.
const LIMITS: Limits = Limits {
    shuts_out_at: 5,
    counted_by: CountedBy::WhoeverAsks,
    counts_for: None,
    forgets_once_taken: true,
    at_once: 3,
    shut_for: Duration::from_secs(60 * 60),
    rates: &[],
};

const CONTENT_TYPE: &str = "Content-Type";

const FORM: &str = "application/x-www-form-urlencoded";

/// A client for one qBittorrent, signed in to with the credential `held` supplies.
pub struct Qbittorrent {
    endpoint: Endpoint,
    held: Arc<dyn AccountHolding>,
    signing: Signing,
    session: Session<String>,
}

impl Qbittorrent {
    /// The qBittorrent reached at `base` over `http`, signed in to with what `held`
    /// supplies.
    #[must_use]
    pub fn new(
        http: Arc<dyn Http>,
        base: impl Into<String>,
        held: Arc<dyn AccountHolding>,
    ) -> Self {
        Self {
            endpoint: Endpoint::new(http, base, SERVICE),
            held,
            signing: Signing::new(LIMITS),
            session: Session::default(),
        }
    }

    /// Whether qBittorrent's web UI answers, signed in or not. Where nothing does, it may have been
    /// started again since, and an account it refused is presented to it once more.
    pub async fn answers(&self) -> bool {
        let answer = self
            .endpoint
            .send(&self.request(Method::Get, VERSION, None))
            .await;
        if answer.is_err() {
            self.signing.away();
        }
        answer.is_ok_and(|response| response.is_success() || response.status == SIGNED_OUT)
    }

    fn credential(&self) -> Result<Account, Failure> {
        self.held.account().map_err(|why| {
            self.endpoint
                .refused_after(NO_CREDENTIAL, &self.endpoint.refused(&why))
        })
    }

    fn request(&self, method: Method, path: &str, form: Option<&[(&str, &str)]>) -> Request {
        Request {
            method,
            url: self.endpoint.url(&format!("{API}{path}")),
            headers: form
                .map(|_| (CONTENT_TYPE.to_owned(), FORM.to_owned()))
                .into_iter()
                .collect(),
            body: form.map(form_encoded),
            pinned: None,
            deadline: None,
        }
    }

    /// The cookies of the session `account` opens, none where qBittorrent asks for none.
    async fn login(&self, account: &Account) -> Result<String, Failure> {
        let request = self.request(
            Method::Post,
            LOGIN,
            Some(&[
                ("username", account.username.as_str()),
                ("password", account.password.as_str()),
            ]),
        );
        let answer = self
            .signing
            .presenting(&presented(account), self.endpoint.hand(&request), judged)
            .await
            .map_err(|held| self.endpoint.held(held))?;
        match judged(&answer) {
            Judged::Taken => answer.map(|response| cookies(&response)),
            Judged::Refused => Err(self.endpoint.unauthorised()),
            Judged::Shut => Err(self.endpoint.held(Held::Shut)),
            Judged::Away | Judged::Nothing => {
                self.endpoint.expect_success(&answer?)?;
                Err(self.endpoint.refused_itself(UNREAD_SIGN_IN))
            }
        }
    }

    async fn asked(
        &self,
        method: Method,
        path: &str,
        form: Option<&[(&str, &str)]>,
    ) -> Result<Response, Failure> {
        let account = self.credential()?;
        let request = self.request(method, path, form);
        let session = self.opened(&account, None).await?;
        let response = self.endpoint.send(&within(&request, &session)).await?;
        if response.status != SIGNED_OUT {
            return Ok(response);
        }
        let session = self.opened(&account, Some(&session)).await?;
        self.endpoint.send(&within(&request, &session)).await
    }

    /// The session held for `account`, or one opened where it is `stale` or there is none.
    async fn opened(&self, account: &Account, stale: Option<&String>) -> Result<String, Failure> {
        self.session
            .open(&presented(account), stale, self.login(account))
            .await
    }

    async fn read<T: serde::de::DeserializeOwned>(
        &self,
        path: &str,
        whenever: &str,
    ) -> Result<T, Failure> {
        let response = self.asked(Method::Get, path, None).await?;
        self.endpoint.decode(&response, whenever)
    }

    async fn wrote(&self, path: &str, form: &[(&str, &str)]) -> Result<(), Failure> {
        let response = self.asked(Method::Post, path, Some(form)).await?;
        self.endpoint.expect_success(&response)
    }

    async fn prefer(&self, preferences: Map<String, Value>) -> Result<(), Failure> {
        let asked = Value::Object(preferences).to_string();
        self.wrote(SET_PREFERENCES, &[("json", &asked)]).await
    }
}

fn presented(account: &Account) -> [&str; 2] {
    [&account.username, &account.password]
}

/// What the answer to a sign-in says of the account.
fn judged(answer: &Result<Response, Failure>) -> Judged {
    let Ok(response) = answer else {
        return Judged::Away;
    };
    let said = response.body.trim();
    match response.status {
        SIGNED_IN => Judged::Taken,
        REFUSED => Judged::Refused,
        SIGNED_OUT => Judged::Shut,
        _ if !response.is_success() => Judged::Nothing,
        _ if said == TAKEN => Judged::Taken,
        _ if said == FAILS => Judged::Refused,
        _ => Judged::Nothing,
    }
}

/// Each cookie `response` sets, as a request carries them.
fn cookies(response: &Response) -> String {
    response
        .headers
        .iter()
        .filter(|(name, _)| name.eq_ignore_ascii_case(SET_COOKIE))
        .filter_map(|(_, cookie)| cookie.split(';').next())
        .map(str::trim)
        .collect::<Vec<_>>()
        .join("; ")
}

/// `request` within the session whose cookies are `session`.
fn within(request: &Request, session: &str) -> Request {
    let mut within = request.clone();
    if !session.is_empty() {
        within.headers.push((COOKIE.to_owned(), session.to_owned()));
    }
    within
}

#[cfg(test)]
mod tests;
