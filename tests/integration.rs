use assert_cmd::Command;

fn cmd() -> Command {
    Command::cargo_bin("boxes").unwrap()
}

#[test]
fn three_nodes_with_edges_succeeds() {
    cmd()
        .arg("tests/data/three_nodes.txt")
        .assert()
        .success();
}

#[test]
fn three_nodes_output_contains_all_nodes() {
    let output = cmd()
        .arg("tests/data/three_nodes.txt")
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();

    let stdout = String::from_utf8(output).unwrap();
    assert!(stdout.contains("Node A"));
    assert!(stdout.contains("Node B"));
    assert!(stdout.contains("Node C"));
}

#[test]
fn single_node_succeeds() {
    cmd()
        .arg("tests/data/single_node.txt")
        .assert()
        .success();
}

#[test]
fn no_edges_succeeds() {
    cmd()
        .arg("tests/data/no_edges.txt")
        .assert()
        .success();
}

#[test]
fn nonexistent_file_fails() {
    cmd()
        .arg("tests/data/nonexistent.txt")
        .assert()
        .failure();
}

#[test]
fn stdin_input_succeeds() {
    cmd()
        .write_stdin("Alpha\nFirst.\n\nBeta\nSecond.\n")
        .assert()
        .success();
}

// --- Chain tests ---

#[test]
fn chain_three_nodes_succeeds() {
    cmd()
        .arg("tests/data/chain.txt")
        .assert()
        .success();
}

#[test]
fn chain_output_contains_arrows() {
    let output = cmd()
        .arg("tests/data/chain.txt")
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();

    let stdout = String::from_utf8(output).unwrap();
    let arrow_count = stdout.matches('\u{25BC}').count();
    assert_eq!(arrow_count, 2);
}

// --- Diamond tests ---

#[test]
fn diamond_succeeds() {
    cmd()
        .arg("tests/data/diamond.txt")
        .assert()
        .success();
}

#[test]
fn diamond_output_contains_all_nodes() {
    let output = cmd()
        .arg("tests/data/diamond.txt")
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();

    let stdout = String::from_utf8(output).unwrap();
    for node in &["A", "B", "C", "D"] {
        assert!(stdout.contains(node), "missing node: {}", node);
    }
}

#[test]
fn diamond_has_four_arrows() {
    let output = cmd()
        .arg("tests/data/diamond.txt")
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();

    let stdout = String::from_utf8(output).unwrap();
    let arrow_count = stdout.matches('\u{25BC}').count();
    assert_eq!(arrow_count, 4);
}

// --- Cycle tests ---

#[test]
fn cycle_fails() {
    cmd()
        .arg("tests/data/cycle.txt")
        .assert()
        .failure();
}

#[test]
fn cycle_error_message_mentions_cycle() {
    cmd()
        .arg("tests/data/cycle.txt")
        .assert()
        .failure()
        .stderr(predicates::str::contains("cycle"));
}

// --- Empty input tests ---

#[test]
fn empty_file_succeeds() {
    cmd()
        .arg("tests/data/empty.txt")
        .assert()
        .success();
}

#[test]
fn empty_file_produces_no_output() {
    let output = cmd()
        .arg("tests/data/empty.txt")
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();

    let stdout = String::from_utf8(output).unwrap();
    assert!(stdout.trim().is_empty());
}

// --- Long body tests ---

#[test]
fn long_body_succeeds() {
    cmd()
        .arg("tests/data/long_body.txt")
        .assert()
        .success();
}

#[test]
fn long_body_output_contains_nodes() {
    let output = cmd()
        .arg("tests/data/long_body.txt")
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();

    let stdout = String::from_utf8(output).unwrap();
    assert!(stdout.contains("A"));
    assert!(stdout.contains("B"));
}

// --- Tree tests ---

#[test]
fn tree_succeeds() {
    cmd()
        .arg("tests/data/tree.txt")
        .assert()
        .success();
}

#[test]
fn tree_output_contains_all_nodes() {
    let output = cmd()
        .arg("tests/data/tree.txt")
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();

    let stdout = String::from_utf8(output).unwrap();
    for node in &["Root", "Left", "Right", "LeftChild", "RightChild"] {
        assert!(stdout.contains(node), "missing node: {}", node);
    }
}

#[test]
fn tree_has_four_arrows() {
    let output = cmd()
        .arg("tests/data/tree.txt")
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();

    let stdout = String::from_utf8(output).unwrap();
    let arrow_count = stdout.matches('\u{25BC}').count();
    assert_eq!(arrow_count, 4);
}

// --- Stdin edge cases ---

#[test]
fn stdin_with_edges_succeeds() {
    cmd()
        .write_stdin("X\n\nY\n\nX -> Y\n")
        .assert()
        .success();
}

#[test]
fn stdin_empty_succeeds() {
    cmd()
        .write_stdin("")
        .assert()
        .success();
}