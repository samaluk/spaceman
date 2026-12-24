//! `[labs] per_display_gaps`: a notched laptop whose usable area starts at y 32 beside an
//! external display that starts at y 0, under one 37-point custom bar (#359).

use super::{spacing::ToleranceAwareBackend, *};

const LAPTOP: crate::Rect = crate::Rect {
    x: 0,
    y: 32,
    width: 1512,
    height: 950,
};
const EXTERNAL: crate::Rect = crate::Rect {
    x: 1512,
    y: 0,
    width: 1920,
    height: 1080,
};
const BAR: i32 = 37;

/// Both displays; `main` says whether the laptop is the main one.
fn displays(laptop_is_main: bool) -> macos::DisplayOutputs {
    macos::DisplayOutputs::new(vec![
        macos::DisplayOutput {
            id: "laptop-id".into(),
            name: "Built-in Retina Display".into(),
            frame: LAPTOP,
            is_main: laptop_is_main,
        },
        macos::DisplayOutput {
            id: "external-id".into(),
            name: "Studio Display".into(),
            frame: EXTERNAL,
            is_main: !laptop_is_main,
        },
    ])
    .unwrap()
}

/// 37 points at every top edge, and `top` on the display `monitor` names.
fn config(lab: bool, monitor: &str, top: i32) -> Config {
    Config::parse(&format!(
        "version = 1\n[labs]\nper_display_gaps = {lab}\n[settings.gaps]\ntop = {BAR}\n\
         [[displays]]\nmonitor = \"{monitor}\"\ngaps = {{ top = {top} }}\n"
    ))
    .unwrap()
}

/// Two windows on the laptop's workspace 1 and two on the external display's workspace 6.
struct Desk {
    runtime: WorkspaceRuntime<ToleranceAwareBackend>,
    laptop: [crate::PhysicalWindowId; 2],
    external: [crate::PhysicalWindowId; 2],
}

impl Desk {
    fn new(config: Config) -> Self {
        let laptop = [window(10), window(11)];
        let external = [window(20), window(21)];
        let frames: Vec<_> = laptop
            .iter()
            .map(|id| (id.clone(), frame(100)))
            .chain(external.iter().map(|id| (id.clone(), frame(1700))))
            .collect();
        let fake = FakeBackend {
            observation: Some(observation_for_windows(
                "com.example.Test",
                &laptop[0],
                &frames,
            )),
            frames: frames.into_iter().collect(),
            ..FakeBackend::default()
        };
        let mut runtime = WorkspaceRuntime::with_backend_and_config(
            ManagementScope::Both,
            ToleranceAwareBackend(fake),
            HashMap::new(),
            config,
        );
        for (workspace, windows) in [(WorkspaceId::ONE, &laptop), (WorkspaceId::SIX, &external)] {
            for id in windows {
                runtime.workspaces.engine_mut(workspace).insert_slot(Slot {
                    id: SlotId(u64::from(id.window_id)),
                    binding: BindingState::Bound(id.clone()),
                });
            }
        }
        Self {
            runtime,
            laptop,
            external,
        }
    }

    fn run(&mut self, action: WorkerAction, outputs: macos::DisplayOutputs) {
        let result = self.runtime.execute(
            WorkerCommand::Action(action, outputs),
            &AtomicBool::new(false),
        );
        let Some(WorkerResult::Status {
            result: Ok(status), ..
        }) = result
        else {
            panic!("action failed");
        };
        assert_eq!(status.failed, 0);
    }

    fn retile(&mut self) {
        self.run(WorkerAction::Retile, displays(true));
    }

    fn frames(&self, windows: &[crate::PhysicalWindowId; 2]) -> [crate::Rect; 2] {
        windows
            .each_ref()
            .map(|window| self.runtime.backend.0.frames[window])
    }

    /// Where the laptop's and the external display's tiles start, each pair level.
    fn tops(&self) -> (i32, i32) {
        let level = |windows| {
            let [a, b] = self.frames(windows);
            assert_eq!(a.y, b.y);
            a.y
        };
        (level(&self.laptop), level(&self.external))
    }
}

#[test]
fn a_notched_laptop_and_an_external_display_tile_level_under_one_bar() {
    let mut desk = Desk::new(config(true, "main", 5));
    desk.retile();
    assert_eq!(desk.tops(), (37, 37));
    // Only the top edge moved: tiles still reach the other three edges.
    for (windows, output) in [(&desk.laptop, LAPTOP), (&desk.external, EXTERNAL)] {
        let [a, b] = desk.frames(windows);
        assert_eq!(a.x.min(b.x), output.x);
        assert_eq!((a.x + a.width).max(b.x + b.width), output.x + output.width);
        assert_eq!(a.y + a.height, output.y + output.height);
    }

    // Fullscreen Layout stacks each pair in the same padded area.
    for workspace in [WorkspaceId::ONE, WorkspaceId::SIX] {
        desk.runtime
            .workspaces
            .set_deck(workspace, crate::workspace::DeckMode::Monocle);
    }
    desk.retile();
    for (windows, output) in [(&desk.laptop, LAPTOP), (&desk.external, EXTERNAL)] {
        let full = crate::Rect {
            y: 37,
            height: output.y + output.height - 37,
            ..output
        };
        assert_eq!(desk.frames(windows), [full, full]);
    }
}

#[test]
fn a_reload_applies_even_a_one_point_change_to_its_display_alone() {
    let mut desk = Desk::new(config(true, "laptop-id", 5));
    desk.retile();
    let external = desk.frames(&desk.external);
    for (lab, top, expected) in [(true, 6, 38), (true, 5, 37), (false, 5, 69), (true, 5, 37)] {
        desk.runtime.replace_config(config(lab, "laptop-id", top));
        desk.retile();
        assert_eq!(desk.tops(), (expected, 37), "lab {lab}, top {top}");
        assert_eq!(desk.frames(&desk.external), external);
    }
}

#[test]
fn a_selector_that_comes_to_mean_another_display_moves_its_gaps_there() {
    // One point under the shared 37, within the tolerance an ordinary cycle allows.
    let mut desk = Desk::new(
        Config::parse(
            "version = 1\n[labs]\nper_display_gaps = true\n[settings.gaps]\ntop = 37\n\
             [[workspaces]]\nworkspace = 1\nmonitor = \"laptop-id\"\n\
             [[workspaces]]\nworkspace = 6\nmonitor = \"external-id\"\n\
             [[displays]]\nmonitor = \"main\"\ngaps = { top = 36 }\n",
        )
        .unwrap(),
    );
    desk.retile();
    assert_eq!(desk.tops(), (LAPTOP.y + 36, EXTERNAL.y + 37));
    desk.run(WorkerAction::Retile, displays(false));
    assert_eq!(desk.tops(), (LAPTOP.y + 37, EXTERNAL.y + 36));
}

#[test]
fn a_workspace_moved_to_another_display_takes_that_displays_gaps() {
    let mut desk = Desk::new(config(true, "secondary", 12));
    desk.retile();
    desk.run(
        WorkerAction::MoveWorkspaceToDisplay(DisplayTarget::Next),
        displays(true),
    );
    let [a, b] = desk.frames(&desk.laptop);
    assert!(a.x >= EXTERNAL.x && b.x >= EXTERNAL.x, "{a:?} {b:?}");
    assert_eq!((a.y, b.y), (EXTERNAL.y + 12, EXTERNAL.y + 12));
}
