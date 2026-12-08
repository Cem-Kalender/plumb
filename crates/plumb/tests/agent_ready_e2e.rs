//! 009 spec FR-031, SC-002, SC-003 (second half), SC-006: every step of every shipped skill run
//! end to end on the synthetic fixture `tests/fixtures/agent-ready/`, as an agent with only the
//! binary would run them.
//!
//! - Onboarding goes from no `plumb.toml` to a lock and `plumb plugin --check` exit 0, with the
//!   scripted judgments of `judgments/` as the only input from outside plumb.
//! - Relate, discover (010), edit and maintain each run on a copy of the onboarded repository.
//! - The last assertion compares every command mention of every skill body with the commands
//!   the scenarios ran (same subcommand and at least the flags the mention names).
//!
//! The home directory is always a temporary one (`--home`); nothing is written below the real
//! one.

mod common;

use std::path::{Path, PathBuf};

use common::shipped_text::{Recorder, mentions};
use common::{Output, apply_patch, fixture_dir, run_cli, shell_words};
use plumb::fs::WalkdirLister;
use serde_json::Value;

/// An agent working in one directory; every command it runs is recorded.
struct Agent<'a> {
    dir: PathBuf,
    rec: &'a Recorder,
}

impl Agent<'_> {
    /// Run `plumb <args>` and assert its exit code.
    fn run(&self, args: &[&str], code: i32) -> Output {
        self.rec.record(args);
        let out = run_cli(args, &self.dir, &WalkdirLister, None);
        assert_eq!(
            out.code,
            code,
            "plumb {}\nstdout:\n{}\nstderr:\n{}",
            args.join(" "),
            out.stdout,
            out.stderr
        );
        out
    }

    /// [`Agent::run`] with `--format json`, parsed.
    fn json(&self, args: &[&str], code: i32) -> Value {
        let mut full = args.to_vec();
        full.extend(["--format", "json"]);
        let out = self.run(&full, code);
        serde_json::from_str(&out.stdout).unwrap_or_else(|e| panic!("{e}: {}", out.stdout))
    }

    fn path(&self, rel: &str) -> PathBuf {
        self.dir.join(rel)
    }

    fn read(&self, rel: &str) -> String {
        std::fs::read_to_string(self.path(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
    }

    fn write(&self, rel: &str, text: &str) {
        let p = self.path(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }

    /// Replace `old` (which must occur) with `new` in `rel`.
    fn replace(&self, rel: &str, old: &str, new: &str) {
        let text = self.read(rel);
        assert!(text.contains(old), "{rel} has no {old:?}:\n{text}");
        self.write(rel, &text.replacen(old, new, 1));
    }

    fn append(&self, rel: &str, text: &str) {
        let mut t = self.read(rel);
        t.push_str(text);
        self.write(rel, &t);
    }
}

/// Acknowledge every unresolved pair `plumb stale` lists (with `--origin` for a passed-on one),
/// until none is left; returns the pairs acknowledged.
fn ack_unresolved(a: &Agent<'_>, reason: &str) -> Vec<String> {
    let mut done = Vec::new();
    loop {
        a.rec.record(&["stale"]);
        let out = run_cli(&["stale", "--format", "json"], &a.dir, &WalkdirLister, None);
        let v: Value = serde_json::from_str(&out.stdout).unwrap();
        let open: Vec<Value> = v["result"]["entries"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|e| e["status"] == "unresolved")
            .cloned()
            .collect();
        if open.is_empty() {
            return done;
        }
        for e in open {
            let (dependent, on) = (
                e["dependent"].as_str().unwrap(),
                e["dependency"].as_str().unwrap(),
            );
            let mut args = vec!["ack", dependent, "--on", on, "--reason", reason];
            if let Some(origin) = e["passed_on"]["origin"].as_str() {
                args.extend(["--origin", origin]);
            }
            a.run(&args, 0);
            done.push(format!("{dependent} on {on}"));
        }
    }
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let p = entry.unwrap().path();
        let target = to.join(p.file_name().unwrap());
        if p.is_dir() {
            copy_dir(&p, &target);
        } else {
            std::fs::copy(&p, &target).unwrap();
        }
    }
}

fn judgment(name: &str) -> String {
    std::fs::read_to_string(fixture_dir("agent-ready/judgments").join(name)).unwrap()
}

/// A review file with every decision removed: what `plumb mentions --review` writes.
fn undecided(review: &str) -> String {
    review
        .lines()
        .map(|l| {
            let mut v: Value = serde_json::from_str(l).unwrap();
            if let Some(o) = v.as_object_mut()
                && o.contains_key("decision")
            {
                o.insert("decision".into(), Value::Null);
                o.remove("type");
                o.remove("reason");
            }
            serde_json::to_string(&v).unwrap() + "\n"
        })
        .collect()
}

/// The `onboard` skill, step by step, on a copy of `repo/` (SC-002). Returns the onboarded
/// repository.
fn onboard(rec: &Recorder, outside: &Path) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    copy_dir(&fixture_dir("agent-ready/repo"), dir.path());
    let a = Agent {
        dir: dir.path().to_path_buf(),
        rec,
    };
    // The files git cannot hold (tests/fixtures/agent-ready/README.md).
    a.write("build/out.md", "# Generated\n");
    a.write("docs/scratch.md", "# Scratch\n");
    a.write("docs/guides/wip.draft.md", "# Work in progress\n");
    a.write(".venv/lib/readme.md", "# Vendored\n");

    // Any command: no-corpus, naming the setup commands.
    let out = a.run(&["validate"], 3);
    assert!(
        out.stdout.contains("`plumb skill onboard`"),
        "{}",
        out.stdout
    );
    a.run(&["skill", "onboard"], 0);

    // 2. Draft the schema.
    let init = a.json(&["init"], 0);
    let adopt: Vec<String> = init["result"]["groups"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|g| g["adopt"].as_str().map(str::to_string))
        .collect();
    assert!(
        adopt[0].starts_with("plumb adopt instructions "),
        "{adopt:?}"
    );
    let out = a.run(&["status"], 0);
    assert!(
        out.stdout
            .contains("Next step: Decide the 12 draft entries"),
        "{}",
        out.stdout
    );

    // 3. Decide the draft: the scripted judgments.
    let out = a.run(&["validate"], 1);
    assert_eq!(out.stdout.matches(": schema.draft: ").count(), 12);
    apply_patch(&a.dir, &judgment("plumb.toml.patch"));
    apply_patch(&a.dir, &judgment("frontmatter.patch"));

    // 4. IDs for every file, the instruction files first.
    let out = a.run(&["status"], 0);
    assert!(
        out.stdout
            .contains("Next step: Give the 15 files without an ID their frontmatter"),
        "{}",
        out.stdout
    );
    for c in &adopt {
        let words = shell_words(c);
        let args: Vec<&str> = words[1..].iter().map(String::as_str).collect();
        a.run(&args, 0);
    }

    // 5. Validate until clean.
    a.run(&["validate"], 0);

    // 6. Link the documents: the mention review, decided by `judgments/review.jsonl`.
    let review = a.run(&["mentions", "--review"], 0).stdout;
    let decided = judgment("review.jsonl");
    assert_eq!(review, undecided(&decided));
    a.write("review.jsonl", &decided);
    let out = a.run(&["mentions", "--apply", "review.jsonl"], 0);
    assert!(
        out.stdout.contains("12 accepted, 1 rejected"),
        "{}",
        out.stdout
    );
    a.run(&["mentions", "--apply", "review.jsonl"], 0);
    std::fs::remove_file(a.path("review.jsonl")).unwrap();
    a.run(&["notlink", "--prune"], 0);
    a.run(&["validate"], 0);

    // 7. Lock.
    a.run(&["check"], 0);
    a.run(&["lock"], 0);

    // 8. Connect the agent: every host plumb knows; for another host, the edit skill's text.
    a.run(&["plugin", "--project"], 0);
    assert!(a.path(".claude/settings.json").is_file());
    a.run(&["plugin", "--project", "--host", "all"], 0);
    let edit = a.run(&["skill", "edit"], 0).stdout;
    assert!(edit.starts_with("# plumb: editing\n"));

    // 10. Skills for every session (a temporary home).
    let home = outside.join("home");
    std::fs::create_dir_all(&home).unwrap();
    let h = home.to_str().unwrap();
    a.run(&["skill", "--install", "--home", h], 0);
    a.run(&["skill", "--install", "--check", "--home", h], 0);

    // The preamble: the repository skill outside the repository.
    let guide = outside.join("plumb-guide.md");
    a.run(&["guide", "--out", guide.to_str().unwrap()], 0);
    assert!(
        std::fs::read_to_string(&guide)
            .unwrap()
            .contains("## Document types")
    );

    // SC-002: the onboarding ends with these four exiting 0.
    a.run(&["check"], 0);
    a.run(&["lock"], 0);
    a.run(&["lock", "--check"], 0);
    a.run(&["plugin", "--check"], 0);
    a.run(&["plugin", "--check", "--project", "--host", "all"], 0);
    dir
}

/// The init refusals and repairs the `onboard` skill names: a parent corpus (`--root .`) and a
/// file whose frontmatter cannot be parsed (exit 1, fix it, delete the draft, run again).
fn onboard_repairs(rec: &Recorder) {
    let dir = tempfile::tempdir().unwrap();
    let parent = Agent {
        dir: dir.path().to_path_buf(),
        rec,
    };
    parent.write("plumb.toml", "schema_version = 1\n");
    parent.write("tools/notes/a.md", "# A\n");
    let sub = Agent {
        dir: dir.path().join("tools"),
        rec,
    };
    let out = sub.run(&["init"], 1);
    assert!(out.stdout.contains("init-exists"), "{}", out.stdout);
    sub.run(&["init", "--root", "."], 0);
    assert!(sub.path("plumb.toml").is_file());

    let dir = tempfile::tempdir().unwrap();
    copy_dir(&fixture_dir("agent-ready/variants/malformed"), dir.path());
    let a = Agent {
        dir: dir.path().to_path_buf(),
        rec,
    };
    let out = a.run(&["init"], 1);
    assert!(
        out.stdout.contains("unparsed notes/bad.md"),
        "{}",
        out.stdout
    );
    a.replace("notes/bad.md", "owner: [unclosed", "owner: [bo]");
    std::fs::remove_file(a.path("plumb.toml")).unwrap();
    a.run(&["init"], 0);
}

/// The `edit` skill: start of session, requirements and impact before, impact and mentions after,
/// every kind of stale pair (updated, acknowledged with and without a caveat, passed on with
/// `--origin`, escalated), an escalated finding, the completion check, a new document, a move
/// and a deletion.
fn edit(rec: &Recorder, onboarded: &Path) {
    let dir = tempfile::tempdir().unwrap();
    copy_dir(onboarded, dir.path());
    let a = Agent {
        dir: dir.path().to_path_buf(),
        rec,
    };
    let out = a.run(&["status"], 0);
    assert!(
        out.stdout.contains("Next step: Nothing to do"),
        "{}",
        out.stdout
    );

    // Step 1: before changing a decision, what it must stay consistent with and what depends
    // on it.
    a.run(&["requirements", "decisions-0002-one-config-file"], 0);
    let out = a.run(&["impact", "decisions-0001-use-markdown"], 0);
    assert!(
        out.stdout
            .contains("direct 1 decisions-0002-one-config-file (hard)"),
        "{}",
        out.stdout
    );
    a.replace(
        "docs/decisions/0001-use-markdown.md",
        "kept next to the code.",
        "kept next to the code, in one folder per component.",
    );
    // After the edit.
    let out = a.run(
        &["impact", "--changed", "docs/decisions/0001-use-markdown.md"],
        0,
    );
    assert!(out.stdout.contains("changed decisions-0001-use-markdown"));
    a.run(&["mentions", "--touched"], 0);
    // Step 2: a finding in the touched file that only the user can decide.
    a.replace(
        "docs/decisions/0001-use-markdown.md",
        "date: 2026-01-10",
        "date: someday",
    );
    let v = a.json(&["validate"], 1);
    let f = &v["result"]["findings"][0];
    let (rule, value) = (f["rule"].as_str().unwrap(), f["value"].as_str().unwrap());
    a.run(
        &[
            "escalate",
            "--finding",
            "docs/decisions/0001-use-markdown.md",
            "--rule",
            rule,
            "--value",
            value,
            "--question",
            "When was the markdown decision taken?",
        ],
        0,
    );
    // Step 3: the stale pairs.
    a.run(&["stale"], 1);
    a.run(
        &[
            "ack",
            "decisions-0002-one-config-file",
            "--on",
            "decisions-0001-use-markdown",
            "--reason",
            "The single configuration file does not depend on where the documentation folders are.",
        ],
        0,
    );
    // The acknowledgement passes the review on to the dependents of 0002.
    let out = a.run(&["stale"], 1);
    assert!(
        out.stdout.contains(
            "unresolved: decisions-0003-report-cache depends on decisions-0002-one-config-file (reviewed because its dependency decisions-0001-use-markdown changed)"
        ),
        "{}",
        out.stdout
    );
    a.run(
        &[
            "ack",
            "decisions-0003-report-cache",
            "--on",
            "decisions-0002-one-config-file",
            "--origin",
            "decisions-0001-use-markdown",
            "--reason",
            "The cache settings stay in the one configuration file.",
            "--caveat",
            "The one-hour cache lifetime has never been measured.",
        ],
        0,
    );
    a.run(
        &[
            "escalate",
            "docs-overview",
            "--on",
            "decisions-0002-one-config-file",
            "--origin",
            "decisions-0001-use-markdown",
            "--question",
            "Should the overview describe the per-component documentation folders?",
        ],
        0,
    );
    // Step 4: blocked by the pair the caveated acknowledgement passed on.
    let out = a.run(&["check"], 1);
    assert!(
        out.stdout
            .contains("guides-docs-guides-deploy-intro depends on decisions-0003-report-cache"),
        "{}",
        out.stdout
    );
    // Update the dependent.
    a.append(
        "docs/guides/deploy/intro.md",
        "\nThe release script reads the documentation folder of each component.\n",
    );
    // Waiting on the user: the escalated pair and the escalated finding.
    let out = a.run(&["check"], 6);
    assert!(out.stdout.contains("waiting on the user"), "{}", out.stdout);
    a.run(&["lock"], 1);

    // The user decided: the overview is updated and the date is fixed.
    a.replace(
        "docs/overview.md",
        "the deploy steps are in",
        "each component keeps its documentation in its own folder; the deploy steps are in",
    );
    a.replace(
        "docs/decisions/0001-use-markdown.md",
        "date: someday",
        "date: 2026-01-10",
    );
    let out = a.run(&["escalate", "--prune"], 0);
    assert!(out.stdout.contains("0 added, 2 pruned"), "{}", out.stdout);
    // The fixed date changed the dependency again, so its pairs are open again; and the
    // updated overview has a hard dependent of its own.
    let out = a.run(&["check"], 1);
    assert!(
        out.stdout
            .contains("decisions-0002-one-config-file depends on decisions-0001-use-markdown"),
        "{}",
        out.stdout
    );
    let acked = ack_unresolved(
        &a,
        "The text this depends on still holds after the folder change and the date fix.",
    );
    assert!(
        acked.contains(&"guides-docs-guides-setup-intro on docs-overview".to_string()),
        "{acked:?}"
    );
    a.run(&["validate"], 0);
    a.run(&["check"], 0);
    a.run(&["lock"], 0);

    // A new document, linked to what it depends on.
    let out = a.run(&["new", "guides", "--title", "Rotate the report cache"], 0);
    assert!(
        out.stdout
            .contains("created docs/guides/rotate-the-report-cache.md"),
        "{}",
        out.stdout
    );
    a.append(
        "docs/guides/rotate-the-report-cache.md",
        "\nThe lifetime is the one `docs/decisions/0003-report-cache.md` sets.\n",
    );
    let out = a.run(&["mentions", "--touched"], 0);
    assert!(out.stdout.contains("1 unlinked mention"), "{}", out.stdout);
    a.run(
        &[
            "link",
            "guides-rotate-the-report-cache",
            "requires",
            "decisions-0003-report-cache",
        ],
        0,
    );
    let out = a.run(&["mentions", "--touched"], 0);
    assert!(out.stdout.contains("0 unlinked mentions"), "{}", out.stdout);

    // Moving a file keeps its ID; the text that writes its old path is updated by hand.
    std::fs::create_dir_all(a.path("docs/guides/ops")).unwrap();
    std::fs::rename(
        a.path("docs/guides/deploy/intro.md"),
        a.path("docs/guides/ops/deploy.md"),
    )
    .unwrap();
    a.run(&["validate"], 0);
    a.replace(
        "docs/overview.md",
        "`docs/guides/deploy/intro.md`",
        "`docs/guides/ops/deploy.md`",
    );

    // Deleting: impact first, then every reference to it is a finding to fix.
    let out = a.run(&["impact", "billing-limits"], 0);
    assert!(
        out.stdout.contains("direct 1 billing-api (hard)"),
        "{}",
        out.stdout
    );
    std::fs::remove_file(a.path("services/billing/docs/internal/limits.md")).unwrap();
    let out = a.run(&["validate"], 1);
    assert!(out.stdout.contains("ref.deleted-target"), "{}", out.stdout);
    a.replace(
        "services/billing/docs/api.md",
        "refs:\n  requires:\n    - billing-limits\n",
        "",
    );
    a.replace(
        "services/billing/docs/api.md",
        " Limits are in\n`services/billing/docs/internal/limits.md`.",
        "",
    );
    a.run(&["validate"], 0);
    // The path fix in the overview is a change to a dependency too.
    let acked = ack_unresolved(&a, "Only the path of the deploy guide changed.");
    assert_eq!(acked, ["guides-docs-guides-setup-intro on docs-overview"]);
    a.run(&["check"], 0);
    a.run(&["lock"], 0);
    a.run(&["lock", "--check"], 0);
}

/// The `relate` skill: a mention decided three ways (link, plain mention, not a link), a
/// rejected mention linked later, section references, coverage and the reference profile.
fn relate(rec: &Recorder, onboarded: &Path) {
    let dir = tempfile::tempdir().unwrap();
    copy_dir(onboarded, dir.path());
    let a = Agent {
        dir: dir.path().to_path_buf(),
        rec,
    };
    let out = a.run(&["mentions"], 0);
    assert!(
        out.stdout
            .contains("0 unlinked mentions (12 linked, 0 marked, 1 not a link)"),
        "{}",
        out.stdout
    );
    // The review rejected README -> overview; linking it later leaves the record unused.
    a.run(&["link", "doc-readme", "see-also", "docs-overview"], 0);
    let out = a.run(&["notlink", "--prune"], 0);
    assert!(out.stdout.contains("0 added, 1 pruned"), "{}", out.stdout);

    // New text with three mentions, decided three ways.
    a.append(
        "services/billing/docs/runbook.md",
        "\nThe limits are in `services/billing/docs/internal/limits.md`.\n",
    );
    a.append(
        "docs/guides/setup/intro.md",
        "\nWhy markdown: `docs/decisions/0001-use-markdown.md`. <!-- plumb:mention decisions-0001-use-markdown -->\n\nDeploying is covered in `docs/guides/deploy/intro.md`.\n",
    );
    let out = a.run(&["mentions", "services/billing/docs/runbook.md"], 0);
    assert!(out.stdout.contains("1 unlinked mention"), "{}", out.stdout);
    a.run(
        &[
            "notlink",
            "billing-runbook",
            "billing-limits",
            "--text",
            "services/billing/docs/internal/limits.md",
            "--reason",
            "The runbook only tells the reader where the limits are.",
        ],
        0,
    );
    let out = a.run(&["mentions", "guides-docs-guides-setup-intro"], 0);
    assert!(
        out.stdout
            .contains("1 unlinked mention (1 linked, 1 marked)"),
        "{}",
        out.stdout
    );
    a.run(
        &[
            "link",
            "guides-docs-guides-setup-intro",
            "see-also",
            "guides-docs-guides-deploy-intro",
        ],
        0,
    );
    let out = a.run(&["mentions"], 0);
    assert!(out.stdout.contains("0 unlinked mentions"), "{}", out.stdout);

    // The review of many mentions at once (nothing left to decide here).
    let review = a.run(&["mentions", "--review"], 0).stdout;
    a.write("review.jsonl", &review);
    a.run(&["mentions", "--apply", "review.jsonl"], 0);
    std::fs::remove_file(a.path("review.jsonl")).unwrap();

    // Section references.
    a.append(
        "docs/decisions/0002-one-config-file.md",
        "\n## Where settings live\n<!-- plumb:anchor settings-location -->\n\nThe file sits at the repository root.\n\n## History\n<!-- plumb:anchor history -->\n\nAdopted in February.\n",
    );
    a.append(
        "docs/decisions/0003-report-cache.md",
        "\n## Cache settings\n<!-- plumb:anchor cache-settings -->\n\nThe lifetime is one setting in that file.\n",
    );
    a.run(
        &[
            "link",
            "decisions-0003-report-cache#cache-settings",
            "requires",
            "decisions-0002-one-config-file#settings-location",
        ],
        0,
    );
    assert!(
        a.read("docs/decisions/0003-report-cache.md")
            .contains("<!-- plumb:requires decisions-0002-one-config-file#settings-location -->")
    );
    a.run(&["validate"], 0);
    // The changed decisions make their dependents stale; they still hold.
    ack_unresolved(
        &a,
        "Only new sections were added; the text this depends on is unchanged.",
    );
    a.run(&["check"], 0);
    a.run(&["lock"], 0);
    // A change elsewhere in the target document makes the section reference nothing stale.
    a.replace(
        "docs/decisions/0002-one-config-file.md",
        "Adopted in February.",
        "Adopted in late February.",
    );
    let v = a.json(&["stale"], 1);
    let pairs = v["result"]["entries"].as_array().unwrap();
    assert!(!pairs.is_empty());
    assert!(
        pairs
            .iter()
            .all(|p| p["dependent"] != "decisions-0003-report-cache#cache-settings"),
        "{v}"
    );

    // Gaps.
    let out = a.run(
        &[
            "coverage",
            "--from",
            "decisions",
            "--to",
            "guides",
            "--direction",
            "downstream",
        ],
        0,
    );
    assert!(
        out.stdout.contains("decisions-0004-drop-xml-export"),
        "{}",
        out.stdout
    );
    a.run(&["coverage", "--from", "guides", "--to", "decisions"], 0);
    let out = a.run(&["ref-profile"], 0);
    assert!(out.stdout.contains("requires (hard)"), "{}", out.stdout);

    // Make plumb find more relations: the relate skill's own TOML, adapted to this repository.
    a.write(
        "docs/rules.md",
        "---\nid: docs-rules\ntype: docs\ntitle: \"Rules\"\n---\n# Rules\n\n- R-1 One configuration file per service.\n",
    );
    a.replace(
        "docs/decisions/0002-one-config-file.md",
        "type: decisions\n",
        "type: decisions\ncode: \"Single File Rule\"\n",
    );
    a.replace(
        "docs/decisions/0003-report-cache.md",
        "type: decisions\n",
        "type: decisions\ndefines: [report cache]\n",
    );
    a.append(
        "services/billing/docs/runbook.md",
        "\nPer the Single File Rule the service reads one file, as R-1 says.\n",
    );
    a.append(
        "docs/guides/setup/intro.md",
        "\nThe Report Cache starts empty.\n",
    );
    a.append(
        "services/billing/docs/api.md",
        "\nFor outages, see `docs/runbook.md`.\n",
    );
    let wanted = [
        "billing-runbook names decisions-0002-one-config-file (name)",
        "billing-runbook names docs-rules (key)",
        "guides-docs-guides-setup-intro names decisions-0003-report-cache (term)",
        "billing-api names billing-runbook (path)",
    ];
    a.write("plumb.toml", &(a.read("plumb.toml") + "\n[doc_types.decisions.fields.code]\ndescription = \"The name the decision is cited by.\"\nrequired = false\nkind = \"string\"\n"));
    a.run(&["validate"], 1); // `defines` is no field until [terms] declares it
    let before = a.run(&["mentions"], 0).stdout;
    for w in wanted {
        assert!(
            !before.contains(w),
            "found before configuring: {w}\n{before}"
        );
    }
    let relate = plumb_core::skills::body("relate").unwrap();
    let toml = relate
        .split("```toml\n")
        .nth(1)
        .and_then(|t| t.split("```").next())
        .unwrap()
        .replace("services/payments", "services/billing");
    a.write("plumb.toml", &(a.read("plumb.toml") + "\n" + &toml));
    a.run(&["validate"], 0);
    let after = a.run(&["mentions"], 0).stdout;
    for w in wanted {
        assert!(
            after.contains(w),
            "not found after configuring: {w}\n{after}"
        );
    }
    // The repository's own skill now describes them.
    let outside = tempfile::tempdir().unwrap();
    let guide = outside.path().join("plumb-guide.md");
    a.run(&["guide", "--out", guide.to_str().unwrap()], 0);
    let text = std::fs::read_to_string(&guide).unwrap();
    for section in ["## Numbered items", "## Paths in sub-projects"] {
        assert!(text.contains(section), "{section}");
    }
}

/// The `discover` skill (010): the subject's mentions, its ranked candidates, a section without
/// an address anchored by the printed command, a link judged and made with section addresses,
/// a rejected candidate recorded as not related, the export for a retriever, the corpus-wide
/// pairs, then validate, check and lock.
fn discover(rec: &Recorder, onboarded: &Path) {
    let dir = tempfile::tempdir().unwrap();
    copy_dir(onboarded, dir.path());
    let a = Agent {
        dir: dir.path().to_path_buf(),
        rec,
    };
    // A dependency the text does not state (no ID, path or name): the runbook's purge step
    // follows the cache's eviction rule; the overview only shares the words.
    a.append(
        "docs/decisions/0003-report-cache.md",
        "\n## Eviction\n\nA stale report is evicted at the nightly purge watermark.\n",
    );
    a.append(
        "services/billing/docs/runbook.md",
        "\n## Nightly purge\n<!-- plumb:anchor nightly-purge -->\n\nCheck that the nightly purge \
         watermark evicted every stale report.\n",
    );
    a.append(
        "docs/overview.md",
        "\nThe purge watermark of the old exporter evicted stale reports nightly.\n",
    );
    let subject = "billing-runbook#nightly-purge";

    // 1. The subject's mentions first.
    a.run(&["mentions", "services/billing/docs/runbook.md"], 0);
    // 2. The ranked candidates.
    let v = a.json(&["related", subject], 0);
    let entries = v["result"]["entries"].as_array().unwrap().clone();
    let at = |entries: &[Value], heading: &str| {
        entries
            .iter()
            .position(|e| e["heading"] == heading)
            .unwrap_or_else(|| panic!("no {heading}: {entries:?}"))
    };
    let eviction = &entries[at(&entries, "Eviction")];
    assert_eq!(eviction["address"], Value::Null, "{eviction}");
    assert_eq!(eviction["within"], "decisions-0003-report-cache");
    let text = a.run(&["related", subject], 0).stdout;
    let cmd = eviction["anchor_command"].as_str().unwrap();
    assert!(text.contains(&format!("anchor: {cmd}")), "{text}");
    // Sections without an address: run the printed command first.
    let words = shell_words(cmd);
    assert_eq!(words[..2], ["plumb", "anchor"]);
    let args: Vec<&str> = words[1..].iter().map(String::as_str).collect();
    let out = a.run(&args, 0);
    assert!(
        out.stdout.contains("decisions-0003-report-cache#eviction"),
        "{}",
        out.stdout
    );
    // 3–4. Both ends read and judged: the runbook step depends on the eviction rule.
    a.run(
        &[
            "link",
            subject,
            "requires",
            "decisions-0003-report-cache#eviction",
        ],
        0,
    );
    // The overview only shares words: rejected and recorded.
    let v = a.json(&["related", subject], 0);
    let entries = v["result"]["entries"].as_array().unwrap().clone();
    assert!(
        !entries
            .iter()
            .any(|e| e["address"] == "decisions-0003-report-cache#eviction"),
        "{entries:?}"
    );
    assert!(
        v["result"]["excluded"]["linked"].as_u64().unwrap() >= 1,
        "{v}"
    );
    let overview = &entries[entries
        .iter()
        .position(|e| e["path"] == "docs/overview.md")
        .unwrap_or_else(|| panic!("no overview: {entries:?}"))];
    let candidate = overview["address"].as_str().unwrap().to_string();
    a.run(
        &[
            "notlink",
            subject,
            &candidate,
            "--related",
            "--reason",
            "The overview describes the old exporter; nothing in it constrains the purge.",
        ],
        0,
    );
    let v = a.json(&["related", subject], 0);
    assert!(
        !v["result"]["entries"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["path"] == "docs/overview.md"),
        "{v}"
    );
    assert!(
        v["result"]["excluded"]["notlinked"].as_u64().unwrap() >= 1,
        "{v}"
    );
    // A host retriever works from the export.
    let v = a.json(&["sections", "billing-runbook"], 0);
    assert!(
        v["result"]["segments"]
            .as_array()
            .unwrap()
            .iter()
            .any(|s| s["address"] == subject),
        "{v}"
    );
    a.run(&["sections"], 0);
    // The whole knowledge base at once.
    let v = a.json(&["related", "--all"], 0);
    assert!(v["result"]["pairs"].is_array(), "{v}");
    // Reading budget: gaps and hubs.
    a.run(&["coverage", "--from", "decisions", "--to", "guides"], 0);
    a.run(&["graph"], 0);
    // After linking.
    a.run(&["validate"], 0);
    ack_unresolved(
        &a,
        "Only new sections were added; the text this depends on is unchanged.",
    );
    a.run(&["check"], 0);
    a.run(&["lock"], 0);
}

/// The `maintain` skill: catching staleness, a schema change, renaming, the lock and record
/// files after a union merge, cleanup, upgrading plumb (SC-006), CI and the view.
fn maintain(rec: &Recorder, onboarded: &Path, outside: &Path) {
    let dir = tempfile::tempdir().unwrap();
    copy_dir(onboarded, dir.path());
    let a = Agent {
        dir: dir.path().to_path_buf(),
        rec,
    };
    let base = tempfile::tempdir().unwrap();
    for f in ["plumb.lock", "plumb.snapshot"] {
        std::fs::copy(a.path(f), base.path().join(f)).unwrap();
    }
    a.run(&["guide"], 0);
    a.run(&["guide", "--check"], 0);

    // Catching staleness: a change made elsewhere (a pull).
    a.replace(
        "services/billing/docs/internal/limits.md",
        "one hundred",
        "two hundred",
    );
    let out = a.run(&["status"], 0);
    assert!(
        out.stdout.contains("Review the 1 unresolved dependent"),
        "{}",
        out.stdout
    );
    let out = a.run(&["stale"], 1);
    assert!(
        out.stdout
            .contains("unresolved: billing-api depends on billing-limits"),
        "{}",
        out.stdout
    );
    a.run(
        &[
            "ack",
            "billing-api",
            "--on",
            "billing-limits",
            "--reason",
            "The API description names no number; it points to the limits.",
        ],
        0,
    );
    // CI on a pull request: against the target branch's lock.
    let baseline = base.path().join("plumb.lock");
    let out = a.run(&["stale", "--baseline", baseline.to_str().unwrap()], 0);
    assert!(
        out.stdout
            .contains("acknowledged: billing-api depends on billing-limits"),
        "{}",
        out.stdout
    );
    a.run(&["check"], 0);
    a.run(&["lock"], 0);
    a.run(&["ack", "--prune"], 0);

    // Changing the schema: an error in plumb.toml first, then a new document type.
    a.append(
        "plumb.toml",
        "\n[doc_types.notes]\nid_prefix = \"notes\"\ndir = \"docs/notes\"\n",
    );
    let out = a.run(&["validate"], 3);
    assert!(out.stdout.contains("doc_types.notes"), "{}", out.stdout);
    a.replace(
        "plumb.toml",
        "[doc_types.notes]\n",
        "[doc_types.notes]\ndescription = \"Meeting notes, one file per meeting.\"\n",
    );
    a.append(
        "plumb.toml",
        "[doc_types.notes.fields.title]\ndescription = \"Title.\"\nrequired = true\nkind = \"string\"\n",
    );
    a.write(
        "docs/notes/kickoff.md",
        "# Kickoff\n\nWe agreed on the scope.\n",
    );
    let out = a.run(&["validate"], 1);
    assert!(
        out.stdout.contains("docs/notes/kickoff.md"),
        "{}",
        out.stdout
    );
    a.run(&["adopt", "notes", "docs/notes/*.md"], 0);
    a.run(&["new", "notes", "--title", "Planning meeting"], 0);
    a.run(&["validate"], 0);
    a.run(&["plugin", "--check"], 1);
    a.run(&["guide", "--check"], 1);
    a.run(&["plugin", "--project", "--host", "all"], 0);
    a.run(&["guide"], 0);
    a.run(&["plugin", "--check"], 0);
    a.run(&["guide", "--check"], 0);
    a.run(&["check"], 0);
    a.run(&["lock"], 0);

    // Renaming.
    a.run(
        &[
            "rename-id",
            "guides-docs-guides-setup-intro",
            "guides-local-setup",
        ],
        0,
    );
    assert!(a.read("AGENTS.md").contains("guides-local-setup"));
    a.run(&["validate"], 0);
    a.run(&["check"], 0);
    a.run(&["lock"], 0);

    // Record files after a union merge: duplicated lines.
    for f in ["plumb.acks", "plumb.notlinks"] {
        let text = a.read(f);
        let last = text.lines().last().unwrap().to_string();
        a.append(f, &format!("{last}\n"));
    }
    let out = a.run(&["validate"], 1);
    assert!(out.stdout.contains("acks.not-canonical"), "{}", out.stdout);
    a.run(&["ack", "--normalize"], 0);
    a.run(&["escalate", "--normalize"], 0);
    a.run(&["notlink", "--normalize"], 0);
    a.run(&["validate"], 0);
    a.run(&["escalate", "--prune"], 0);
    a.run(&["notlink", "--prune"], 0);
    a.run(&["lock", "--check"], 0);

    // Upgrading plumb (SC-006): installed skills from another version.
    let home = outside.join("home-maintain");
    std::fs::create_dir_all(&home).unwrap();
    let h = home.to_str().unwrap();
    a.run(&["skill", "--install", "--home", h], 0);
    let installed = home.join(".claude/skills/plumb-edit/SKILL.md");
    let text = std::fs::read_to_string(&installed).unwrap();
    let version = format!("plumb-version: \"{}\"", env!("CARGO_PKG_VERSION"));
    assert!(text.contains(&version));
    std::fs::write(
        &installed,
        text.replace(&version, "plumb-version: \"0.0.1\""),
    )
    .unwrap();
    let out = a.run(&["skill", "--install", "--check", "--home", h], 1);
    assert!(
        out.stdout
            .contains("differs .claude/skills/plumb-edit/SKILL.md"),
        "{}",
        out.stdout
    );
    a.run(&["skill", "--install", "--home", h], 0);
    a.run(&["skill", "--install", "--check", "--home", h], 0);
    a.run(&["plugin", "--project", "--host", "all"], 0);
    a.run(&["plugin", "--check", "--project", "--host", "all"], 0);
    a.run(&["guide"], 0);
    a.run(&["guide", "--check"], 0);
    a.run(&["skill", "edit"], 0);
    a.run(&["check"], 0);

    // CI.
    a.run(&["validate"], 0);
    a.run(&["check"], 0);
    a.run(&["guide", "--check"], 0);
    a.run(&["stale", "--baseline", baseline.to_str().unwrap()], 0);
    a.run(&["lock", "--check"], 0);
    a.run(&["plugin", "--check"], 0);

    // Showing the knowledge base, and the question commands.
    let view = outside.join("view.html");
    a.run(&["view", "--out", view.to_str().unwrap()], 0);
    assert!(view.is_file());
    let v = a.json(&["graph"], 0);
    assert!(
        v["result"]["nodes"]
            .as_array()
            .is_some_and(|n| !n.is_empty())
    );
    a.run(&["requirements", "billing-api"], 0);
    a.run(&["impact", "decisions-0002-one-config-file"], 0);
}

#[test]
fn every_skill_step_runs_end_to_end() {
    let rec = Recorder::default();
    let outside = tempfile::tempdir().unwrap();
    let onboarded = onboard(&rec, outside.path());
    onboard_repairs(&rec);
    edit(&rec, onboarded.path());
    relate(&rec, onboarded.path());
    discover(&rec, onboarded.path());
    maintain(&rec, onboarded.path(), outside.path());

    // FR-031: every command a skill body or description mentions was run by some scenario with
    // the same subcommand and at least the flags it names.
    let mut uncovered = Vec::new();
    let mut checked = 0;
    for s in plumb_core::skills::list() {
        let body = plumb_core::skills::body(s.name).unwrap();
        for text in [body.as_str(), s.description] {
            for m in mentions(text) {
                checked += 1;
                if !rec.covers(&m) {
                    uncovered.push(format!("skill {}: `{}`", s.name, m.text));
                }
            }
        }
    }
    assert!(checked > 80, "{checked} mentions");
    assert!(
        uncovered.is_empty(),
        "mentioned but never run:\n{}",
        uncovered.join("\n")
    );
}
