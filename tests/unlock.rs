use keepraw_pdf_unlocker::{default_output_path, unlock_pdf, UnlockError};
use qpdf::{EncryptionParams, EncryptionParamsR6, PrintPermission, QPdf};
use std::fs;
use std::path::{Path, PathBuf};

fn test_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "keepraw-pdf-unlocker-test-{}-{name}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn encrypt_fixture(user_password: &str, owner_password: &str, output: &Path) {
    let pdf = QPdf::read("tests/fixtures/plain.pdf").unwrap();
    let mut writer = pdf.writer();
    writer.encryption_params(EncryptionParams::R6(EncryptionParamsR6 {
        user_password: user_password.to_string(),
        owner_password: owner_password.to_string(),
        allow_accessibility: false,
        allow_extract: false,
        allow_assemble: false,
        allow_annotate_and_form: false,
        allow_form_filling: false,
        allow_modify_other: false,
        allow_print: PrintPermission::None,
        encrypt_metadata: true,
    }));
    writer.write(output).unwrap();
}

#[test]
fn removes_owner_restrictions_without_owner_password_when_open_password_is_empty() {
    let dir = test_dir("owner-only");
    let input = dir.join("owner-only.pdf");
    let output = dir.join("out.pdf");
    encrypt_fixture("", "secret-owner-password", &input);

    unlock_pdf(&input, &output, None, false).unwrap();

    let unlocked = QPdf::read(&output).unwrap();
    assert!(!unlocked.is_encrypted());
    assert_eq!(unlocked.get_num_pages().unwrap(), 1);
}

#[test]
fn rejects_missing_open_password_without_enumerating() {
    let dir = test_dir("missing-password");
    let input = dir.join("user-password.pdf");
    let output = dir.join("out.pdf");
    encrypt_fixture("open-password", "owner-password", &input);

    let err = unlock_pdf(&input, &output, None, false).unwrap_err();

    assert!(matches!(err, UnlockError::InvalidPassword));
    assert!(!output.exists());
}

#[test]
fn unlocks_user_password_pdf_with_supplied_password() {
    let dir = test_dir("with-password");
    let input = dir.join("user-password.pdf");
    let output = dir.join("out.pdf");
    encrypt_fixture("open-password", "owner-password", &input);

    unlock_pdf(&input, &output, Some("open-password"), false).unwrap();

    let unlocked = QPdf::read(&output).unwrap();
    assert!(!unlocked.is_encrypted());
}

#[test]
fn ignores_unneeded_password_for_owner_only_pdf() {
    let dir = test_dir("unneeded-password");
    let input = dir.join("owner-only.pdf");
    let output = dir.join("out.pdf");
    encrypt_fixture("", "owner-password", &input);

    unlock_pdf(&input, &output, Some("password-of-another-file"), false).unwrap();

    assert!(!QPdf::read(&output).unwrap().is_encrypted());
}

#[test]
fn rejects_wrong_open_password() {
    let dir = test_dir("wrong-password");
    let input = dir.join("user-password.pdf");
    let output = dir.join("out.pdf");
    encrypt_fixture("open-password", "owner-password", &input);

    let err = unlock_pdf(&input, &output, Some("wrong"), false).unwrap_err();

    assert!(matches!(err, UnlockError::InvalidPassword));
    assert!(!output.exists());
}

#[test]
fn rejects_unencrypted_pdf() {
    let output = test_dir("plain").join("out.pdf");
    let err = unlock_pdf("tests/fixtures/plain.pdf", &output, None, false).unwrap_err();

    assert!(matches!(err, UnlockError::NotEncrypted));
    assert!(!output.exists());
}

#[test]
fn refuses_to_overwrite_existing_output() {
    let dir = test_dir("overwrite");
    let input = dir.join("owner-only.pdf");
    let output = dir.join("out.pdf");
    encrypt_fixture("", "owner-password", &input);
    fs::write(&output, b"keep").unwrap();

    let err = unlock_pdf(&input, &output, None, false).unwrap_err();

    assert!(matches!(err, UnlockError::OutputExists(_)));
    assert_eq!(fs::read(&output).unwrap(), b"keep");
}

#[test]
fn overwrites_existing_output_when_allowed() {
    let dir = test_dir("force");
    let input = dir.join("owner-only.pdf");
    let output = dir.join("out.pdf");
    encrypt_fixture("", "owner-password", &input);
    fs::write(&output, b"old").unwrap();

    unlock_pdf(&input, &output, None, true).unwrap();

    assert!(!QPdf::read(&output).unwrap().is_encrypted());
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 2);
}

#[test]
fn default_output_uses_unlocked_suffix() {
    let input = Path::new("pdfs/example.pdf");

    assert_eq!(
        default_output_path(input, None),
        Path::new("pdfs/example.unlocked.pdf")
    );
    assert_eq!(
        default_output_path(input, Some(Path::new("out"))),
        Path::new("out/example.unlocked.pdf")
    );
}
