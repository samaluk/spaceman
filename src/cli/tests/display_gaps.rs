//! `[[displays]]` has no CLI command of its own; every other edit carries it through.

use serde_json::Value;
use spaceman::config::Config;

use super::TempConfig;

const SOURCE: &str = "\
version = 1

[labs]
per_display_gaps = true

[settings.gaps]
top = 37 # Under the bar.

# The notch already leaves 32.
[[displays]]
monitor = \"main\"

[displays.gaps]
top = 5 # Just the rest.

[[displays]]
monitor = \"Studio Display\"
gaps = { left = 0, inner = 4 }
";

#[test]
fn cli_edits_keep_display_entries_as_written() {
    let temp = TempConfig::new("display-gaps");
    for (args, edited) in [
        (
            &["config", "set", "gaps.top", "40"][..],
            SOURCE.replace("top = 37", "top = 40"),
        ),
        (
            &["config", "reset", "labs.per_display_gaps"][..],
            SOURCE.replace("[labs]\nper_display_gaps = true\n\n", ""),
        ),
    ] {
        temp.write(SOURCE);
        assert_eq!(temp.run(args).exit_code, 0, "{args:?}");
        assert_eq!(temp.read(), edited, "{args:?}");
    }
}

#[test]
fn config_show_reports_display_entries() {
    let temp = TempConfig::new("display-gaps-show");
    temp.write(SOURCE);
    let json = temp.run(&["config", "show", "--json"]).stdout.unwrap();
    let json: Value = serde_json::from_str(&json).unwrap();
    assert_eq!(
        json["displays"],
        serde_json::json!([
            { "monitor": "main", "gaps": { "top": 5 } },
            { "monitor": "Studio Display", "gaps": { "inner": 4, "left": 0 } },
        ])
    );
    let shown = temp.run(&["config", "show"]).stdout.unwrap();
    assert_eq!(
        Config::parse(&shown).unwrap().display_spacing(),
        Config::parse(SOURCE).unwrap().display_spacing()
    );
}
