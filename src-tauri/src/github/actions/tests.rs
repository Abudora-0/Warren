use super::*;
use crate::testing::FakeServer;

const LOGS: &str = "/repos/amy/app/actions/jobs/7/logs";
const RERUN: &str = "/repos/amy/app/actions/runs/9/rerun-failed-jobs";

fn urls(server: &FakeServer) -> Urls {
    Urls {
        web: server.url(),
        api: server.url(),
    }
}

fn read(server: &FakeServer) -> Result<String> {
    log(&Http::new(), &urls(server), "gho_secret", "amy", "app", "7")
}

#[test]
fn shows_the_lines_around_the_last_error() {
    let mut lines: Vec<String> = (0..100)
        .map(|n| format!("2026-03-01T10:00:00.0000000Z step {n}"))
        .collect();
    lines[60] = "2026-03-01T10:00:01.0000000Z \u{1b}[31m##[error]tests failed\u{1b}[0m".into();

    let shown = excerpt(&lines.join("\r\n"));

    let shown: Vec<&str> = shown.lines().collect();
    assert_eq!(shown.first(), Some(&"step 30"));
    assert_eq!(shown[30], "##[error]tests failed");
    assert_eq!(shown.last(), Some(&"step 65"));
}

#[test]
fn shows_the_end_when_nothing_is_marked_as_an_error() {
    let lines: Vec<String> = (0..100).map(|n| format!("line {n}")).collect();
    let shown = excerpt(&lines.join("\n"));
    assert!(shown.starts_with("line 65\n") && shown.ends_with("line 99"));
    assert_eq!(excerpt("only\n"), "only");
    assert_eq!(excerpt(""), "");
}

#[test]
fn hides_a_token_printed_by_a_job() {
    let shown = excerpt("##[error] used ghp_abcdefghijklmnopqrstuvwxyz0123456789");
    assert_eq!(shown, "##[error] used ***");
}

#[test]
fn follows_the_redirect_to_the_log_without_handing_over_the_token() {
    let storage = FakeServer::start(&[("/blob", &[(200, "##[error]boom")])]);
    // A different host name for the same machine, as GitHub's log storage is a different host.
    let target = format!("{}/blob", storage.url()).replace("127.0.0.1", "localhost");
    let headers = [("Location", target.as_str())];
    let server = FakeServer::start_with_headers(&[], &[(LOGS, &[(302, &headers, "")])]);

    assert_eq!(read(&server).unwrap(), "##[error]boom");

    let asked = storage.requests_to("/blob");
    assert_eq!(asked.len(), 1);
    assert!(!asked[0].contains("authorization"), "{}", asked[0]);
    assert!(server.requests_to(LOGS)[0].contains("authorization"));
}

#[test]
fn says_when_a_log_is_gone_or_refused() {
    let server = FakeServer::start(&[(LOGS, &[(410, "{}"), (403, "{}"), (401, "{}")])]);
    assert!(read(&server).unwrap_err().to_string().contains("no log"));
    assert!(read(&server)
        .unwrap_err()
        .to_string()
        .contains("would not show"));
    assert!(matches!(read(&server), Err(WarrenError::Auth(_))));
}

#[test]
fn asks_github_to_run_the_failed_jobs_again() {
    let server = FakeServer::start(&[(RERUN, &[(201, "{}"), (403, r#"{"message":"Too old."}"#)])]);
    let run = || {
        rerun(
            &Http::new(),
            &urls(&server),
            "gho_secret",
            "amy",
            "app",
            "9",
        )
    };

    run().unwrap();
    assert!(server.requests_to(RERUN)[0].starts_with("post "));
    assert!(run().unwrap_err().to_string().contains("Too old."));
}
