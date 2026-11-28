mod common;

use csv::StringRecord;

use data_conveer::storage::{cleanup_chunks, merge_chunks, write_chunk};

fn record(fields: &[&str]) -> StringRecord {
    StringRecord::from(fields.to_vec())
}

fn headers() -> StringRecord {
    record(&["id", "value"])
}

#[test]
fn merge_writes_header_once_and_preserves_order() {
    let dir = common::temp_dir("storage_merge");

    let chunk_a = dir.join("chunk_000000.csv");
    let chunk_b = dir.join("chunk_000001.csv");
    let output = dir.join("merged.csv");

    write_chunk(
        &chunk_a,
        &headers(),
        &[record(&["1", "10"]), record(&["2", "20"])],
    )
    .unwrap();
    write_chunk(&chunk_b, &headers(), &[record(&["3", "30"])]).unwrap();

    merge_chunks(
        &[chunk_a.clone(), chunk_b.clone()],
        &headers(),
        &output,
    )
    .unwrap();

    let lines = common::read_lines(&output);
    assert_eq!(
        lines,
        vec![
            "id,value".to_string(),
            "1,10".to_string(),
            "2,20".to_string(),
            "3,30".to_string(),
        ],
        "header must appear once, rows must keep chunk order"
    );

    common::cleanup(&dir);
}

#[test]
fn merge_of_empty_chunk_list_writes_header_only() {
    let dir = common::temp_dir("storage_empty_merge");
    let output = dir.join("merged.csv");

    merge_chunks(&[], &headers(), &output).unwrap();

    assert_eq!(common::read_lines(&output), vec!["id,value".to_string()]);

    common::cleanup(&dir);
}

#[test]
fn merge_replaces_existing_output() {
    let dir = common::temp_dir("storage_replace");
    let chunk = dir.join("chunk_000000.csv");
    let output = dir.join("merged.csv");

    common::write_file(&output, "stale,content\n");

    write_chunk(&chunk, &headers(), &[record(&["1", "10"])]).unwrap();
    merge_chunks(&[chunk], &headers(), &output).unwrap();

    assert_eq!(
        common::read_lines(&output),
        vec!["id,value".to_string(), "1,10".to_string()]
    );

    common::cleanup(&dir);
}

#[test]
fn cleanup_removes_chunk_files() {
    let dir = common::temp_dir("storage_cleanup");
    let chunk = dir.join("chunk_000000.csv");

    write_chunk(&chunk, &headers(), &[record(&["1", "10"])]).unwrap();
    assert!(chunk.exists());

    cleanup_chunks(std::slice::from_ref(&chunk));
    assert!(!chunk.exists());

    // повторный вызов не должен паниковать
    cleanup_chunks(&[chunk]);

    common::cleanup(&dir);
}
