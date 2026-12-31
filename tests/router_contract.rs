//! Rust-only harness for native Atto routing fixtures.
//! Passing host tests DOES NOT establish executed guest semantics.

use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const GUESTS: &[&str] = &[
    "guest_router_adversarial",
    "guest_method_tokens",
    "guest_snapshot_isolation",
    "guest_capture_precedence",
    "guest_route_name_validation",
    "guest_generation_witness",
];

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

// Existing host-admission orchestration predates the native router migration.
// Keep the production implementation and guest tests Rust/Atto-only; admit
// only when a file is one of the already tracked host utilities.
const HISTORICAL_HOST_UTILITIES: &[&str] = &[
    "scripts/bounded_process.py",
    "scripts/check-backend.py",
    "scripts/test-backend-checker.py",
    "scripts/test_backend_contract_wave31_20261105.py",
    "scripts/test_bounded_process_descendant_cleanup_20261105.py",
    "scripts/test_bounded_process_host_exits_wave21_20261105.py",
    "scripts/test_bounded_process_host_wave15_20261105.py",
    "scripts/test_bounded_process_integrity_wave23_20261105.py",
    "tests/test_ci_checkout_head_20261106.py",
];

fn check_language_policy(dir: &Path) {
    for item in fs::read_dir(dir).expect("read project directory") {
        let item = item.expect("read entry");
        let path = item.path();
        let name = item.file_name();
        let metadata = fs::symlink_metadata(&path).expect("inspect entry metadata");
        assert!(!metadata.file_type().is_symlink(),
            "symlinks are prohibited in the source/test tree: {}", path.display());
        if metadata.is_dir() {
            assert_ne!(name.as_os_str(), OsStr::new("__pycache__"),
                "Python cache directory forbidden: {}", path.display());
            if name.as_os_str() != OsStr::new(".git")
                && name.as_os_str() != OsStr::new("target")
            {
                check_language_policy(&path);
            }
        } else {
            assert!(metadata.is_file(), "nonregular file forbidden: {}", path.display());
            let file_name = name.to_string_lossy().to_ascii_lowercase();
            let ext = path.extension().and_then(OsStr::to_str)
                .unwrap_or("").to_ascii_lowercase();
            let relative = path.strip_prefix(root()).expect("path within project");
            let historical_host = HISTORICAL_HOST_UTILITIES.iter()
                .any(|allowed| relative == Path::new(allowed));
            assert!((ext == "py" && historical_host
                || !matches!(ext.as_str(), "py" | "pyc" | "pyo" | "pyd"))
                && !matches!(file_name.as_str(),
                    "requirements.txt" | "pyproject.toml" | "pipfile" | "pipfile.lock"
                    | "poetry.lock" | ".python-version"),
                "Python file/dependency forbidden: {}", path.display());
            if matches!(ext.as_str(), "yml" | "yaml" | "sh" | "bash") {
                let content = fs::read_to_string(&path).expect("read workflow/script");
                let normalized = content.to_ascii_lowercase();
                for line in normalized.lines() {
                    let approved_host_command = relative == Path::new(".github/workflows/host-admission.yml")
                        && matches!(line.trim(),
                            "run: python3 -m unittest discover -s tests -p test_ci_checkout_head_20261106.py -v"
                            | "- run: python3 scripts/test-backend-checker.py -v");
                    for forbidden in ["python3 ", "python ", "pytest", "pip install"] {
                        assert!(approved_host_command || !line.contains(forbidden),
                            "unadmitted Python execution in workflow/script: {}", path.display());
                    }
                }
            }
        }
    }
}

#[test]
fn rejects_new_python_implementation_and_guest_tests() {
    check_language_policy(&root());
}

#[test]
fn native_atto_calls_use_implicit_borrow_and_explicit_mutable_loans() {
    for path in std::iter::once(root().join("src/http_routing.atto")).chain(
        GUESTS.iter().map(|guest| root().join(format!("tests/{guest}.atto")))
    ) {
        let source = fs::read_to_string(&path).expect("read native Atto source");
        for (line_number, line) in source.lines().enumerate() {
            assert!(!line.contains("rt borrow ") && !line.contains("rt mut borrow "),
                "legacy runtime borrow spelling in {}:{}",
                path.display(), line_number + 1);
        }
    }
    let source = fs::read_to_string(root().join("src/http_routing.atto"))
        .expect("read native Atto router");
    for call in [
        "self.advance(node_index, segment)",
        "self.match_node(0, 0, request_path_value, borrow! budget)",
        "0, 0, verified_path, borrow! replay_budget",
        "self.decision_path_matches(endpoint, verified_path)",
        "self.has_method(endpoint, \"GET\")",
    ] {
        assert!(source.contains(call), "missing canonical borrow call: {call}");
    }
    assert!(source.contains("mut SearchBudget budget"),
        "mutable budget formal must retain exclusive write authority");
    assert!(!source.contains("borrow mut SearchBudget"),
        "old mutable borrow formal must not recur");
}

#[test]
fn string_keys_use_atto_value_equality_not_identity() {
    let source = fs::read_to_string(root().join("src/http_routing.atto"))
        .expect("missing native Atto routing source");
    for required in [
        "previous.value eq segment.value",
        "self.static_names.get(index) eq literal_value",
        "self.static_literals.get(edge_index) eq segment",
        "self.targets_value.get(index).method eq method_value",
        "endpoint.method_at(index) eq method_value",
        "method_value eq \"HEAD\"",
        "method_value eq \"OPTIONS\"",
        "self.nodes[node_index].param_name neq segment.value",
        "actual neq segment.value",
        "segment.value eq name",
        "decision.route_template neq endpoint.template()",
        "target.operation_id neq decision.operation_id",
    ] {
        assert!(source.contains(required), "missing Atto string value comparison: {required}");
    }
    for prohibited in [
        ".value == ", ".value != ", ".method == ", ".method != ",
        ".param_name == ", ".param_name != ", ".wildcard_name == ",
        ".wildcard_name != ", "method_value == ", "method_value != ",
        "actual == ", "actual != ", "segment == \".\"",
        "segment == \"..\"",
    ] {
        assert!(!source.contains(prohibited),
            "string identity operator used where value equality is required: {prohibited}");
    }
}

#[test]
fn owned_getters_are_not_called_inside_dispatch_or_capture_loops() {
    let source = fs::read_to_string(root().join("src/http_routing.atto"))
        .expect("read native Atto router");
    // pattern() and path() copy every segment and target_at() builds a full
    // target. Calling them per segment or per comparison makes one capture
    // quadratic in the pattern length and allocates on every method check.
    assert!(!source.contains("endpoint.pattern()."),
        "bind the owned pattern snapshot once instead of copying it per use");
    assert!(!source.contains("decision.path()."),
        "bind the owned request path once instead of copying it per use");
    assert!(!source.contains("target_at(index).method"),
        "method comparisons must not build a full target snapshot");
    let capture = source.split("pub capture(").nth(1).expect("capture method")
        .split("pub capture_one(").next().expect("end of capture method");
    let before_loop = capture.split("for (").next().expect("capture prologue");
    assert_eq!(before_loop.matches("endpoint.pattern()").count(), 1);
    assert_eq!(capture.matches("endpoint.pattern()").count(), 1,
        "capture must copy the pattern exactly once, before its loop");
}

#[test]
fn native_router_is_atto_not_a_host_reference() {
    let path = root().join("src/http_routing.atto");
    let source = fs::read_to_string(path).expect("missing native Atto routing implementation");
    assert!(source.contains("define pub module http_routing as"));
    for contract in ["request_path_checked", "pub fnc builder()", "capture_one", "is_method_not_allowed"] {
        assert!(source.contains(contract), "missing native contract: {contract}");
    }
}

#[test]
fn route_registration_and_method_resolution_fail_closed_in_atto_source() {
    let source = fs::read_to_string(root().join("src/http_routing.atto"))
        .expect("missing native Atto router");
    for required in [
        "segment.value.starts_with(first)",
        "set remaining <- remaining.replace_literal(allowed, \"\")",
        "if !starts_lowercase do",
        "if remaining neq \"\" do",
        "pub is_invalid_method() -> bool",
        "if !canonical_method(method_value) do",
        "return new Decision(5, -1, -1, -1, -1, -1",
        "if segments.size > 128 do",
        "if max_segments > 128 do",
        "if max_match_steps > 16384 do",
    ] {
        assert!(source.contains(required),
            "missing production .atto admission guard: {required}");
    }
    assert_eq!(source.matches("fnc canonical_method(String method_value) -> bool").count(), 1,
        "one shared registration-time and request-time method validator");
    let size_check = source.find("if pattern.size() > self.max_segments_value do")
        .expect("missing cheap pattern length preflight");
    let validity_check = source.find("if !pattern.is_valid() do")
        .expect("missing route structural validation");
    assert!(size_check < validity_check,
        "large patterns must be rejected before duplicate-name quadratic scanning");
    assert!(source.contains(
        "return new Decision(5, -1, -1, -1, -1, -1, \"\", \"\", false, new RequestPath(new Array<String>()), share! self.generation_witness);"),
        "reject invalid methods without copying untrusted request path");

    let fixture = fs::read_to_string(root().join("tests/guest_route_name_validation.atto"))
        .expect("missing actual Atto guest negative fixture");
    for case in ["param(\"Bad\")", "param(\"9id\")", "param(\"_id\")",
        "param(\"user-id\")", "param(\"café\")", "wildcard(\"Bad\")",
        "is_invalid_method()", "builder.build().route_count() == 1",
        "request_path_checked(segments).is_err()",
        "request_path_checked(Array.of(\"users\", \"..\")).is_err()",
        "set_limits(129, 4096).is_err()",
        "set_limits(128, 16385).is_err()"] {
        assert!(fixture.contains(case), "guest fixture lacks case: {case}");
    }
}

#[test]
fn registration_and_request_method_validators_do_not_drift() {
    let source = fs::read_to_string(root().join("src/http_routing.atto"))
        .expect("read Atto router");
    assert_eq!(source.matches("fnc canonical_method(String method_value) -> bool {").count(), 1,
        "one implementation prevents token-validation policy drift");
    assert_eq!(source.matches("if !canonical_method(method_value) do").count(), 2,
        "both registration and request resolution must call the shared validator");
}

#[test]
fn route_security_guest_golden_covers_every_assertion() {
    let source = fs::read_to_string(root().join("tests/guest_route_name_validation.atto"))
        .expect("missing Atto hardening guest");
    let golden = fs::read_to_string(root().join("tests/guest_route_name_validation.expected"))
        .expect("missing Atto hardening golden");
    let cases = source.matches("stdio.println(").count();
    let lines: Vec<&str> = golden.lines().collect();
    assert!(cases >= 19, "Atto guest negative cases were dropped");
    assert_eq!(cases, lines.len(), "guest assertion count and golden output disagree");
    assert!(lines.iter().all(|line| *line == "true"),
        "negative guest fixture must print true for every admitted assertion");
}

#[test]
fn native_guest_fixtures_are_nonempty_and_paired() {
    for guest in GUESTS {
        let source = root().join(format!("tests/{guest}.atto"));
        let golden = root().join(format!("tests/{guest}.expected"));
        for file in [&source, &golden] {
            let metadata = fs::symlink_metadata(file).expect("missing fixture/golden");
            assert!(metadata.file_type().is_file() && !metadata.file_type().is_symlink(),
                "fixture must be regular file, not symlink: {}", file.display());
            assert!(metadata.len() > 0, "empty guest fixture or golden: {}", file.display());
        }
        let content = fs::read_to_string(source).expect("read guest fixture");
        assert!(content.contains("../src/http_routing"),
            "{guest} fails to import native Atto routing module");
    }
}

fn execute(compiler: &OsStr, source: &Path, args: &[&str]) -> Vec<u8> {
    let result = Command::new(compiler)
        .args(args)
        .arg(source)
        .current_dir(root())
        .output()
        .expect("failed to start Atto compiler");
    assert!(result.status.success(),
        "guest compiler failed for {} {:?}: {}",
        source.display(), args, String::from_utf8_lossy(&result.stderr));
    result.stdout
}

#[test]
#[ignore = "requires compatible ATTO_COMPILER and executes real native Atto fixtures"]
fn run_native_atto_guest_suite() {
    let compiler = std::env::var_os("ATTO_COMPILER")
        .expect("ATTO_COMPILER must name a compatible executable compiler");
    let source_dir = std::env::var_os("ATTO_COMPILER_SOURCE_DIR")
        .expect("ATTO_COMPILER_SOURCE_DIR must point to the exact source checkout");
    let expected = std::env::var("ATTO_COMPILER_SHA")
        .expect("ATTO_COMPILER_SHA must be a pinned 40-character Git commit");
    assert!(expected.len() == 40
        && expected.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)),
        "ATTO_COMPILER_SHA must be a full lowercase Git SHA");
    let check_git = |args: &[&str]| {
        let output = Command::new("git").arg("-C").arg(&source_dir).args(args)
            .output().expect("inspect pinned compiler checkout");
        assert!(output.status.success(),
            "git checkout inspection failed: {}", String::from_utf8_lossy(&output.stderr));
        String::from_utf8(output.stdout).expect("git output was not UTF-8")
    };
    let actual = check_git(&["rev-parse", "HEAD"]);
    assert_eq!(actual.trim(), expected, "compiler source commit differs from pin");
    assert!(check_git(&["status", "--porcelain", "--untracked-files=all"]).trim().is_empty(),
        "compiler source checkout is dirty; guest proof is not attributable");
    for guest in GUESTS {
        let source = root().join(format!("tests/{guest}.atto"));
        let golden = fs::read(root().join(format!("tests/{guest}.expected")))
            .expect("read golden file");
        execute(&compiler, &source, &["--check", "--platform=server"]);
        let stdout = execute(&compiler, &source, &["--platform=server"]);
        assert_eq!(stdout, golden, "native guest output mismatch for {guest}");
    }
}
