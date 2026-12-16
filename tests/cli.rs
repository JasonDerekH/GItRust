use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{SystemTime, UNIX_EPOCH};

struct TestRepository {
    root: PathBuf,
    extra_directories: Vec<PathBuf>,
}

impl TestRepository {
    fn new() -> Self {
        let suffix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock should be after the Unix epoch")
            .as_nanos();
        let root =
            std::env::temp_dir().join(format!("rustgit-test-{}-{suffix}", std::process::id()));
        fs::create_dir(&root).expect("test repository directory should be created");

        Self {
            root,
            extra_directories: Vec::new(),
        }
    }

    fn run(&self, arguments: &[&str]) -> Output {
        self.run_in(&self.root, arguments)
    }

    fn run_in(&self, directory: &Path, arguments: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_rustgit"))
            .args(arguments)
            .current_dir(directory)
            .output()
            .expect("rustgit should start")
    }

    fn expect_success(&self, arguments: &[&str]) -> String {
        let output = self.run(arguments);
        assert_success(arguments, &output);
        stdout(&output)
    }

    fn expect_failure(&self, arguments: &[&str]) -> String {
        let output = self.run(arguments);
        assert!(
            !output.status.success(),
            "expected command to fail: {arguments:?}"
        );
        stderr(&output)
    }

    fn track_directory(&mut self, path: PathBuf) -> PathBuf {
        self.extra_directories.push(path.clone());
        path
    }
}

impl Drop for TestRepository {
    fn drop(&mut self) {
        // Tests own these paths, so cleanup is safe even when a test panics.
        for directory in self.extra_directories.iter().rev() {
            let _ = fs::remove_dir_all(directory);
        }
        let _ = fs::remove_dir_all(&self.root);
    }
}

#[test]
fn cli_can_create_and_read_a_commit() {
    let repository = TestRepository::new();
    let file = repository.root.join("hello.txt");

    assert_success(&["init"], &repository.run(&["init"]));
    fs::write(&file, "hello from an integration test\n").unwrap();

    let blob_id = repository.expect_success(&["hash-object", "hello.txt"]);
    assert_eq!(blob_id.len(), 40);

    repository.expect_success(&["add", "hello.txt"]);
    let tree_id = repository.expect_success(&["write-tree"]);
    let tree_listing = repository.expect_success(&["ls-tree", &tree_id]);
    assert!(tree_listing.contains("hello.txt"));

    let commit_id = repository.expect_success(&["commit", "-m", "Initial integration test"]);
    assert_eq!(commit_id.len(), 40);

    let log = repository.expect_success(&["log"]);
    assert!(log.contains(&commit_id));
    assert!(log.contains("Initial integration test"));

    let stored_blob = repository.expect_success(&["cat-file", &blob_id]);
    assert_eq!(stored_blob, "hello from an integration test");
}

#[test]
fn checkout_refuses_to_overwrite_modified_files() {
    let repository = TestRepository::new();

    assert_success(&["init"], &repository.run(&["init"]));
    fs::write(repository.root.join("file.txt"), "original").unwrap();
    repository.expect_success(&["add", "file.txt"]);
    let commit_id = repository.expect_success(&["commit", "-m", "Safe checkout test"]);

    fs::write(repository.root.join("file.txt"), "modified").unwrap();
    let error = repository.expect_failure(&["checkout", &commit_id]);
    assert!(error.contains("modified tracked file"));
}

#[test]
fn linked_worktree_has_separate_metadata_and_shared_history() {
    let mut repository = TestRepository::new();
    assert_success(&["init"], &repository.run(&["init"]));
    fs::write(repository.root.join("file.txt"), "shared history").unwrap();
    repository.expect_success(&["add", "."]);
    let commit_id = repository.expect_success(&["commit", "-m", "Linked worktree test"]);
    repository.expect_success(&["branch", "feature"]);

    let linked_path = repository
        .root
        .parent()
        .unwrap()
        .join(format!("rustgit-linked-test-{}", std::process::id()));
    let linked_path = repository.track_directory(linked_path);
    let linked_path_argument = linked_path.to_string_lossy().into_owned();
    repository.expect_success(&["worktree", "add", &linked_path_argument, "feature"]);

    let marker = fs::read_to_string(linked_path.join(".rustgit")).unwrap();
    assert!(marker.starts_with("gitdir: "));
    assert_eq!(
        fs::read_to_string(linked_path.join("file.txt")).unwrap(),
        "shared history"
    );

    let linked_output = repository.run_in(&linked_path, &["log"]);
    assert_success(&["log"], &linked_output);
    assert!(stdout(&linked_output).contains(&commit_id));

    let conflict =
        repository.expect_failure(&["worktree", "add", &linked_path_argument, "feature"]);
    assert!(conflict.contains("already checked out"));
}

fn assert_success(arguments: &[&str], output: &Output) {
    assert!(
        output.status.success(),
        "command failed: {arguments:?}\nstdout: {}\nstderr: {}",
        stdout(output),
        stderr(output)
    );
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).trim().to_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).trim().to_owned()
}
