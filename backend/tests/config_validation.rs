use lerees::config::load_from_str;

#[test]
fn config_rejects_unsupported_db_type() {
    let raw = r#"
db:
  enabled: true
  targets:
    - name: "main"
      type: "mysql"
      urlEnvKey: "DATABASE_URL"
      timeoutMs: 500
"#;

    let err = load_from_str(raw).unwrap_err();
    let message = err.to_string();
    assert!(message.contains("unsupported db target type"));
    assert!(message.contains("allowed: postgres, postgresql, redis"));
}
