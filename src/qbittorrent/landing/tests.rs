use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use axum::http::{HeaderValue, StatusCode};
use lemonfiber_adapter_kit::credential::{Account, AccountHolding};
use lemonfiber_adapter_kit::endpoint::form_encoded;
use lemonfiber_adapter_kit::testing::{answered, request, KEY};
use lemonfiber_contract::wire::{ACT, OPERATORS};
use lemonfiber_fixtures::http::{Answer, Fake};

use super::super::tests::{asked, client, BASE, IN, OUT};
use super::super::Qbittorrent;
use crate::adapter::kit;

const STARTED_WITH: &str =
    r#"{"save_path":"/downloads/","temp_path":"/downloads/incomplete","auto_tmm_enabled":true}"#;

const A_MOMENT: Duration = Duration::from_millis(1);

const LONG_AFTER: Duration = Duration::from_millis(100);

fn set(http: &Fake) -> Vec<Option<String>> {
    asked(http)
        .into_iter()
        .filter(|(_, url, _)| *url == format!("{BASE}/api/v2/app/setPreferences"))
        .map(|(_, _, body)| body)
        .collect()
}

#[tokio::test]
async fn the_folders_qbittorrent_started_with_outside_the_data_folder_become_ones_below_it() {
    let (qbittorrent, http) = client(vec![(200, STARTED_WITH), (200, "")]);
    assert!(qbittorrent.land_in_data().await.is_ok());
    let wanted = serde_json::json!({
        "save_path": "/data/downloads/complete",
        "temp_path": "/data/downloads/incomplete",
    })
    .to_string();
    assert_eq!(set(&http), [Some(form_encoded(&[("json", &wanted)]))]);
}

#[tokio::test]
async fn a_folder_somebody_chose_stays_and_the_other_one_is_still_changed() {
    let (qbittorrent, http) = client(vec![
        (
            200,
            r#"{"save_path":"/data/mine","temp_path":"/downloads/incomplete/"}"#,
        ),
        (200, ""),
    ]);
    assert!(qbittorrent.land_in_data().await.is_ok());
    let wanted = r#"{"temp_path":"/data/downloads/incomplete"}"#;
    assert_eq!(set(&http), [Some(form_encoded(&[("json", wanted)]))]);
}

#[tokio::test]
async fn nothing_is_changed_where_both_were_chosen_or_torrents_would_move_with_them() {
    for held in [
        r#"{"save_path":"/data/mine","temp_path":"/data/unfinished"}"#,
        r#"{"save_path":"/downloads/films","temp_path":""}"#,
        r#"{"save_path":"/downloads/","temp_path":"/downloads/incomplete","save_path_changed_tmm_enabled":true}"#,
    ] {
        let (qbittorrent, http) = client(vec![(200, held)]);
        assert!(qbittorrent.land_in_data().await.is_ok());
        assert_eq!(asked(&http).len(), 1, "{held}");
    }
}

#[tokio::test]
async fn it_looks_again_until_qbittorrent_can_be_asked_and_then_no_more() {
    let (qbittorrent, http) = client(vec![(500, ""), (200, STARTED_WITH), (200, "")]);
    qbittorrent.landing(Duration::from_millis(1)).await;
    assert_eq!(asked(&http).len(), 3);
}

/// The account held, by the last letter of its password.
struct Changing(Mutex<char>);

impl AccountHolding for Changing {
    fn account(&self) -> Result<Account, String> {
        Ok(Account {
            username: "admin".to_owned(),
            password: ('a'..=*self.0.lock().unwrap_or_else(PoisonError::into_inner)).collect(),
        })
    }
}

#[tokio::test]
async fn an_account_qbittorrent_refused_or_is_shut_to_is_not_presented_again() {
    for refusing in [(401, ""), (200, "Fails."), (403, "banned")] {
        let (qbittorrent, http) = client(vec![OUT, refusing]);
        let looking = tokio::time::timeout(LONG_AFTER, qbittorrent.landing(A_MOMENT));
        assert!(looking.await.is_err(), "{refusing:?}");
        assert_eq!(asked(&http).len(), 2, "{refusing:?}");
    }
}

#[tokio::test]
async fn it_looks_again_once_another_account_is_held() {
    let http = Fake::in_turn(
        [(401, ""), IN, (200, STARTED_WITH), (200, "")]
            .map(|(status, body)| Answer::reply(status, body))
            .into(),
    );
    let held = Arc::new(Changing(Mutex::new('h')));
    let qbittorrent = Qbittorrent::new(http.clone(), BASE, held.clone());
    let looking = tokio::time::timeout(LONG_AFTER, qbittorrent.landing(A_MOMENT));
    assert!(looking.await.is_err());
    *held.0.lock().unwrap_or_else(PoisonError::into_inner) = 'p';
    qbittorrent.landing(A_MOMENT).await;
    assert_eq!(set(&http).len(), 1);
}

#[tokio::test]
async fn it_looks_again_once_an_act_of_the_operator_s_had_the_account_taken() {
    let (qbittorrent, http) = client(vec![
        OUT,
        (401, ""),
        IN,
        (200, "[]"),
        (200, "[]"),
        (200, STARTED_WITH),
        (200, ""),
    ]);
    let qbittorrent = Arc::new(qbittorrent);
    let looking = tokio::time::timeout(LONG_AFTER, qbittorrent.landing(A_MOMENT));
    assert!(looking.await.is_err());
    let mut acting = request(
        "POST",
        "/lemonfiber/download.torrent/v1/transfers",
        Some(KEY),
        "{}",
    );
    acting
        .headers_mut()
        .insert(ACT, HeaderValue::from_static(OPERATORS));
    let router = kit(KEY.to_owned(), Arc::clone(&qbittorrent)).router();
    assert_eq!(answered(router, acting).await.0, StatusCode::OK);
    qbittorrent.landing(A_MOMENT).await;
    assert_eq!(set(&http).len(), 1);
}
