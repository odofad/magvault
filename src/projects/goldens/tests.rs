//! Every request action's file, read back and pinned byte for byte (tests only).

use crate::projects::{Request, RequestAction, Slot};

/// A request of `action` with every field it carries set to a value its checks take,
/// read from the lines of its file.
fn full(action: RequestAction) -> Request {
    const U: &str = "cce28b9f-0000-4000-8000-0000000000a1";
    let name = match action {
        RequestAction::KeyAdd | RequestAction::KeyRevoke | RequestAction::ComputerAdd => "cart-p",
        RequestAction::ReaderKeyAdd | RequestAction::ReaderKeySet => "cuda",
        RequestAction::ZmagCopy
        | RequestAction::ZmagForget
        | RequestAction::ZmagCheck
        | RequestAction::ZmagCheckStop => "zmag-01",
        RequestAction::DriveFailing => "Z1Z91EMK",
        RequestAction::ExportCreate => "night-select",
        _ => "Night",
    };
    let id = Request::new(action).unwrap().id;
    let mut text = format!("format: {}\nseq: 7\nrequest_id: {id}\naction: {action}\n", action.format());
    for slot in action.keys() {
        let lines = match slot {
            Slot::Project => format!("project: {U}"),
            Slot::Target if action == RequestAction::LocationMerge => "target: Maasai-Mara".into(),
            Slot::Target => "target: cce28b9f-0000-4000-8000-0000000000a2".into(),
            Slot::Name => format!("name: {name}"),
            Slot::Notes => "notes: smart: FAILING_NOW".into(),
            Slot::Requirements => "requirements: fps=25".into(),
            Slot::Job => format!("job: {U}"),
            Slot::Priority => "priority: 2".into(),
            // A note is on a clip or on a mag.
            Slot::Item if action == RequestAction::NoteAdd => continue,
            Slot::Item if action == RequestAction::ProxyFault => format!("item: {U}"),
            Slot::Item => format!("item: {U}\nitem: cce28b9f-0000-4000-8000-0000000000a2"),
            Slot::Text => "text: who is this: ranger or guest?".into(),
            Slot::Operator => format!("operator: {U}"),
            Slot::Import => format!("import: speciesnet {} 0.80", "ab".repeat(32)),
            Slot::Mag => format!("mag: {U}"),
            Slot::Profile => "profile: 320p".into(),
            Slot::File => "file: A/C1.MP4\nfile: A/C2.MP4".into(),
            Slot::Export => format!("export: {U}"),
            Slot::Setting => "setting: bins /srv/bins".into(),
            Slot::PublicKey => format!("public_key: {}", crate::keys::fixtures::ED_B),
            Slot::Account => "account: mg_thabo".into(),
            Slot::User => "user: mg_thabo | 40001 | person | producer | active | 2026-12-28 | Thabo Nkosi".into(),
            Slot::Folders => "folders: mags,proxies".into(),
            Slot::Limit => "kbps: 5000".into(),
            Slot::Pulls => "pulls: yes".into(),
            Slot::Reason => "reason: species run".into(),
            Slot::Pull => format!("pull: {U}"),
            Slot::Log => format!(
                "type: wildlife\nsize: wide\nmovement: zoom\nmovement: pan\nperson: \nanimal: {U}\n\
                 location: Mana-Pools\ndescription: The big male\nrating: 3\nslow_motion: auto"
            ),
            Slot::Kind => "kind: encoder".into(),
            Slot::New => "new: yes".into(),
            Slot::From => "from: default-320p".into(),
            Slot::Value => "value: name Review 540\nvalue: height 540".into(),
            Slot::Person => format!("person: {U}"),
        };
        text.push_str(&lines);
        text.push('\n');
    }
    Request::parse(&text).unwrap_or_else(|e| panic!("{action}: {}", e.msg()))
}

#[test]
fn every_action_round_trips_with_its_fields_and_refuses_another() {
    for &action in RequestAction::ALL {
        let r = full(action);
        let back = Request::parse(&r.render()).unwrap_or_else(|e| panic!("{action}: {}", e.msg()));
        assert_eq!(back, r, "{action}");
    }
    // A field of another action: refused, not ignored.
    let stray = Request::on_job(RequestAction::JobRetry, "cce28b9f-0000-4000-8000-0000000000a1").unwrap();
    let text = format!("{}public_key: {}\n", stray.render(), crate::keys::fixtures::ED_B);
    assert_eq!(Request::parse(&text).unwrap_err().msg(), "job-retry does not take a \"public_key\" field");
    let text = format!("{}animal: Lion\n", full(RequestAction::LogCard).render());
    assert!(Request::parse(&text).unwrap_err().msg().contains("log-card does not take a \"animal\" field"));
}

/// Every action's file as its version writes it, with every field set: pinned byte for byte, so a
/// change of how a request is held in memory cannot change what serve and older readers
/// see (testdata/request.txt; regenerate only for a deliberate format change).
#[test]
fn request_files_stay_byte_for_byte() {
    let mut all = String::new();
    for &action in RequestAction::ALL {
        let mut r = full(action);
        r.id = "cce28b9f-0000-4000-8000-0000000000ff".into();
        all.push_str(&r.render());
        all.push_str("---\n");
    }
    if std::env::var_os("MAGVAULT_WRITE_REQUEST_GOLDEN").is_some() {
        std::fs::write(concat!(env!("CARGO_MANIFEST_DIR"), "/src/projects/testdata/request.txt"), &all).unwrap();
    }
    assert_eq!(all, include_str!("../testdata/request.txt"));
}
