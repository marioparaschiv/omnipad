use omnipad_model::{DriverStatus, HiderStatus};

use crate::{Outcome, Plan, Progress, Step, StepState, base64, listed, script_command, script_switches};

const ALL: Plan = Plan { driver: true, hidhide: true, configure: true };

#[test]
fn the_plan_installs_only_what_is_missing() {
    let ready = DriverStatus::Ready { max_slots: 16, kinds: Vec::new() };
    assert_eq!(Plan::needed(&DriverStatus::NotInstalled, &HiderStatus::NotInstalled), ALL);
    assert_eq!(
        Plan::needed(&ready, &HiderStatus::Inactive),
        Plan { driver: false, hidhide: false, configure: true },
        "HidHide installed but not set up for this omnipad"
    );
    assert_eq!(Plan::needed(&DriverStatus::Error("protocol 1".into()), &HiderStatus::Active).flags(), ["--driver"]);
    assert!(Plan::needed(&ready, &HiderStatus::Active).is_empty());
    assert!(Plan::needed(&DriverStatus::Unknown, &HiderStatus::Unknown).is_empty(), "nothing until the service has looked");
    assert!(Plan::needed(&ready, &HiderStatus::Error("restart".into())).is_empty(), "a restart, not a reinstall");
}

#[test]
fn progress_follows_the_log() {
    let log = "Downloading https://...\r\n\
               @@ setup start Preparing\r\n\
               @@ driver start Downloading the virtual controller driver\r\n\
               @@ driver ok Installed\r\n\
               @@ hidhide skip Already installed\r\n\
               @@ hide start Hiding your controllers from games\r\n\
               Hiding DualSense (HID\\VID_054C)\r\n";
    let p = Progress::parse(ALL, log);
    assert_eq!(p.step(Step::Driver), &StepState::Done("Installed".into()));
    assert_eq!(p.step(Step::HidHide), &StepState::Skipped("Already installed".into()));
    assert_eq!(p.step(Step::Hide), &StepState::Running("Hiding your controllers from games".into()));
    assert_eq!(p.done, None);

    let p = Progress::parse(ALL, &format!("{log}@@ hide reboot Finishes after a restart\n@@ done reboot\n"));
    assert_eq!(p.step(Step::Hide), &StepState::Reboot("Finishes after a restart".into()));
    assert_eq!(p.done, Some(Outcome::Ok { reboot: true }));
}

#[test]
fn a_failure_ends_the_run_with_its_message() {
    let only_hide = Plan { configure: true, ..Plan::default() };
    let p = Progress::parse(only_hide, "@@ hide start Hiding\n@@ hide fail HidHide is not installed\n");
    assert_eq!(p.step(Step::Driver), &StepState::NotNeeded);
    assert_eq!(p.step(Step::Hide), &StepState::Failed("HidHide is not installed".into()));
    assert_eq!(p.done, Some(Outcome::Failed("HidHide is not installed".into())));

    let p = Progress::parse(only_hide, "@@ setup fail Setup needs administrator rights\n");
    assert_eq!(p.step(Step::Hide), &StepState::Waiting);
    assert_eq!(p.done, Some(Outcome::Failed("Setup needs administrator rights".into())));
}

#[test]
fn setup_arguments_become_script_switches() {
    let args = ["C:\\log.txt", "--driver", "--configure", "--dry-run"].map(String::from);
    let (log, switches) = script_switches(args.into_iter()).unwrap();
    assert_eq!(log.to_str(), Some("C:\\log.txt"));
    assert_eq!(switches, " -Driver -Configure -DryRun");
    assert!(script_switches(["log", "--evil"].map(String::from).into_iter()).is_none());
    assert!(script_switches(std::iter::empty()).is_none());
}

#[test]
fn the_command_quotes_the_app_path() {
    let line = script_command(" -Configure", r"C:\Users\o'neil\omnipad.exe");
    assert!(line.ends_with(")))) -Configure -AppPath 'C:\\Users\\o''neil\\omnipad.exe'\n"), "{}", &line[line.len() - 60..]);
    assert_eq!(line.matches('\n').count(), 1, "one line on stdin");
}

#[test]
fn base64_matches_the_standard_alphabet() {
    assert_eq!(base64(b""), "");
    assert_eq!(base64(b"f"), "Zg==");
    assert_eq!(base64(b"fo"), "Zm8=");
    assert_eq!(base64(b"foobar"), "Zm9vYmFy");
    assert_eq!(base64(&[0xfb, 0xff]), "+/8=");
}

#[test]
fn the_marker_matches_the_exe_case_insensitively() {
    let marker = "\u{feff}C:\\Tools\\Other.exe\r\nC:\\Program Files\\omnipad\\OMNIPAD.EXE\r\n";
    assert!(listed(marker, "c:\\program files\\omnipad\\omnipad.exe"));
    assert!(!listed(marker, "c:\\program files\\omnipad\\omnipad2.exe"));
}
