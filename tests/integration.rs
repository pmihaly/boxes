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
