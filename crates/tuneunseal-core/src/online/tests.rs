use super::crypto::md5_hex;
use super::providers::{
    merge_kugou_web_images, merge_kugou_web_res, parse_cell_size, parse_kugou_search,
    parse_kugou_web_images, parse_kugou_web_res, parse_kuwo_search, parse_netease_search,
    parse_netease_sizes, parse_qq_search, parse_yinyueku_search, parse_yinyueku_url,
};
use super::*;
use crate::test_support::{resp, MockResponse, MockServer};
use serde_json::json;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

fn mock_config(base: &str) -> OnlineConfig {
    OnlineConfig {
        endpoints: OnlineEndpoints {
            kuwo_search: format!("{base}/kuwo/search"),
            kuwo_signed: format!("{base}/kuwo/signed?f=web&type=convert_url_with_sign"),
            kuwo_legacy: format!("{base}/kuwo/legacy?q="),
            kuwo_thirdparty: vec![
                format!("{base}/kw/tp1?id={{id}}"),
                format!("{base}/kw/tp2?id={{id}}"),
            ],
            netease_base: base.to_string(),
            kugou_search: format!("{base}/kugou/search"),
            kugou_web_search: format!("{base}/kugou/web"),
            kugou_cdn: format!("{base}/kugou/cdn"),
            qq_api: format!("{base}/qq/api"),
            yinyueku_api: format!("{base}/yyk/api"),
            thirdparty_qinglvai: format!("{base}/tp/qinglvai?id={{id}}&level={{level}}"),
            thirdparty_vkeys: format!("{base}/tp/vkeys?mid={{mid}}&quality={{quality}}"),
            thirdparty_baka: format!("{base}/tp/baka?server={{server}}&id={{id}}&br={{br}}"),
            thirdparty_haitangw_wy: format!("{base}/tp/wy?id={{id}}&level={{level}}"),
        },
        timeouts: OnlineTimeouts {
            connect: Duration::from_millis(500),
            search: Duration::from_millis(600),
            yinyueku_search: Duration::from_millis(600),
            probe: Duration::from_millis(400),
            yinyueku_probe: Duration::from_millis(400),
            probe_budget: Duration::from_millis(800),
            probe_budget_yinyueku: Duration::from_millis(1000),
            resolve: Duration::from_millis(400),
            audio_probe: Duration::from_millis(300),
            download: Duration::from_secs(2),
            qq_retry_delays: [Duration::ZERO; 3],
        },
    }
}

fn track(source_id: &str, id: &str, format: &str) -> OnlineTrack {
    OnlineTrack {
        source_id: source_id.to_string(),
        id: id.to_string(),
        title: "测试歌曲".into(),
        artist: "歌手".into(),
        album: "专辑".into(),
        duration_ms: 240_000,
        format: format.to_string(),
        size_bytes: 8_000_000,
        cover_url: None,
        stream_url: None,
        playable: false,
        hidden_reason: None,
    }
}

fn probe_response(magic: &[u8], total: u64) -> MockResponse {
    let mut body = magic.to_vec();
    body.resize(64, 0);
    resp(206, "audio/mpeg", body).with_header("Content-Range", &format!("bytes 0-63/{total}"))
}

fn flac_probe(total: u64) -> MockResponse {
    probe_response(b"fLaC", total)
}

fn mp3_probe(total: u64) -> MockResponse {
    probe_response(b"ID3\x04\x00\x00\x00\x00\x00\x0A", total)
}

fn search_options(sources: &[&str], query: &str, config: OnlineConfig) -> OnlineSearchOptions {
    OnlineSearchOptions {
        sources: sources.iter().map(|id| id.to_string()).collect(),
        query: query.to_string(),
        limit: 20,
        config,
    }
}

// ------------------------------------------------------------------ pure parsers

#[test]
fn parses_kuwo_search_fixture() {
    let body = include_str!("../../tests/fixtures/online/kuwo_search.json");
    let mut rows = parse_kuwo_search(body).unwrap();
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[0].source_id, "kuwo");
    assert_eq!(rows[0].id, "1001");
    assert_eq!(rows[0].title, "晴天");
    assert_eq!(rows[0].artist, "周杰伦");
    assert_eq!(rows[0].album, "叶惠美");
    assert_eq!(rows[0].duration_ms, 269_000);
    assert_eq!(rows[0].format, "flac");
    assert!(rows[0].size_bytes > 50_000_000, "{}", rows[0].size_bytes);
    assert_eq!(
        rows[0].cover_url.as_deref(),
        Some("https://img2.kuwo.cn/star/albumcover/500/s3s94/93/211513640.jpg")
    );
    assert_eq!(rows[1].id, "1002");
    assert_eq!(rows[1].format, "mp3");
    assert!(rows[1].size_bytes > 1_000_000 && rows[1].size_bytes < 1_050_000);
    assert_eq!(rows[2].format, "");
    assert_eq!(rows[2].size_bytes, 0);

    rows[0].finalize();
    assert!(rows[0].playable);
    rows[1].finalize();
    assert!(!rows[1].playable);
    assert_eq!(rows[1].hidden_reason, Some(HiddenReason::TrialClip));
    rows[2].finalize();
    assert_eq!(rows[2].hidden_reason, Some(HiddenReason::NoLink));

    assert!(parse_kuwo_search("{}").is_err());
    assert!(parse_kuwo_search("not json").is_err());
}

#[test]
fn minfo_size_parsing_tolerates_dirty_values() {
    assert_eq!(parse_cell_size("43.64Mb"), Some((43.64 * 1_048_576.0) as u64));
    assert_eq!(parse_cell_size("999.06Kb"), Some((999.06 * 1024.0) as u64));
    assert_eq!(parse_cell_size("137.6Kb"), Some((137.6 * 1024.0) as u64));
    assert_eq!(parse_cell_size("1.5Gb"), Some((1.5 * 1_073_741_824.0) as u64));
    assert_eq!(parse_cell_size("zpMb"), None);
    assert_eq!(parse_cell_size(""), None);
    assert_eq!(parse_cell_size("1.2.3Mb"), None);
}

#[test]
fn parses_netease_search_and_batch_sizes() {
    let body = include_str!("../../tests/fixtures/online/netease_search.json");
    let rows = parse_netease_search(body).unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].id, "186016");
    assert_eq!(rows[0].title, "晴天");
    assert_eq!(rows[0].artist, "周杰伦");
    assert_eq!(rows[0].album, "叶惠美");
    assert_eq!(rows[0].duration_ms, 269_000);
    assert_eq!(rows[0].format, "");
    assert_eq!(rows[1].id, "2001");
    assert_eq!(rows[1].artist, "Ikimono Gakari/Guest");
    assert_eq!(rows[1].album, "Single");
    assert_eq!(rows[1].duration_ms, 210_000);

    let sizes = parse_netease_sizes(include_str!(
        "../../tests/fixtures/online/netease_url.json"
    ))
    .unwrap();
    assert_eq!(sizes.get("2001"), Some(&8_523_000));
    assert!(!sizes.contains_key("186016"));

    let bad_code = r#"{"code":400,"result":{"songs":[]}}"#;
    assert!(parse_netease_search(bad_code).is_err());
    assert!(parse_netease_search(r#"{"code":200}"#).is_err());
}

#[test]
fn parses_kugou_search_and_web_enrichment() {
    let body = include_str!("../../tests/fixtures/online/kugou_search.json");
    let mut rows = parse_kugou_search(body).unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].id, "GHI789");
    assert_eq!(rows[0].format, "flac");
    assert_eq!(rows[0].size_bytes, 30_000_000);
    assert_eq!(rows[0].duration_ms, 269_000);
    assert_eq!(rows[0].artist, "周杰伦");
    assert_eq!(rows[1].id, "paidhash");
    assert_eq!(rows[1].format, "");
    assert_eq!(rows[1].size_bytes, 0);

    let web = include_str!("../../tests/fixtures/online/kugou_web.json");
    let res_map = parse_kugou_web_res(web);
    assert!(res_map.contains_key("GHI789"));
    assert!(res_map.contains_key("ABC123"));
    let images = parse_kugou_web_images(web);
    assert_eq!(
        images.get("GHI789").map(String::as_str),
        Some("http://imge.kugou.com/stdmusic/480/cover.jpg")
    );
    merge_kugou_web_res(&mut rows, &res_map);
    merge_kugou_web_images(&mut rows, &images);
    assert_eq!(rows[0].id, "RES000");
    assert_eq!(rows[0].format, "flac");
    assert_eq!(rows[0].size_bytes, 60_000_000);
    assert_eq!(
        rows[0].cover_url.as_deref(),
        Some("http://imge.kugou.com/stdmusic/480/cover.jpg")
    );
    // Only rows that were already downloadable are upgraded by web enrichment.
    assert_eq!(rows[1].id, "paidhash");
    assert_eq!(rows[1].format, "");
    assert!(parse_kugou_search("{}").is_err());
}

#[test]
fn parses_qq_search_fixture() {
    let body = include_str!("../../tests/fixtures/online/qq_search.json");
    let rows = parse_qq_search(body).unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].id, "0039MnYb0qxYhV#M800");
    assert_eq!(rows[0].title, "晴天");
    assert_eq!(rows[0].artist, "周杰伦");
    assert_eq!(rows[0].album, "叶惠美");
    assert_eq!(rows[0].format, "mp3");
    assert_eq!(rows[0].size_bytes, 9_000_000);
    assert_eq!(rows[0].duration_ms, 269_000);
    assert_eq!(
        rows[0].cover_url.as_deref(),
        Some("https://y.gtimg.cn/music/photo_new/T002R500x500M000ALB001.jpg")
    );
    assert_eq!(rows[1].id, "PAIDMID#");
    assert_eq!(rows[1].format, "");
    assert_eq!(rows[1].size_bytes, 0);
    assert_eq!(rows[1].cover_url, None);

    // An empty shell response is a valid empty result; a missing module is an error.
    assert!(parse_qq_search(r#"{"music.search.SearchCgiService.DoSearchForQQMusicMobile":{"data":{"body":{"item_song":[]}}}}"#)
        .unwrap()
        .is_empty());
    assert!(parse_qq_search(r#"{"other":1}"#).is_err());
}

#[test]
fn parses_yinyueku_search_and_url() {
    let body = include_str!("../../tests/fixtures/online/yinyueku_search.json");
    let rows = parse_yinyueku_search(body).unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].id, "netease#186016#sig+/=#l1#p1");
    assert_eq!(rows[0].title, "晴天");
    assert_eq!(rows[0].artist, "周杰伦");
    assert_eq!(rows[0].album, "叶惠美");
    assert_eq!(rows[0].duration_ms, 0);
    assert_eq!(rows[1].id, "tencent#abc#xyz#abc");
    assert_eq!(rows[1].artist, "Ikimono Gakari/Guest");
    assert!(parse_yinyueku_search(r#"{"not":"array"}"#).is_err());

    assert_eq!(
        parse_yinyueku_url(r#"{"url":"https://cdn.example/yyk.mp3"}"#).as_deref(),
        Some("https://cdn.example/yyk.mp3")
    );
    assert_eq!(
        parse_yinyueku_url("https://cdn.example/raw.mp3").as_deref(),
        Some("https://cdn.example/raw.mp3")
    );
    assert_eq!(parse_yinyueku_url(r#"{"url":"None"}"#), None);
    assert_eq!(parse_yinyueku_url(r#"{"url":""}"#), None);
}

#[test]
fn trial_clip_heuristics() {
    // Ported from LenoMusic test/test_trial_clip.leno.
    assert!(!is_trial_clip(240_000, 4_000_000, "mp3"));
    assert!(is_trial_clip(240_000, 480_000, "mp3"));
    assert!(is_trial_clip(300_000, 1_200_000, "mp3"));
    assert!(!is_trial_clip(40_000, 500_000, "mp3"));
    assert!(!is_trial_clip(0, 300_000, "mp3"));
    assert!(!is_trial_clip(240_000, 30_000_000, "flac"));
    assert!(is_trial_clip(240_000, 1_900_000, "flac"));
    assert!(is_trial_clip(240_000, 1_900_000, "wav"));
    assert!(is_trial_clip(240_000, 1_900_000, "ape"));
    assert!(!is_trial_clip(240_000, 0, "mp3"));
}

#[test]
fn filter_terms_fields_and_case_insensitive() {
    // Ported from LenoMusic test/test_search_filter.leno.
    let mut row = track("kuwo", "1", "mp3");
    row.title = "晴天".into();
    row.artist = "周杰伦".into();
    row.album = "叶惠美".into();
    let mut row2 = track("kuwo", "2", "flac");
    row2.title = "Blue Bird".into();
    row2.artist = "Ikimono Gakari".into();
    row2.album = "Single".into();

    assert!(online_filter_matches(&row, ""));
    assert!(online_filter_matches(&row, "   "));
    assert!(online_filter_matches(&row, "晴天"));
    assert!(online_filter_matches(&row, "周杰伦"));
    assert!(online_filter_matches(&row, "叶惠美"));
    assert!(!online_filter_matches(&row, "林俊杰"));
    assert!(online_filter_matches(&row, "晴天 周杰伦"));
    assert!(online_filter_matches(&row, "晴天\u{3000}周杰伦"));
    assert!(!online_filter_matches(&row, "晴天 林俊杰"));
    assert!(online_filter_matches(&row, "歌手:周杰伦"));
    assert!(!online_filter_matches(&row, "歌手:晴天"));
    assert!(online_filter_matches(&row, "专辑:叶惠美"));
    assert!(online_filter_matches(&row, "歌名:晴天"));
    assert!(online_filter_matches(&row, "歌手：周杰伦"));
    assert!(online_filter_matches(&row2, "blue bird"));
    assert!(online_filter_matches(&row2, "ARTIST:ikimono"));
    assert!(online_filter_matches(&row, "title:晴"));
    assert!(online_filter_matches(&row, "album:叶"));
    assert!(online_filter_matches(&row, "乱七八糟:晴天"));
}

#[test]
fn clamp_limit_and_format_helpers() {
    assert_eq!(clamp_online_limit(0), 5);
    assert_eq!(clamp_online_limit(4), 5);
    assert_eq!(clamp_online_limit(5), 5);
    assert_eq!(clamp_online_limit(20), 20);
    assert_eq!(clamp_online_limit(50), 50);
    assert_eq!(clamp_online_limit(51), 50);
    assert_eq!(clamp_online_limit(999), 50);

    assert_eq!(format_size_text(0), "");
    assert_eq!(format_size_text(512 * 1024), "512 KB");
    assert_eq!(format_size_text(10_485_760), "10.00 MB");
    assert_eq!(format_size_text(2_147_483_648), "2.00 GB");

    assert_eq!(ext_from_url("https://x/a.FLAC?token=1"), Some("flac"));
    assert_eq!(ext_from_url("https://x/a.mp3"), Some("mp3"));
    assert_eq!(ext_from_url("https://x/a.mflac"), None);
    assert_eq!(ext_from_url("https://x/stream"), None);

    assert_eq!(
        online_source_ids(),
        vec!["kuwo", "netease", "kugou", "qq", "yinyueku"]
    );
    assert_eq!(online_source_name("qq"), "QQ 音乐");
    assert_eq!(online_source_name("migu"), "migu");
    assert!(!online_source_exists("migu"));

    let mut hidden = track("kuwo", "h1", "");
    hidden.finalize();
    let mut trial = track("kuwo", "h2", "mp3");
    trial.duration_ms = 240_000;
    trial.size_bytes = 400_000;
    trial.finalize();
    let mut ok = track("kuwo", "h3", "mp3");
    ok.finalize();
    let counts = online_hidden_counts(&[hidden, trial, ok]);
    assert_eq!(counts, (1, 1));
}

// ------------------------------------------------------------------ orchestration

#[test]
fn search_online_validates_empty_query_and_sources() {
    let server = MockServer::start();
    let config = mock_config(server.base_url());
    let events = Arc::new(Mutex::new(Vec::new()));
    let events_c = events.clone();
    let result = search_online(
        &search_options(&["kuwo"], "   ", config.clone()),
        move |event| events_c.lock().unwrap().push(event),
    );
    assert!(result.tracks.is_empty());
    assert!(result.errors.is_empty());
    let result = search_online(
        &search_options(&[], "晴天", config),
        |_| {},
    );
    assert!(result.tracks.is_empty());
    assert!(server.requests().is_empty(), "no request may be sent");
    let events = events.lock().unwrap();
    assert_eq!(events.len(), 1);
    assert!(matches!(events[0], OnlineSearchEvent::Done(_)));
}

#[test]
fn search_online_all_five_sources_probe_and_filter() {
    let server = MockServer::start();
    let base = server.base_url();
    let config = mock_config(base);
    server.add(
        "/kuwo/search",
        resp(200, "application/json", include_str!("../../tests/fixtures/online/kuwo_search.json")),
    );
    server.add(
        "/weapi/search/get",
        resp(200, "application/json", include_str!("../../tests/fixtures/online/netease_search.json")),
    );
    server.add(
        "/weapi/song/enhance/player/url/v1",
        resp(200, "application/json", include_str!("../../tests/fixtures/online/netease_url.json")),
    );
    server.add(
        "/tp/qinglvai",
        resp(
            200,
            "application/json",
            json!({"code":0,"data":{"song":{"url":format!("{base}/media/netease-probe.flac"),"size":30_000_000}}})
                .to_string(),
        ),
    );
    server.add(
        "/kugou/search",
        resp(200, "application/json", include_str!("../../tests/fixtures/online/kugou_search.json")),
    );
    server.add(
        "/kugou/web",
        resp(200, "application/json", include_str!("../../tests/fixtures/online/kugou_web.json")),
    );
    server.add("/tp/baka", resp(502, "text/plain", b"bad gateway".to_vec()));
    server.add(
        "/qq/api",
        resp(200, "application/json", include_str!("../../tests/fixtures/online/qq_search.json")),
    );
    server.add(
        "/tp/vkeys",
        resp(
            200,
            "application/json",
            json!({"data":{"url":format!("{base}/media/qq-probe.mp3")}}).to_string(),
        ),
    );
    server.add("/media/qq-probe.mp3", resp(200, "audio/mpeg", vec![b'M'; 2_000_000]));
    server.add_body_route(
        "/yyk/api",
        "types=search",
        resp(
            200,
            "application/json",
            include_str!("../../tests/fixtures/online/yinyueku_search.json"),
        ),
    );
    server.add_body_route(
        "/yyk/api",
        "id=186016",
        resp(
            200,
            "application/json",
            json!({"url":format!("{base}/media/yyk1.mp3")}).to_string(),
        ),
    );
    server.add_body_route(
        "/yyk/api",
        "id=abc",
        resp(
            200,
            "application/json",
            json!({"url":format!("{base}/media/yyk2.flac")}).to_string(),
        ),
    );
    server.add("/media/yyk1.mp3", resp(200, "audio/mpeg", vec![b'a'; 3_000_000]));
    server.add("/media/yyk2.flac", resp(200, "audio/flac", vec![b'b'; 4_000_000]));

    let events = Arc::new(Mutex::new(Vec::new()));
    let events_c = events.clone();
    let mut options = search_options(
        &["kuwo", "netease", "kugou", "qq", "yinyueku"],
        "晴天",
        config.clone(),
    );
    options.limit = 999; // clamped to 50 before any request
    let result = search_online(&options, move |event| {
        events_c.lock().unwrap().push(event);
    });

    assert!(result.errors.is_empty(), "errors: {:?}", result.errors);
    assert_eq!(result.tracks.len(), 11);
    let (no_link, trial) = online_hidden_counts(&result.tracks);
    assert_eq!((no_link, trial), (2, 1));
    assert_eq!(result.tracks.iter().filter(|track| track.playable).count(), 8);

    // Kuwo rows: one playable flac, one trial clip, one without size (hidden).
    let kuwo: Vec<&OnlineTrack> = result
        .tracks
        .iter()
        .filter(|track| track.source_id == "kuwo")
        .collect();
    assert_eq!(kuwo.len(), 3);
    assert!(kuwo[0].playable);
    assert_eq!(kuwo[0].format, "flac");
    assert_eq!(kuwo[1].hidden_reason, Some(HiddenReason::TrialClip));
    assert_eq!(kuwo[2].hidden_reason, Some(HiddenReason::NoLink));

    // NetEase: official batch size + third-party probe for the missing row.
    let netease: Vec<&OnlineTrack> = result
        .tracks
        .iter()
        .filter(|track| track.source_id == "netease")
        .collect();
    assert_eq!(netease.len(), 2);
    assert_eq!(netease[0].id, "186016");
    assert_eq!(netease[0].format, "flac");
    assert_eq!(netease[0].size_bytes, 30_000_000);
    assert!(netease[0].playable);
    assert_eq!(netease[1].id, "2001");
    assert_eq!(netease[1].format, "mp3");
    assert_eq!(netease[1].size_bytes, 8_523_000);

    // Kugou: web Res upgrade + cover; paid row failed probe stays hidden.
    let kugou: Vec<&OnlineTrack> = result
        .tracks
        .iter()
        .filter(|track| track.source_id == "kugou")
        .collect();
    assert_eq!(kugou.len(), 2);
    assert_eq!(kugou[0].id, "RES000");
    assert_eq!(kugou[0].size_bytes, 60_000_000);
    assert_eq!(
        kugou[0].cover_url.as_deref(),
        Some("http://imge.kugou.com/stdmusic/480/cover.jpg")
    );
    assert!(kugou[0].playable);
    assert_eq!(kugou[1].hidden_reason, Some(HiddenReason::NoLink));

    // QQ: free row playable from official sizes; paid row filled by third-party probe.
    let qq: Vec<&OnlineTrack> = result
        .tracks
        .iter()
        .filter(|track| track.source_id == "qq")
        .collect();
    assert_eq!(qq.len(), 2);
    assert_eq!(qq[0].id, "0039MnYb0qxYhV#M800");
    assert!(qq[0].playable);
    assert_eq!(qq[1].id, "PAIDMID#");
    assert_eq!(qq[1].format, "mp3");
    assert_eq!(qq[1].size_bytes, 2_000_000);
    assert_eq!(qq[1].stream_url.as_deref(), Some(format!("{base}/media/qq-probe.mp3").as_str()));
    assert!(qq[1].playable);

    // Yinyueku: both rows probed via direct link + HEAD length.
    let yyk: Vec<&OnlineTrack> = result
        .tracks
        .iter()
        .filter(|track| track.source_id == "yinyueku")
        .collect();
    assert_eq!(yyk.len(), 2);
    assert_eq!(yyk[0].format, "mp3");
    assert_eq!(yyk[0].size_bytes, 3_000_000);
    assert_eq!(yyk[1].format, "flac");
    assert_eq!(yyk[1].size_bytes, 4_000_000);
    assert!(yyk.iter().all(|track| track.playable));

    // Progressive events: five SourceFinished + one Done.
    let events = events.lock().unwrap();
    assert_eq!(events.len(), 6);
    assert_eq!(
        events
            .iter()
            .filter(|event| matches!(event, OnlineSearchEvent::SourceFinished { .. }))
            .count(),
        5
    );
    assert!(matches!(events.last(), Some(OnlineSearchEvent::Done(_))));

    // Limit is clamped to 50 and the keyword is percent-encoded.
    let requests = server.requests();
    assert!(
        requests
            .iter()
            .any(|line| line.contains("/kuwo/search") && line.contains("rn=50") && line.contains("all=%E6%99%B4%E5%A4%A9")),
        "requests: {requests:?}"
    );
}

#[test]
fn search_online_partial_failure_and_timeout() {
    let server = MockServer::start();
    let base = server.base_url();
    let mut config = mock_config(base);
    config.timeouts.search = Duration::from_millis(250);
    server.add(
        "/kuwo/search",
        resp(200, "application/json", include_str!("../../tests/fixtures/online/kuwo_search.json")),
    );
    server.add("/kugou/search", resp(500, "text/plain", b"boom".to_vec()));
    server.add(
        "/qq/api",
        resp(200, "application/json", b"{}".to_vec()).with_delay(Duration::from_millis(1200)),
    );

    let events = Arc::new(Mutex::new(Vec::new()));
    let events_c = events.clone();
    let started = Instant::now();
    let result = search_online(
        &search_options(&["kuwo", "kugou", "qq"], "晴天", config),
        move |event| {
            events_c.lock().unwrap().push(event);
        },
    );
    let elapsed = started.elapsed();

    assert_eq!(result.tracks.len(), 3, "kuwo rows must not be affected");
    assert_eq!(result.errors.len(), 2);
    let kugou_err = result
        .errors
        .iter()
        .find(|error| error.source_id == "kugou")
        .unwrap();
    assert!(kugou_err.message.contains("500"), "{}", kugou_err.message);
    let qq_err = result
        .errors
        .iter()
        .find(|error| error.source_id == "qq")
        .unwrap();
    assert!(qq_err.message.contains("超时"), "{}", qq_err.message);
    assert!(
        elapsed < Duration::from_secs(3),
        "single-source timeout must not block the whole search: {elapsed:?}"
    );
    let events = events.lock().unwrap();
    assert_eq!(events.len(), 4);
    assert!(events.iter().any(|event| matches!(
        event,
        OnlineSearchEvent::SourceFinished { source_id, error: Some(_), .. } if source_id == "kugou"
    )));
    assert!(events.iter().any(|event| matches!(
        event,
        OnlineSearchEvent::SourceFinished { source_id, error: Some(_), .. } if source_id == "qq"
    )));
}

#[test]
fn probe_stage_respects_total_budget() {
    let server = MockServer::start();
    let base = server.base_url();
    let mut config = mock_config(base);
    config.timeouts.probe = Duration::from_millis(400);
    config.timeouts.probe_budget = Duration::from_millis(300);
    config.timeouts.search = Duration::from_millis(600);
    config.timeouts.resolve = Duration::from_millis(400);
    let songs: Vec<serde_json::Value> = (0..120)
        .map(|i| {
            json!({
                "id": 10_000 + i,
                "name": format!("慢歌{i}"),
                "artists": [{"name": "歌手"}],
                "album": {"name": "专辑"},
                "duration": 200_000
            })
        })
        .collect();
    server.add(
        "/weapi/search/get",
        resp(200, "application/json", json!({"code":200,"result":{"songs":songs}}).to_string()),
    );
    server.add("/weapi/song/enhance/player/url/v1", resp(200, "application/json", b"{\"data\":[]}".to_vec()));
    // Quota exhausted immediately after a slow response; the mp3 fallback fails fast.
    server.add(
        "/tp/qinglvai",
        resp(200, "application/json", b"{\"code\":42903}".to_vec()).with_delay(Duration::from_millis(200)),
    );
    server.add("/tp/wy", resp(500, "text/plain", b"fail".to_vec()));

    let started = Instant::now();
    let result = search_online(
        &search_options(&["netease"], "慢歌", config),
        |_| {},
    );
    let elapsed = started.elapsed();
    assert_eq!(result.tracks.len(), 120);
    let (no_link, trial) = online_hidden_counts(&result.tracks);
    assert_eq!(trial, 0);
    assert!(no_link >= 60, "budget must stop probing: hidden={no_link}");
    assert!(
        elapsed < Duration::from_millis(1200),
        "probe budget was not enforced: {elapsed:?}"
    );
}

#[test]
fn probe_deadline_stops_slow_fallback_chain() {
    let server = MockServer::start();
    let base = server.base_url();
    let mut config = mock_config(base);
    config.timeouts.probe = Duration::from_millis(1500);
    config.timeouts.probe_budget = Duration::from_millis(300);
    config.timeouts.search = Duration::from_millis(600);
    config.timeouts.resolve = Duration::from_millis(1500);
    let songs: Vec<serde_json::Value> = (0..24)
        .map(|i| {
            json!({
                "id": 20_000 + i,
                "name": format!("慢歌{i}"),
                "artists": [{"name": "歌手"}],
                "album": {"name": "专辑"},
                "duration": 200_000
            })
        })
        .collect();
    server.add(
        "/weapi/search/get",
        resp(200, "application/json", json!({"code":200,"result":{"songs":songs}}).to_string()),
    );
    server.add(
        "/weapi/song/enhance/player/url/v1",
        resp(200, "application/json", b"{\"data\":[]}".to_vec()),
    );
    // Every fallback request hangs well past the total probe budget.
    server.add(
        "/tp/qinglvai",
        resp(
            200,
            "application/json",
            json!({"code":0,"data":{"song":{"url":"","size":0}}}).to_string(),
        )
        .with_delay(Duration::from_millis(2000)),
    );
    server.add(
        "/tp/wy",
        resp(500, "text/plain", b"fail".to_vec()).with_delay(Duration::from_millis(2000)),
    );

    let started = Instant::now();
    let result = search_online(&search_options(&["netease"], "慢歌", config), |_| {});
    let elapsed = started.elapsed();
    assert_eq!(result.tracks.len(), 24);
    assert!(result.tracks.iter().all(|track| !track.playable));
    assert!(
        elapsed < Duration::from_millis(300 + 500),
        "probe deadline was not shared across fallback requests: {elapsed:?}"
    );
    let requests = server.requests();
    let qing = requests
        .iter()
        .filter(|line| line.contains("/tp/qinglvai"))
        .count();
    let wy = requests.iter().filter(|line| line.contains("/tp/wy")).count();
    assert!(
        qing > 0 && qing <= PROBE_THREADS,
        "fallback chain must stop after deadline: qinglvai={qing}"
    );
    assert_eq!(wy, 0, "haitangw fallback must be skipped after deadline");
}

#[test]
fn probe_requests_use_head_only() {
    let server = MockServer::start();
    let base = server.base_url();
    let config = mock_config(base.clone());
    let songs = json!([{
        "id": 77,
        "name": "探针",
        "artists": [{"name": "歌手"}],
        "album": {"name": "专辑"},
        "duration": 200_000
    }]);
    server.add(
        "/weapi/search/get",
        resp(200, "application/json", json!({"code":200,"result":{"songs":songs}}).to_string()),
    );
    server.add(
        "/weapi/song/enhance/player/url/v1",
        resp(200, "application/json", b"{\"data\":[]}".to_vec()),
    );
    server.add(
        "/tp/qinglvai",
        resp(
            200,
            "application/json",
            json!({"code":0,"data":{"song":{"url":format!("{base}/media/probe.mp3"),"size":0}}})
                .to_string(),
        ),
    );
    server.add(
        "/media/probe.mp3",
        resp(206, "audio/mpeg", Vec::new()).with_content_length(2_000_000),
    );

    let result = search_online(&search_options(&["netease"], "探针", config), |_| {});
    assert!(result.errors.is_empty(), "{:?}", result.errors);
    assert_eq!(result.tracks[0].size_bytes, 2_000_000);
    assert!(result.tracks[0].playable);

    let requests = server.requests();
    let media: Vec<&String> = requests
        .iter()
        .filter(|line| line.contains("/media/probe.mp3"))
        .collect();
    assert_eq!(media.len(), 1, "requests: {requests:?}");
    assert!(media.iter().all(|line| line.starts_with("HEAD ")), "{media:?}");
    assert!(
        !requests
            .iter()
            .any(|line| line.starts_with("GET ") && line.contains("/media/")),
        "probe stage must never issue a body GET: {requests:?}"
    );
}

#[test]
fn qq_probe_degrades_past_oversized_tiers() {
    let server = MockServer::start();
    let base = server.base_url();
    let config = mock_config(base.clone());
    let search = json!({
        "music.search.SearchCgiService.DoSearchForQQMusicMobile": {
            "data": { "body": { "item_song": [{
                "mid": "BIGMID",
                "name": "晴天",
                "singer": [{"name": "周杰伦"}],
                "album": {"name": "叶惠美", "mid": ""},
                "interval": 269,
                "pay": {"pay_down": 1},
                "file": {"size_128mp3": 4_000_000}
            }]}}
        }
    });
    server.add("/qq/api", resp(200, "application/json", search.to_string()));
    server.add_target(
        "/tp/vkeys?mid=BIGMID&quality=14",
        resp(
            200,
            "application/json",
            json!({"data":{"url":format!("{base}/media/qq14.flac")}}).to_string(),
        ),
    );
    server.add_target(
        "/tp/vkeys?mid=BIGMID&quality=13",
        resp(
            200,
            "application/json",
            json!({"data":{"url":format!("{base}/media/qq13.flac")}}).to_string(),
        ),
    );
    server.add(
        "/media/qq14.flac",
        resp(206, "audio/flac", Vec::new()).with_content_length(186_980_254),
    );
    server.add(
        "/media/qq13.flac",
        resp(206, "audio/flac", Vec::new()).with_content_length(31_168_013),
    );

    let result = search_online(&search_options(&["qq"], "晴天", config), |_| {});
    assert!(result.errors.is_empty(), "{:?}", result.errors);
    let row = &result.tracks[0];
    assert!(row.playable, "{row:?}");
    assert_eq!(row.size_bytes, 31_168_013);
    assert_eq!(
        row.stream_url.as_deref(),
        Some(format!("{base}/media/qq13.flac").as_str())
    );
    let requests = server.requests();
    assert!(!requests
        .iter()
        .any(|line| line.contains("/tp/vkeys?mid=BIGMID&quality=12")));
    let media: Vec<&String> = requests
        .iter()
        .filter(|line| line.contains("/media/qq"))
        .collect();
    assert!(media.iter().all(|line| line.starts_with("HEAD ")), "{media:?}");
}

#[test]
fn qq_probe_hides_when_all_tiers_exceed_limit() {
    let server = MockServer::start();
    let base = server.base_url();
    let config = mock_config(base.clone());
    let search = json!({
        "music.search.SearchCgiService.DoSearchForQQMusicMobile": {
            "data": { "body": { "item_song": [{
                "mid": "BIGMID",
                "name": "大文件",
                "singer": [{"name": "歌手"}],
                "album": {"name": "专辑", "mid": ""},
                "interval": 269,
                "pay": {"pay_down": 1},
                "file": {"size_128mp3": 4_000_000}
            }]}}
        }
    });
    server.add("/qq/api", resp(200, "application/json", search.to_string()));
    server.add(
        "/tp/vkeys",
        resp(
            200,
            "application/json",
            json!({"data":{"url":format!("{base}/media/huge.flac")}}).to_string(),
        ),
    );
    server.add(
        "/media/huge.flac",
        resp(206, "audio/flac", Vec::new()).with_content_length(186_980_254),
    );

    let result = search_online(&search_options(&["qq"], "大文件", config), |_| {});
    let row = &result.tracks[0];
    assert!(!row.playable);
    assert_eq!(row.hidden_reason, Some(HiddenReason::NoLink));
    assert_eq!(row.stream_url, None);
    let requests = server.requests();
    assert_eq!(
        requests
            .iter()
            .filter(|line| line.contains("/tp/vkeys"))
            .count(),
        6,
        "all quality tiers should be tried: {requests:?}"
    );
}

#[test]
fn qq_resolve_degrades_past_oversized_tiers() {
    let server = MockServer::start();
    let base = server.base_url();
    let config = mock_config(base.clone());
    server.add("/qq/api", resp(200, "application/json", b"{}".to_vec()));
    server.add_target(
        "/tp/vkeys?mid=mid&quality=14",
        resp(
            200,
            "application/json",
            json!({"data":{"url":format!("{base}/media/qq14.flac")}}).to_string(),
        ),
    );
    server.add_target(
        "/tp/vkeys?mid=mid&quality=13",
        resp(
            200,
            "application/json",
            json!({"data":{"url":format!("{base}/media/qq13.flac")}}).to_string(),
        ),
    );
    server.add(
        "/media/qq14.flac",
        resp(206, "audio/flac", Vec::new()).with_content_length(186_980_254),
    );
    server.add(
        "/media/qq13.flac",
        resp(206, "audio/flac", Vec::new()).with_content_length(31_168_013),
    );
    let link = resolve_online_stream_url("qq", &track("qq", "mid#F000", "flac"), &config).unwrap();
    assert_eq!(link, format!("{base}/media/qq13.flac"));
    let requests = server.requests();
    assert!(!requests
        .iter()
        .any(|line| line.contains("/tp/vkeys?mid=mid&quality=12")));
    let media: Vec<&String> = requests
        .iter()
        .filter(|line| line.contains("/media/qq"))
        .collect();
    assert!(!media.is_empty(), "requests: {requests:?}");
    assert!(media.iter().all(|line| line.starts_with("HEAD ")), "{media:?}");
}

#[test]
fn qq_empty_after_retry_clears_previous_error() {
    let server = MockServer::start();
    let base = server.base_url();
    let config = mock_config(base);
    server.add_sequence(
        "/qq/api",
        vec![
            resp(500, "text/plain", b"retry me".to_vec()),
            resp(
                200,
                "application/json",
                b"{\"music.search.SearchCgiService.DoSearchForQQMusicMobile\":{}}".to_vec(),
            ),
        ],
    );
    let result = search_online(&search_options(&["qq"], "空结果", config), |_| {});
    assert!(result.errors.is_empty(), "{:?}", result.errors);
    assert!(result.tracks.is_empty(), "{:?}", result.tracks);
    let requests = server.requests();
    assert_eq!(
        requests.iter().filter(|line| line.contains("/qq/api")).count(),
        4,
        "requests: {requests:?}"
    );
}

#[test]
fn stage_b_rejects_trial_and_oversized_sizes_for_other_sources() {
    // NetEase: known preview-clip size reported by the third-party API.
    let server = MockServer::start();
    let base = server.base_url();
    let config = mock_config(base.clone());
    let songs = json!([{
        "id": 77,
        "name": "试听",
        "artists": [{"name": "歌手"}],
        "album": {"name": "专辑"},
        "duration": 200_000
    }]);
    server.add(
        "/weapi/search/get",
        resp(200, "application/json", json!({"code":200,"result":{"songs":songs}}).to_string()),
    );
    server.add(
        "/weapi/song/enhance/player/url/v1",
        resp(200, "application/json", b"{\"data\":[]}".to_vec()),
    );
    server.add(
        "/tp/qinglvai",
        resp(
            200,
            "application/json",
            json!({"code":0,"data":{"song":{"url":format!("{base}/media/trial.mp3"),"size":252_992}}})
                .to_string(),
        ),
    );
    server.add(
        "/media/trial.mp3",
        resp(206, "audio/mpeg", Vec::new()).with_content_length(252_992),
    );
    let result = search_online(&search_options(&["netease"], "试听", config), |_| {});
    assert!(!result.tracks[0].playable);
    assert_eq!(result.tracks[0].hidden_reason, Some(HiddenReason::NoLink));

    // Yinyueku: duration is unknown, so only the HEAD size can reject it.
    let server = MockServer::start();
    let base = server.base_url();
    let config = mock_config(base.clone());
    server.add_body_route(
        "/yyk/api",
        "types=search",
        resp(
            200,
            "application/json",
            json!([{"id":"1","name":"超大","artist":["歌手"],"album":"专辑","source":"netease","sign":"s"}])
                .to_string(),
        ),
    );
    server.add_body_route(
        "/yyk/api",
        "id=1",
        resp(
            200,
            "application/json",
            json!({"url":format!("{base}/media/yyk-huge.mp3")}).to_string(),
        ),
    );
    server.add(
        "/media/yyk-huge.mp3",
        resp(206, "audio/mpeg", Vec::new()).with_content_length(150_000_000),
    );
    let result = search_online(&search_options(&["yinyueku"], "超大", config), |_| {});
    assert!(!result.tracks[0].playable);
    assert_eq!(result.tracks[0].hidden_reason, Some(HiddenReason::NoLink));

    // Kugou: paid hash resolved via baka to an oversized file.
    let server = MockServer::start();
    let base = server.base_url();
    let config = mock_config(base.clone());
    let search = json!({"status":1,"data":{"info":[{
        "hash":"paidhash",
        "songname":"超大",
        "singername":"歌手",
        "album_name":"专辑",
        "duration":200,
        "filesize":3_000_000,
        "pay_type":1,
        "price":200,
        "privilege":1,
        "320hash":"",
        "sqhash":""
    }]}});
    server.add("/kugou/search", resp(200, "application/json", search.to_string()));
    server.add("/kugou/web", resp(200, "application/json", b"{\"data\":{\"lists\":[]}}".to_vec()));
    server.add_target(
        "/tp/baka?server=kugou&id=paidhash&br=2000",
        resp(302, "text/plain", Vec::new())
            .with_header("Location", &format!("{base}/media/kg-huge.mp3")),
    );
    server.add(
        "/media/kg-huge.mp3",
        resp(206, "audio/mpeg", Vec::new()).with_content_length(150_000_000),
    );
    let mut options = search_options(&["kugou"], "超大", config);
    options.limit = 5;
    let result = search_online(&options, |_| {});
    assert!(!result.tracks[0].playable);
    assert_eq!(result.tracks[0].hidden_reason, Some(HiddenReason::NoLink));

    // Declared stage-A sizes over the limit are also hidden by finalize().
    let mut declared = track("kuwo", "huge", "flac");
    declared.size_bytes = crate::sources::AUDIO_MAX_BYTES + 1;
    declared.finalize();
    assert!(!declared.playable);
    assert_eq!(declared.hidden_reason, Some(HiddenReason::NoLink));
}

// ------------------------------------------------------------------ direct links & fallbacks

#[test]
fn kuwo_signed_link_validates_audio_head() {
    let server = MockServer::start();
    let base = server.base_url();
    let config = mock_config(base);
    server.add(
        "/kuwo/signed",
        resp(
            200,
            "application/json",
            json!({"code":200,"data":{"url":format!("{base}/media/good.flac"),"format":"flac","bitrate":2000}})
                .to_string(),
        ),
    );
    server.add("/media/good.flac", flac_probe(5_000_000));
    let row = track("kuwo", "1001", "flac");
    let link = resolve_online_stream_url("kuwo", &row, &config).unwrap();
    assert_eq!(link, format!("{base}/media/good.flac"));
    let requests = server.requests();
    assert!(requests.iter().any(|line| line.contains("/kuwo/signed") && line.contains("br=2000kflac")));
    assert!(requests.iter().any(|line| line.contains("/media/good.flac")));
}

#[test]
fn kuwo_rejects_encrypted_or_trial_preview_and_falls_back() {
    let server = MockServer::start();
    let base = server.base_url();
    let config = mock_config(base);
    // Signed endpoint keeps returning an encrypted container (.mflac).
    server.add(
        "/kuwo/signed",
        resp(
            200,
            "application/json",
            json!({"code":200,"data":{"url":format!("{base}/media/enc.mflac"),"format":"mflac","bitrate":20501}})
                .to_string(),
        ),
    );
    server.add("/kuwo/legacy", resp(200, "text/plain", b"format=mp3\n".to_vec()));
    server.add(
        "/kw/tp1",
        resp(
            200,
            "application/json",
            json!({"data":{"url":format!("{base}/media/tp.mp3")}}).to_string(),
        ),
    );
    server.add("/media/tp.mp3", mp3_probe(2_000_000));
    let row = track("kuwo", "2002", "flac");
    let link = resolve_online_stream_url("kuwo", &row, &config).unwrap();
    assert_eq!(link, format!("{base}/media/tp.mp3"));
    let requests = server.requests();
    assert!(requests.iter().any(|line| line.contains("/kw/tp1")));

    // Trial/hint audio sizes and tiny files are rejected.
    let server = MockServer::start();
    let base = server.base_url();
    let config = mock_config(base);
    server.add(
        "/kuwo/signed",
        resp(
            200,
            "application/json",
            json!({"code":200,"data":{"url":format!("{base}/media/trial.flac"),"format":"flac","bitrate":2000}})
                .to_string(),
        ),
    );
    server.add("/media/trial.flac", flac_probe(252_992));
    server.add(
        "/kw/tp1",
        resp(
            200,
            "application/json",
            json!({"data":{"url":format!("{base}/media/small.mp3")}}).to_string(),
        ),
    );
    server.add("/media/small.mp3", mp3_probe(50_000));
    let err = resolve_online_stream_url("kuwo", &track("kuwo", "2003", "flac"), &config).unwrap_err();
    assert!(err.to_string().contains("未找到可播放的音频地址"), "{err}");
}

#[test]
fn kuwo_legacy_des_fallback_and_thirdparty_second_probe() {
    let server = MockServer::start();
    let base = server.base_url();
    let config = mock_config(base);
    server.add("/kuwo/signed", resp(500, "text/plain", b"err".to_vec()));
    server.add(
        "/kuwo/legacy",
        resp(
            200,
            "text/plain",
            format!("format=mp3\nurl={base}/media/legacy.mp3?bitrate$128&x=1\n").into_bytes(),
        ),
    );
    server.add("/media/legacy.mp3", mp3_probe(2_000_000));
    let link = resolve_online_stream_url("kuwo", &track("kuwo", "3001", "mp3"), &config).unwrap();
    assert_eq!(link, format!("{base}/media/legacy.mp3?bitrate"));
    let requests = server.requests();
    assert!(requests
        .iter()
        .any(|line| line.contains("/kuwo/legacy?q=") && !line.ends_with("q= HTTP/1.1")));

    // Both third-party entries are tried; the second one succeeds.
    let server = MockServer::start();
    let base = server.base_url();
    let config = mock_config(base);
    server.add("/kuwo/signed", resp(500, "text/plain", b"err".to_vec()));
    server.add("/kw/tp1", resp(500, "text/plain", b"err".to_vec()));
    server.add(
        "/kw/tp2",
        resp(
            200,
            "application/json",
            json!({"data":{"url":format!("{base}/media/tp2.mp3")}}).to_string(),
        ),
    );
    server.add("/media/tp2.mp3", mp3_probe(2_000_000));
    let link = resolve_online_stream_url("kuwo", &track("kuwo", "3002", "mp3"), &config).unwrap();
    assert_eq!(link, format!("{base}/media/tp2.mp3"));
}

#[test]
fn netease_official_url_and_thirdparty_fallbacks() {
    let server = MockServer::start();
    let base = server.base_url();
    let config = mock_config(base);
    server.add(
        "/weapi/song/enhance/player/url/v1",
        resp(200, "application/json", include_str!("../../tests/fixtures/online/netease_url.json")),
    );
    server.add(
        "/tp/qinglvai",
        resp(
            200,
            "application/json",
            json!({"code":0,"data":{"song":{"url":format!("{base}/media/n.flac"),"size":30_000_000}}})
                .to_string(),
        ),
    );
    server.add(
        "/tp/wy",
        resp(
            200,
            "application/json",
            json!({"data":{"url":format!("{base}/media/wy.mp3")}}).to_string(),
        ),
    );

    let row = track("netease", "2001", "mp3");
    let link = resolve_online_stream_url("netease", &row, &config).unwrap();
    assert_eq!(link, "https://cdn.example.com/2001.mp3");

    // Official has no URL for id 77 -> third-party qinglvai.
    let row = track("netease", "77", "mp3");
    let link = resolve_online_stream_url("netease", &row, &config).unwrap();
    assert_eq!(link, format!("{base}/media/n.flac"));
    // A pre-resolved stream URL is reused without further network calls.
    let before = server.requests().len();
    let mut probed = track("netease", "77", "flac");
    probed.stream_url = Some(format!("{base}/media/pre.flac"));
    assert_eq!(
        resolve_online_stream_url("netease", &probed, &config).unwrap(),
        format!("{base}/media/pre.flac")
    );
    assert_eq!(server.requests().len(), before);

    // Quota exhausted (42903) -> haitangw mp3 fallback.
    let server = MockServer::start();
    let base = server.base_url();
    let config = mock_config(base);
    server.add(
        "/weapi/song/enhance/player/url/v1",
        resp(200, "application/json", b"{\"data\":[]}".to_vec()),
    );
    server.add(
        "/tp/qinglvai",
        resp(200, "application/json", b"{\"code\":42903}".to_vec()),
    );
    server.add(
        "/tp/wy",
        resp(
            200,
            "application/json",
            json!({"data":{"url":format!("{base}/media/wy.mp3")}}).to_string(),
        ),
    );
    let link = resolve_online_stream_url("netease", &track("netease", "77", "mp3"), &config).unwrap();
    assert_eq!(link, format!("{base}/media/wy.mp3"));
}

#[test]
fn kugou_cdn_and_baka_meting_fallback() {
    let server = MockServer::start();
    let base = server.base_url();
    let config = mock_config(base);
    server.add(
        "/kugou/cdn",
        resp(
            200,
            "application/json",
            json!({"status":1,"mp3Url":[format!("{base}/media/kg.flac")]}).to_string(),
        ),
    );
    let link = resolve_online_stream_url("kugou", &track("kugou", "abc123", "flac"), &config).unwrap();
    assert_eq!(link, format!("{base}/media/kg.flac"));
    let expected_key = md5_hex(b"abc123kgcloudv2");
    let requests = server.requests();
    assert!(
        requests
            .iter()
            .any(|line| line.contains("/kugou/cdn") && line.contains("hash=abc123") && line.contains(&format!("key={expected_key}"))),
        "requests: {requests:?}"
    );

    // Paid hash (status=2) -> baka meting; br=2000 fails, br=999000 redirects.
    let server = MockServer::start();
    let base = server.base_url();
    let config = mock_config(base);
    server.add("/kugou/cdn", resp(200, "application/json", b"{\"status\":2}".to_vec()));
    server.add_target(
        "/tp/baka?server=kugou&id=paidhash&br=2000",
        resp(502, "text/plain", b"bad".to_vec()),
    );
    server.add_target(
        "/tp/baka?server=kugou&id=paidhash&br=999000",
        resp(302, "text/plain", Vec::new()).with_header("Location", &format!("{base}/media/baka.flac")),
    );
    let link = resolve_online_stream_url("kugou", &track("kugou", "paidhash", ""), &config).unwrap();
    assert_eq!(link, format!("{base}/media/baka.flac"));
}

#[test]
fn qq_vkey_tier_fallback_and_thirdparty_fallbacks() {
    // F000 fails, M800 fails, M500 succeeds.
    let server = MockServer::start();
    let base = server.base_url();
    let config = mock_config(base);
    server.add_body_route(
        "/qq/api",
        "M500",
        resp(
            200,
            "application/json",
            json!({"music.vkey.GetVkey.UrlGetVkey":{"data":{"sip":["https://sip.example/"],"midurlinfo":[{"purl":"M500mid.mp3"}]}}})
                .to_string(),
        ),
    );
    let link = resolve_online_stream_url("qq", &track("qq", "mid#F000", "flac"), &config).unwrap();
    assert_eq!(link, "https://sip.example/M500mid.mp3");

    // All official tiers empty -> vkeys third-party API.
    let server = MockServer::start();
    let base = server.base_url();
    let config = mock_config(base);
    server.add("/qq/api", resp(200, "application/json", b"{}".to_vec()));
    server.add(
        "/tp/vkeys",
        resp(
            200,
            "application/json",
            json!({"data":{"url":format!("{base}/media/vkeys.mp3")}}).to_string(),
        ),
    );
    server.add(
        "/media/vkeys.mp3",
        resp(206, "audio/mpeg", Vec::new()).with_content_length(2_000_000),
    );
    let link = resolve_online_stream_url("qq", &track("qq", "mid#F000", "flac"), &config).unwrap();
    assert_eq!(link, format!("{base}/media/vkeys.mp3"));

    // vkeys empty -> baka meting redirect.
    let server = MockServer::start();
    let base = server.base_url();
    let config = mock_config(base);
    server.add("/qq/api", resp(200, "application/json", b"{}".to_vec()));
    server.add("/tp/vkeys", resp(200, "application/json", b"{\"data\":{\"url\":\"\"}}".to_vec()));
    server.add_target(
        "/tp/baka?server=tencent&id=mid&br=999000",
        resp(302, "text/plain", Vec::new()).with_header("Location", &format!("{base}/media/baka.mp3")),
    );
    server.add(
        "/media/baka.mp3",
        resp(206, "audio/mpeg", Vec::new()).with_content_length(2_000_000),
    );
    let link = resolve_online_stream_url("qq", &track("qq", "mid#F000", "flac"), &config).unwrap();
    assert_eq!(link, format!("{base}/media/baka.mp3"));
}

#[test]
fn yinyueku_direct_url() {
    let server = MockServer::start();
    let base = server.base_url();
    let config = mock_config(base);
    server.add_body_route(
        "/yyk/api",
        "id=186016",
        resp(
            200,
            "application/json",
            json!({"url":"https://cdn.example.com/yyk.mp3"}).to_string(),
        ),
    );
    let link = resolve_online_stream_url(
        "yinyueku",
        &track("yinyueku", "netease#186016#sig+/=#l1#p1", ""),
        &config,
    )
    .unwrap();
    assert_eq!(link, "https://cdn.example.com/yyk.mp3");
    assert!(server
        .requests()
        .iter()
        .any(|line| line.contains("/yyk/api")));
}

// ------------------------------------------------------------------ audio cache

#[test]
fn acquire_online_audio_caches_and_cleans_up_failures() {
    let server = MockServer::start();
    let base = server.base_url();
    let config = mock_config(base);
    server.add("/media/song.mp3", resp(200, "audio/mpeg", vec![b'x'; 64 * 1024]));
    server.add("/media/short.mp3", resp(200, "audio/mpeg", vec![b'x'; 1024]));
    server.add("/media/broken.mp3", resp(500, "text/plain", b"oops".to_vec()));
    let cache = tempfile::tempdir().unwrap();

    let mut row = track("kuwo", "1001", "mp3");
    row.stream_url = Some(format!("{base}/media/song.mp3"));
    let first = acquire_online_audio(&row, cache.path(), &config).unwrap();
    assert!(first.exists());
    assert!(first.starts_with(cache.path().join("remote").join("kuwo")));
    assert_eq!(first.extension().and_then(|ext| ext.to_str()), Some("mp3"));
    assert_eq!(std::fs::metadata(&first).unwrap().len(), 64 * 1024);
    assert_eq!(
        server
            .requests()
            .iter()
            .filter(|line| line.contains("/media/song.mp3"))
            .count(),
        1
    );

    // Replaying the same track hits cache even if the stream URL differs (the
    // cache key depends only on source id + track id).
    let mut replay = row.clone();
    replay.stream_url = Some(format!("{base}/media/never-requested.mp3"));
    let second = acquire_online_audio(&replay, cache.path(), &config).unwrap();
    assert_eq!(first, second);
    assert_eq!(
        server
            .requests()
            .iter()
            .filter(|line| line.contains("/media/song.mp3"))
            .count(),
        1
    );
    assert!(!server
        .requests()
        .iter()
        .any(|line| line.contains("/media/never-requested.mp3")));

    // HTTP failure leaves no partial file.
    let mut broken = track("kuwo", "broken", "mp3");
    broken.stream_url = Some(format!("{base}/media/broken.mp3"));
    let err = acquire_online_audio(&broken, cache.path(), &config).unwrap_err();
    assert!(err.to_string().contains("HTTP"), "{err}");
    let dir = cache.path().join("remote").join("kuwo");
    let names: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    assert!(!names.iter().any(|name| name.ends_with(".part")), "{names:?}");
    assert_eq!(names.len(), 1, "only the cached good track remains: {names:?}");

    // Hint/tiny audio is rejected and not kept in the cache.
    let mut short = track("kuwo", "short", "mp3");
    short.stream_url = Some(format!("{base}/media/short.mp3"));
    let err = acquire_online_audio(&short, cache.path(), &config).unwrap_err();
    assert!(err.to_string().contains("音频过短"), "{err}");
    let names: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names.len(), 1, "tiny file must be removed: {names:?}");

    // Unknown source is rejected before any I/O.
    let unknown = track("migu", "1", "mp3");
    assert!(acquire_online_audio(&unknown, cache.path(), &config).is_err());
}
