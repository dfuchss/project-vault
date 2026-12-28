//! Files that cannot be read must give an error or an empty result, but never a panic.

use lopdf::{Document, EncryptionState, EncryptionVersion, Permissions};
use vault_import::{ImportError, PdfDocument};

const FILES: [&[u8]; 4] = [
    include_bytes!("../../../fixtures/pdf/dkb-giro.pdf"),
    include_bytes!("../../../fixtures/pdf/dkb-visa.pdf"),
    include_bytes!("../../../fixtures/pdf/ing-depot.pdf"),
    include_bytes!("../../../fixtures/pdf/quirks.pdf"),
];

#[test]
fn a_file_that_is_no_pdf_is_an_error() {
    for bytes in [&b""[..], b"no PDF at all", b"%PDF-1.7\n%%EOF"] {
        assert!(PdfDocument::from_bytes(bytes).is_err());
    }
}

#[test]
fn damaged_files_do_not_panic() {
    for file in FILES {
        for part in 1..8 {
            let _ = PdfDocument::from_bytes(&file[..file.len() * part / 8]);
        }
        for seed in 0..40 {
            let mut damaged = file.to_vec();
            for position in (seed * 7..damaged.len()).step_by(damaged.len() / 20 + seed) {
                damaged[position] = damaged[position].wrapping_mul(31).wrapping_add(7);
            }
            let _ = PdfDocument::from_bytes(&damaged);
        }
    }
}

#[test]
fn a_password_is_reported() {
    let mut document = Document::load_mem(FILES[0]).unwrap();
    let version = EncryptionVersion::V2 {
        document: &document,
        owner_password: "owner",
        user_password: "user",
        key_length: 128,
        permissions: Permissions::all(),
    };
    let state = EncryptionState::try_from(version).unwrap();
    document.encrypt(&state).unwrap();
    let mut bytes = Vec::new();
    document.save_to(&mut bytes).unwrap();
    let result = PdfDocument::from_bytes(&bytes);
    assert!(matches!(result, Err(ImportError::PasswordProtected)));
}
