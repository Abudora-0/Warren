use super::*;
use crate::testing::FakeServer;

const NOW: i64 = 1_000;

const PASSING: &str = r#"{"total_count":3,"check_runs":[
  {"name":"build","status":"completed","conclusion":"success","head_sha":"abc","html_url":"https://x/1"},
  {"name":"test","status":"completed","conclusion":"success","head_sha":"abc","html_url":"https://x/2"},
  {"name":"lint","status":"completed","conclusion":"skipped","head_sha":"abc","html_url":"https://x/3"}]}"#;
const NO_STATUSES: &str = r#"{"state":"pending","sha":"abc","total_count":0,"statuses":[]}"#;
const RELEASE: &str = r#"{"tag_name":"v1.2.0","name":"Spring","html_url":"https://x/r","published_at":"2026-03-01T10:00:00Z","prerelease":false}"#;
const RUNS: &str = r#"{"workflow_runs":[
  {"head_sha":"abc","status":"completed","conclusion":"success"},
  {"head_sha":"def","status":"completed","conclusion":"failure"},
  {"head_sha":"def","status":"completed","conclusion":"success"},
  {"head_sha":"old","status":"completed","conclusion":"cancelled"},
  {"head_sha":"new","status":"in_progress","conclusion":null}]}"#;

const CHECKS: &str = "/repos/amy/app/commits/main/check-runs";
const STATUS: &str = "/repos/amy/app/commits/main/status";
const LATEST: &str = "/repos/amy/app/releases/latest";
const WORKFLOWS: &str = "/repos/amy/app/actions/runs";

fn urls(server: &FakeServer) -> Urls {
    Urls {
        web: server.url(),
        api: server.url(),
    }
}

fn target() -> Target<'static> {
    Target {
        owner: "amy",
        repo: "app",
        reference: "main",
        branch: Some("main"),
    }
}

fn ask(server: &FakeServer, memory: &Memory) -> Result<Outcome> {
    refresh(
        &Http::new(),
        &urls(server),
        "gho_secret",
        "github.com/amy",
        memory,
        &target(),
        NOW,
    )
}

fn report(server: &FakeServer) -> CiReport {
    match ask(server, &Memory::default()).unwrap() {
        Outcome::Report(report) => *report,
        Outcome::Limited(until) => panic!("limited until {until}"),
    }
}

fn checks_with(runs: &str) -> FakeServer {
    FakeServer::start(&[
        (CHECKS, &[(200, runs)]),
        (STATUS, &[(200, NO_STATUSES)]),
        (LATEST, &[(200, RELEASE)]),
        (WORKFLOWS, &[(200, RUNS)]),
    ])
}

#[test]
fn passing_checks_with_a_release_and_per_commit_results() {
    let found = report(&checks_with(PASSING));

    assert_eq!(found.state, CiState::Passing);
    assert_eq!(found.summary, "All checks passed (2)");
    assert_eq!(found.sha.as_deref(), Some("abc"));
    assert!(found.failing.is_empty());
    let release = found.release.unwrap();
    assert_eq!(release.tag, "v1.2.0");
    assert_eq!(release.name.as_deref(), Some("Spring"));
    assert_eq!(found.checked_at, NOW);
    // A commit with a failed and a passed run counts as failed. Cancelled runs say nothing.
    let by_commit: Vec<_> = found
        .commits
        .iter()
        .map(|c| (c.sha.as_str(), c.state))
        .collect();
    assert_eq!(
        by_commit,
        [
            ("abc", CiState::Passing),
            ("def", CiState::Failing),
            ("new", CiState::Running)
        ]
    );
}

#[test]
fn one_failing_check_fails_the_repo_and_is_named() {
    let runs = PASSING.replace(
        r#""name":"test","status":"completed","conclusion":"success""#,
        r#""name":"test","status":"completed","conclusion":"failure""#,
    );

    let found = report(&checks_with(&runs));

    assert_eq!(found.state, CiState::Failing);
    assert_eq!(found.summary, "1 of 2 checks failed");
    assert_eq!(found.failing[0].name, "test");
    assert_eq!(found.failing[0].url.as_deref(), Some("https://x/2"));
}

#[test]
fn a_failure_outweighs_a_run_still_going() {
    let runs = r#"{"check_runs":[
      {"name":"a","status":"in_progress","conclusion":null,"head_sha":"abc"},
      {"name":"b","status":"completed","conclusion":"timed_out","head_sha":"abc"}]}"#;

    assert_eq!(report(&checks_with(runs)).state, CiState::Failing);
}

#[test]
fn a_check_still_going_shows_as_running() {
    let runs = PASSING.replace(
        r#""status":"completed","conclusion":"success","head_sha":"abc","html_url":"https://x/2""#,
        r#""status":"queued","conclusion":null,"head_sha":"abc","html_url":"https://x/2""#,
    );

    let found = report(&checks_with(&runs));

    assert_eq!(found.state, CiState::Running);
    assert_eq!(found.summary, "1 of 2 checks still running");
}

#[test]
fn nothing_to_report_is_none_not_passing() {
    let server = FakeServer::start(&[
        (CHECKS, &[(200, r#"{"total_count":0,"check_runs":[]}"#)]),
        (STATUS, &[(200, NO_STATUSES)]),
        (LATEST, &[(404, r#"{"message":"Not Found"}"#)]),
        (WORKFLOWS, &[(200, r#"{"workflow_runs":[]}"#)]),
    ]);

    let found = report(&server);

    assert_eq!(found.state, CiState::None);
    assert!(found.release.is_none() && found.commits.is_empty());
}

#[test]
fn older_tools_report_through_commit_statuses() {
    let statuses = r#"{"state":"failure","sha":"abc","total_count":2,"statuses":[
      {"context":"ci/legacy","state":"failure","target_url":"https://x/l"},
      {"context":"ci/other","state":"success","target_url":null}]}"#;
    let server = FakeServer::start(&[
        (CHECKS, &[(200, r#"{"check_runs":[]}"#)]),
        (STATUS, &[(200, statuses)]),
        (LATEST, &[(404, "{}")]),
        (WORKFLOWS, &[(404, "{}")]),
    ]);

    let found = report(&server);

    assert_eq!(found.state, CiState::Failing);
    assert_eq!(found.failing[0].name, "ci/legacy");
}

#[test]
fn a_rate_limit_is_reported_with_when_to_try_again_and_remembered() {
    let headers: &[(&str, &str)] = &[
        ("X-RateLimit-Remaining", "0"),
        ("X-RateLimit-Reset", "5000"),
    ];
    let body = r#"{"message":"API rate limit exceeded"}"#;
    let server = FakeServer::start_with_headers(&[], &[(CHECKS, &[(403, headers, body)])]);
    let memory = Memory::default();

    let outcome = ask(&server, &memory).unwrap();

    assert!(matches!(outcome, Outcome::Limited(5000)));
    assert_eq!(memory.limited(NOW), Some(5000));
    assert_eq!(memory.limited(6000), None);
    memory.clear();
    assert_eq!(memory.limited(NOW), None);
}

#[test]
fn a_secondary_limit_waits_as_long_as_github_says() {
    let headers: &[(&str, &str)] = &[("Retry-After", "30")];
    let server = FakeServer::start_with_headers(
        &[],
        &[(
            CHECKS,
            &[(
                403,
                headers,
                r#"{"message":"You have exceeded a secondary rate limit"}"#,
            )],
        )],
    );

    let outcome = ask(&server, &Memory::default()).unwrap();

    assert!(matches!(outcome, Outcome::Limited(until) if until == NOW + 30));
}

#[test]
fn a_refusal_that_is_not_the_limit_means_the_checks_are_unavailable() {
    for status in [403, 404] {
        let server = FakeServer::start(&[(CHECKS, &[(status, r#"{"message":"Not Found"}"#)])]);

        let found = report(&server);

        assert_eq!(found.state, CiState::Unavailable, "{status}");
        assert!(found.summary.contains("would not show"));
    }
}

#[test]
fn a_refused_sign_in_asks_for_a_new_one() {
    let server = FakeServer::start(&[(CHECKS, &[(401, r#"{"message":"Bad credentials"}"#)])]);

    let Err(error) = ask(&server, &Memory::default()) else {
        panic!("expected an error");
    };

    assert!(matches!(error, WarrenError::Auth(_)), "{error}");
    assert!(!error.to_string().contains("gho_secret"));
}

#[test]
fn asking_again_sends_the_etag_and_reuses_the_answer_on_304() {
    let tag: &[(&str, &str)] = &[("ETag", "\"v1\"")];
    let server = FakeServer::start_with_headers(
        &[
            (STATUS, &[(200, NO_STATUSES)]),
            (LATEST, &[(200, RELEASE)]),
            (WORKFLOWS, &[(200, RUNS)]),
        ],
        &[(CHECKS, &[(200, tag, PASSING), (304, tag, "")])],
    );
    let memory = Memory::default();

    let first = ask(&server, &memory).unwrap();
    let second = ask(&server, &memory).unwrap();

    let (Outcome::Report(first), Outcome::Report(second)) = (first, second) else {
        panic!("expected reports");
    };
    assert_eq!(first.state, CiState::Passing);
    assert_eq!(second.state, CiState::Passing);
    let sent = server.requests_to(&format!("{CHECKS}?per_page=100"));
    assert_eq!(sent.len(), 2);
    assert!(!sent[0].contains("if-none-match"));
    assert!(sent[1].contains("if-none-match: \"v1\""), "{}", sent[1]);
}

#[test]
fn answers_kept_for_one_sign_in_are_not_used_for_another() {
    let tag: &[(&str, &str)] = &[("ETag", "\"v1\"")];
    let server = FakeServer::start_with_headers(
        &[(STATUS, &[(200, NO_STATUSES)])],
        &[(CHECKS, &[(200, tag, PASSING)])],
    );
    let memory = Memory::default();
    ask(&server, &memory).unwrap();

    refresh(
        &Http::new(),
        &urls(&server),
        "t",
        "github.com/bob",
        &memory,
        &target(),
        NOW,
    )
    .unwrap();

    let sent = server.requests_to(&format!("{CHECKS}?per_page=100"));
    assert!(!sent[1].contains("if-none-match"));
}

#[test]
fn a_branch_name_with_a_slash_stays_readable_and_odd_characters_are_escaped() {
    assert_eq!(encode("feature/login"), "feature/login");
    assert_eq!(encode("a b#c?d"), "a%20b%23c%3Fd");
}

#[test]
fn asks_with_the_token_and_only_reads() {
    let server = checks_with(PASSING);
    report(&server);

    let requests = server.requests();
    assert!(requests.iter().all(|request| request.starts_with("get ")));
    assert!(requests
        .iter()
        .all(|request| request.contains("authorization: bearer gho_secret")));
}

#[test]
fn only_actions_checks_carry_a_job_and_run() {
    let check =
        |slug: &str, url: &str| serde_json::json!({ "app": { "slug": slug }, "details_url": url });
    let url = "https://github.com/a/b/actions/runs/123/job/456?pr=1";
    assert_eq!(
        actions_ids(&check("github-actions", url)),
        Some(("123".into(), "456".into()))
    );
    assert_eq!(actions_ids(&check("some-other-ci", url)), None);
    assert_eq!(
        actions_ids(&check("github-actions", "https://x.test/build/1")),
        None
    );
    let odd = "https://github.com/a/b/actions/runs/1/job/../../x";
    assert_eq!(actions_ids(&check("github-actions", odd)), None);
}
