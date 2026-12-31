use std::time::Duration;

use lemonfiber_adapter_kit::endpoint::form_encoded;
use lemonfiber_fixtures::http::Fake;

use super::super::tests::{asked, client, BASE};

const STARTED_WITH: &str =
    r#"{"save_path":"/downloads/","temp_path":"/downloads/incomplete","auto_tmm_enabled":true}"#;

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
