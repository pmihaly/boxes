use assert_cmd::Command;

fn cmd() -> Command {
    Command::cargo_bin("boxes").unwrap()
}

fn run_file_stdout(path: &str) -> String {
    let output = cmd()
        .arg(path)
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    String::from_utf8(output).unwrap()
}

#[test]
fn three_nodes_with_edges_succeeds() {
    cmd().arg("tests/data/three_nodes.txt").assert().success();
}

#[test]
fn three_nodes_output_contains_all_nodes() {
    let stdout = run_file_stdout("tests/data/three_nodes.txt");
    assert!(stdout.contains("Node A"));
    assert!(stdout.contains("Node B"));
    assert!(stdout.contains("Node C"));
}

#[test]
fn single_node_succeeds() {
    cmd().arg("tests/data/single_node.txt").assert().success();
}

#[test]
fn no_edges_succeeds() {
    cmd().arg("tests/data/no_edges.txt").assert().success();
}

#[test]
fn nonexistent_file_fails() {
    cmd().arg("tests/data/nonexistent.txt").assert().failure();
}

#[test]
fn stdin_input_succeeds() {
    cmd()
        .write_stdin("Alpha\nFirst.\n\nBeta\nSecond.\n")
        .assert()
        .success();
}

#[test]
fn chain_three_nodes_succeeds() {
    cmd().arg("tests/data/chain.txt").assert().success();
}

#[test]
fn chain_output_contains_arrows() {
    let stdout = run_file_stdout("tests/data/chain.txt");
    let arrow_count = stdout.matches('\u{25BC}').count();
    assert_eq!(arrow_count, 2);
}

#[test]
fn diamond_succeeds() {
    cmd().arg("tests/data/diamond.txt").assert().success();
}

#[test]
fn diamond_output_contains_all_nodes() {
    let stdout = run_file_stdout("tests/data/diamond.txt");
    for node in &["A", "B", "C", "D"] {
        assert!(stdout.contains(node), "missing node: {}", node);
    }
}

#[test]
fn diamond_has_arrows() {
    let stdout = run_file_stdout("tests/data/diamond.txt");
    let arrow_count = stdout.matches('\u{25BC}').count();
    assert_eq!(arrow_count, 4);
}

#[test]
fn cycle_fails() {
    cmd()
        .arg("tests/data/cycle.txt")
        .assert()
        .success()
        .stderr(predicates::str::contains("cycle"));
}

#[test]
fn cycle_error_message_mentions_cycle() {
    cmd()
        .arg("tests/data/cycle.txt")
        .assert()
        .success()
        .stderr(predicates::str::contains("cycle"));
}

#[test]
fn empty_file_shows_help() {
    cmd()
        .arg("tests/data/empty.txt")
        .assert()
        .failure()
        .stderr(predicates::str::contains("Usage: boxes"));
}

#[test]
fn empty_file_produces_no_stdout() {
    cmd()
        .arg("tests/data/empty.txt")
        .assert()
        .failure()
        .stdout("");
}

#[test]
fn long_body_succeeds() {
    cmd().arg("tests/data/long_body.txt").assert().success();
}

#[test]
fn long_body_output_contains_nodes() {
    let stdout = run_file_stdout("tests/data/long_body.txt");
    assert!(stdout.contains("A"));
    assert!(stdout.contains("B"));
}

#[test]
fn tree_succeeds() {
    cmd().arg("tests/data/tree.txt").assert().success();
}

#[test]
fn tree_output_contains_all_nodes() {
    let stdout = run_file_stdout("tests/data/tree.txt");
    for node in &["Root", "Left", "Right", "LeftChild", "RightChild"] {
        assert!(stdout.contains(node), "missing node: {}", node);
    }
}

#[test]
fn tree_has_four_arrows() {
    let stdout = run_file_stdout("tests/data/tree.txt");
    let arrow_count = stdout.matches('\u{25BC}').count();
    assert_eq!(arrow_count, 4);
}

#[test]
fn stdin_with_edges_succeeds() {
    cmd().write_stdin("X\n\nY\n\nX -> Y\n").assert().success();
}

#[test]
fn stdin_empty_shows_help() {
    cmd()
        .write_stdin("")
        .assert()
        .failure()
        .stderr(predicates::str::contains("Usage: boxes"));
}

// --- Skip-edge / box-cleansing tests ---

fn interior_between_borders(line: &str) -> Vec<char> {
    let chars: Vec<char> = line.chars().collect();
    let positions: Vec<usize> = chars
        .iter()
        .enumerate()
        .filter(|(_, c)| **c == '\u{2502}')
        .map(|(i, _)| i)
        .collect();
    if positions.len() >= 2 {
        chars[positions[0] + 1..positions[positions.len() - 1]].to_vec()
    } else {
        vec![]
    }
}

#[test]
fn three_edges_succeeds() {
    cmd().arg("tests/data/three_edges.txt").assert().success();
}

#[test]
fn three_edges_has_skip_edge_arrows() {
    let stdout = run_file_stdout("tests/data/three_edges.txt");
    let arrow_count = stdout.matches('\u{25BC}').count();
    assert_eq!(
        arrow_count, 3,
        "expected arrows for API Gateway->Auth Service, Auth Service->User Service, API Gateway->User Service"
    );
}

#[test]
fn three_edges_middle_box_clean() {
    let stdout = run_file_stdout("tests/data/three_edges.txt");
    for line in stdout.lines() {
        if line.contains("Auth Service") {
            let interior = interior_between_borders(line);
            assert!(
                !interior.contains(&'\u{25BC}') && !interior.contains(&'\u{2502}'),
                "edge chars inside Auth Service box: {line:?}"
            );
        }
    }
}

#[test]
fn diamond_skip_succeeds() {
    cmd().arg("tests/data/diamond_skip.txt").assert().success();
}

#[test]
fn diamond_skip_all_nodes_present() {
    let stdout = run_file_stdout("tests/data/diamond_skip.txt");
    for node in &["Top", "MidLeft", "MidRight", "Bottom"] {
        assert!(stdout.contains(node), "missing node: {node}");
    }
}

#[test]
fn diamond_skip_middle_boxes_clean() {
    let stdout = run_file_stdout("tests/data/diamond_skip.txt");
    for line in stdout.lines() {
        if line.contains("MidLeft") || line.contains("MidRight") {
            let interior = interior_between_borders(line);
            assert!(
                !interior.contains(&'\u{25BC}'),
                "arrow inside middle box: {line:?}"
            );
        }
    }
}

#[test]
fn deep_chain_skip_succeeds() {
    cmd()
        .arg("tests/data/deep_chain_skip.txt")
        .assert()
        .success();
}

#[test]
fn deep_chain_skip_all_nodes_present() {
    let stdout = run_file_stdout("tests/data/deep_chain_skip.txt");
    for node in &["Level1", "Level2", "Level3", "Level4"] {
        assert!(stdout.contains(node), "missing node: {node}");
    }
}

#[test]
fn deep_chain_skip_intermediate_boxes_clean() {
    let stdout = run_file_stdout("tests/data/deep_chain_skip.txt");
    for line in stdout.lines() {
        if line.contains("Level2") || line.contains("Level3") {
            let interior = interior_between_borders(line);
            assert!(
                !interior.contains(&'\u{25BC}'),
                "arrow inside intermediate box: {line:?}"
            );
        }
    }
}

#[test]
fn full_mesh_succeeds() {
    cmd().arg("tests/data/full_mesh.txt").assert().success();
}

#[test]
fn full_mesh_all_nodes_present() {
    let stdout = run_file_stdout("tests/data/full_mesh.txt");
    for node in &["A", "B", "C", "D"] {
        assert!(stdout.contains(node), "missing node: {node}");
    }
}

#[test]
fn full_mesh_boxes_clean() {
    let stdout = run_file_stdout("tests/data/full_mesh.txt");
    let node_names = ["A", "B", "C", "D"];
    for line in stdout.lines() {
        let is_node_line = node_names.iter().any(|n| line.contains(n));
        if is_node_line {
            let interior = interior_between_borders(line);
            assert!(
                !interior.contains(&'\u{25BC}'),
                "arrow inside box on node line: {line:?}"
            );
        }
    }
}

#[test]
fn complex_web_succeeds() {
    cmd().arg("tests/data/complex_web.txt").assert().success();
}

#[test]
fn complex_web_all_nodes_present() {
    let stdout = run_file_stdout("tests/data/complex_web.txt");
    for node in &["Entry", "Middle1", "Middle2", "Middle3", "Exit"] {
        assert!(stdout.contains(node), "missing node: {node}");
    }
}

#[test]
fn complex_web_boxes_clean() {
    let stdout = run_file_stdout("tests/data/complex_web.txt");
    let node_names = ["Entry", "Middle1", "Middle2", "Middle3", "Exit"];
    for line in stdout.lines() {
        let is_node_line = node_names.iter().any(|n| line.contains(n));
        if is_node_line {
            let interior = interior_between_borders(line);
            assert!(
                !interior.contains(&'\u{25BC}'),
                "arrow inside box on node line: {line:?}"
            );
        }
    }
}

// --- Edge label tests ---

#[test]
fn labeled_edge_succeeds() {
    cmd().arg("tests/data/labeled_edge.txt").assert().success();
}

#[test]
fn labeled_edge_output_contains_label() {
    let stdout = run_file_stdout("tests/data/labeled_edge.txt");
    assert!(stdout.contains("calls"), "missing label: {stdout}");
}

#[test]
fn labeled_edge_sequence_succeeds() {
    cmd()
        .args(["--sequence", "tests/data/labeled_cycle.txt"])
        .assert()
        .success();
}

#[test]
fn labeled_edge_sequence_contains_label() {
    let output = cmd()
        .args(["--sequence", "tests/data/labeled_cycle.txt"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let stdout = String::from_utf8(output).unwrap();
    assert!(stdout.contains("request"), "missing label: {stdout}");
}
