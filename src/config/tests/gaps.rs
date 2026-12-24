use super::*;
use crate::macos::{DisplayOutput, DisplayOutputs};

const LAPTOP: Rect = Rect {
    x: 0,
    y: 32,
    width: 1512,
    height: 950,
};
const EXTERNAL: Rect = Rect {
    x: 1512,
    y: 0,
    width: 2560,
    height: 1440,
};
const PROJECTOR: Rect = Rect {
    x: 4072,
    y: 0,
    width: 1920,
    height: 1080,
};

fn outputs() -> DisplayOutputs {
    let display = |id: &str, name: &str, frame, is_main| DisplayOutput {
        id: id.into(),
        name: name.into(),
        frame,
        is_main,
    };
    DisplayOutputs::new(vec![
        display("laptop-id", "Built-in", LAPTOP, true),
        display("external-id", "Studio Display", EXTERNAL, false),
        display("projector-id", "Projector", PROJECTOR, false),
    ])
    .unwrap()
}

/// `entries` with the Lab on.
fn lab(entries: &str) -> Config {
    Config::parse(&format!(
        "version = 1\n[labs]\nper_display_gaps = true\n{entries}"
    ))
    .unwrap()
}

/// The top padding `config` gives the display at `output`.
fn top(config: &Config, output: Rect) -> i32 {
    config.display_spacing().on(&outputs(), output).top
}

#[test]
fn a_display_overrides_only_the_gaps_it_sets() {
    let config = lab(r#"
[settings]
single_window_max_width = 1600
[settings.gaps]
inner = 6
outer = 8
top = 37
[[displays]]
monitor = "main"
gaps = { top = 5, left = 0 }
[[displays]]
monitor = "Projector"
gaps = { inner = 0, outer = 2, bottom = 9 }
"#);
    let default = config.spacing();
    let on = |output| config.display_spacing().on(&outputs(), output);
    assert_eq!(
        on(LAPTOP),
        Spacing {
            top: 5,
            left: 0,
            ..default
        }
    );
    assert_eq!(on(EXTERNAL), default, "no entry names it");
    assert_eq!(
        on(PROJECTOR),
        Spacing {
            inner: 0,
            bottom: 9,
            ..default.with_edges(2)
        },
        "its own outer covers the edges it leaves out, the default's top included"
    );
}

#[test]
fn the_most_specific_selector_wins_whatever_the_order() {
    let by = |monitor: &str, top: i32| {
        format!("[[displays]]\nmonitor = \"{monitor}\"\ngaps = {{ top = {top} }}\n")
    };
    for (generic, id, name, output) in [
        ("main", "laptop-id", "Built-in", LAPTOP),
        ("secondary", "external-id", "Studio Display", EXTERNAL),
    ] {
        let (generic, name, id) = (by(generic, 1), by(name, 2), by(id, 3));
        for (entries, expected) in [
            (generic.clone(), 1),
            (format!("{generic}{name}"), 2),
            (format!("{name}{generic}"), 2),
            (format!("{generic}{id}{name}"), 3),
            (format!("{id}{name}{generic}"), 3),
        ] {
            let config = lab(&entries);
            assert_eq!(top(&config, output), expected, "{entries}");
            assert_eq!(top(&config, PROJECTOR), 0, "{entries}");
        }
    }
}

#[test]
fn the_winning_entry_alone_applies_over_the_defaults() {
    let config = lab(r#"
[settings.gaps]
top = 37
[[displays]]
monitor = "main"
gaps = { top = 5 }
[[displays]]
monitor = "laptop-id"
gaps = { left = 4 }
"#);
    let spacing = config.display_spacing().on(&outputs(), LAPTOP);
    assert_eq!((spacing.top, spacing.left), (37, 4));
}

#[test]
fn an_entry_for_a_disconnected_display_applies_nowhere() {
    let config = lab("[[displays]]\nmonitor = \"gone-id\"\ngaps = { top = 5 }\n");
    for output in [LAPTOP, EXTERNAL, PROJECTOR] {
        assert_eq!(top(&config, output), 0);
    }
}

#[test]
fn display_entries_do_nothing_while_the_lab_is_off() {
    let entry = "[[displays]]\nmonitor = \"main\"\ngaps = { top = 5 }\n";
    let off = Config::parse(&format!("version = 1\n{entry}")).unwrap();
    assert_eq!(top(&off, LAPTOP), 0);
    assert_eq!(off.display_spacing(), Config::default().display_spacing());
    assert_eq!(top(&lab(entry), LAPTOP), 5);
}

#[test]
fn bad_display_entries_are_refused_whether_or_not_the_lab_is_on() {
    for (entry, expected) in [
        (
            "monitor = \"main\"\ngaps = { top = 129 }",
            "display \"main\": gaps.top must be between 0 and 128 px, got 129",
        ),
        (
            "monitor = \"Studio Display\"\ngaps = { outer = -1 }",
            "display \"Studio Display\": gaps.outer must be between 0 and 128 px, got -1",
        ),
        ("monitor = \" \"", "displays monitor cannot be empty"),
        (
            "monitor = \"main\"\n[[displays]]\nmonitor = \"main\"",
            "display \"main\" is configured more than once",
        ),
        ("gaps = { top = 5 }", "missing field `monitor`"),
        ("monitor = \"main\"\ntop = 5", "unknown field `top`"),
        (
            "monitor = \"main\"\ngaps = { middle = 5 }",
            "unknown field `middle`",
        ),
    ] {
        for labs in ["", "[labs]\nper_display_gaps = true\n"] {
            let error =
                Config::parse(&format!("version = 1\n{labs}[[displays]]\n{entry}\n")).unwrap_err();
            assert!(error.contains(expected), "{entry}: {error}");
        }
    }
}
