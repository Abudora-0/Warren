use super::*;

fn account(login: &str, host: &str) -> Account {
    Account {
        id: format!("{host}/{login}"),
        host: host.into(),
        login: login.into(),
        name: None,
        scopes: vec![],
    }
}

fn remote(url: &str, host: &str, owner: &str) -> Remote {
    Remote {
        name: "origin".into(),
        url: url.into(),
        host: host.into(),
        owner: owner.into(),
        repo: "app".into(),
    }
}

fn who(found: Option<Found>) -> Option<(String, How)> {
    found.map(|found| (found.account.login.clone(), found.how))
}

fn two() -> Vec<Account> {
    vec![account("amy", "github.com"), account("bob", "github.com")]
}

const API: &str = "github.com";

fn find(
    remote: &Remote,
    choice: Option<&str>,
    aliases: &HashMap<String, String>,
) -> Option<(String, How)> {
    who(resolve(remote, choice, &two(), aliases, API))
}

#[test]
fn each_repo_gets_the_account_named_like_its_owner() {
    let none = HashMap::new();
    let amys = remote("https://github.com/amy/app.git", "github.com", "amy");
    let bobs = remote("git@github.com:Bob/app.git", "github.com", "Bob");

    assert_eq!(find(&amys, None, &none), Some(("amy".into(), How::Owner)));
    // The same repo over ssh, and a login written in another case.
    assert_eq!(find(&bobs, None, &none), Some(("bob".into(), How::Owner)));
}

#[test]
fn an_organisation_or_a_stranger_stays_with_git() {
    let none = HashMap::new();
    let org = remote("https://github.com/acme/app.git", "github.com", "acme");
    assert_eq!(find(&org, None, &none), None);
}

#[test]
fn what_the_person_chose_beats_the_owner() {
    let none = HashMap::new();
    let amys = remote("https://github.com/amy/app.git", "github.com", "amy");

    assert_eq!(
        find(&amys, Some("github.com/bob"), &none),
        Some(("bob".into(), How::Chosen))
    );
    // Handing the repo back to git is a choice too.
    assert_eq!(find(&amys, Some(OWN), &none), None);
}

#[test]
fn a_choice_that_no_longer_fits_falls_back_to_the_rules() {
    let none = HashMap::new();
    let amys = remote("https://github.com/amy/app.git", "github.com", "amy");

    // Signed out since.
    assert_eq!(
        find(&amys, Some("github.com/gone"), &none),
        Some(("amy".into(), How::Owner))
    );
    // An account on another host cannot speak for this one.
    let gitlab = remote("https://gitlab.com/amy/app.git", "gitlab.com", "amy");
    assert_eq!(find(&gitlab, Some("github.com/amy"), &none), None);
}

#[test]
fn an_ssh_alias_maps_to_its_account_whatever_the_owner() {
    let mut aliases = HashMap::new();
    aliases.insert("github-work".to_string(), "github.com/bob".to_string());
    let work = remote("git@github-work:acme/app.git", "github-work", "acme");

    assert_eq!(
        find(&work, None, &aliases),
        Some(("bob".into(), How::Alias))
    );
    assert!(is_alias(&work, &aliases));
    // The person can still override it for one repo, with any account on the host.
    assert_eq!(
        find(&work, Some("github.com/amy"), &aliases),
        Some(("amy".into(), How::Chosen))
    );
    assert_eq!(find(&work, Some(OWN), &aliases), None);
}

#[test]
fn an_alias_whose_account_is_gone_falls_through() {
    let mut aliases = HashMap::new();
    aliases.insert("github-work".to_string(), "github.com/gone".to_string());
    let work = remote("git@github-work:acme/app.git", "github-work", "acme");

    assert_eq!(find(&work, None, &aliases), None);
}

#[test]
fn a_host_that_is_not_an_alias_does_not_borrow_an_accounts_host() {
    let none = HashMap::new();
    let odd = remote("git@my-box:amy/app.git", "my-box", "amy");

    assert_eq!(find(&odd, Some("github.com/amy"), &none), None);
    assert_eq!(find(&odd, None, &none), None);
}

#[test]
fn a_folder_on_disk_has_no_account() {
    let folder = remote("D:/backup/app.git", "", "");
    assert_eq!(find(&folder, Some("github.com/amy"), &HashMap::new()), None);
}

#[test]
fn a_sign_in_on_a_custom_port_still_belongs_to_its_host() {
    let accounts = [account("amy", "127.0.0.1:8765")];
    let local = remote("https://127.0.0.1:8765/amy/app.git", "127.0.0.1", "amy");

    let found = resolve(&local, None, &accounts, &HashMap::new(), "127.0.0.1:8765");

    assert_eq!(who(found), Some(("amy".into(), How::Owner)));
}

#[test]
fn only_plain_host_names_are_accepted_as_aliases() {
    assert!(valid_alias("github-work"));
    assert!(valid_alias("gh.work_2"));
    for bad in [
        "",
        "a b",
        "a@b",
        "a:b",
        "a/b",
        "-oProxyCommand=x y",
        &"x".repeat(300),
    ] {
        assert!(!valid_alias(bad), "{bad}");
    }
}
