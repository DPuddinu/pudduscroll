use std::io::{Cursor, Write};

use super::archive::{binary_rank, extract_binary};
use super::release::{Step, Version, asset_name, plan, release_notes, tag_ok};
use super::{Offer, download_url};

fn release_json() -> &'static str {
    r#"{
            "tag_name": "v0.3.0",
            "draft": false,
            "body": "Intro\n\n## Downloads\n\ntable\n\n## New\n\n- Faster boot\n- Lazy decode\n",
            "assets": [
                {"name": "pudduscroll-windows-x86_64.zip", "browser_download_url": "https://example.invalid/win"},
                {"name": "pudduscroll-linux-x86_64.tar.gz", "browser_download_url": "https://example.invalid/linux"},
                {"name": "pudduscroll-macos-aarch64.zip", "browser_download_url": "https://example.invalid/arm"},
                {"name": "pudduscroll-macos-x86_64.zip", "browser_download_url": "https://example.invalid/intel"}
            ]
        }"#
}

#[test]
fn newer_release_picks_the_asset_for_this_system() {
    let body = release_json();
    assert_eq!(
        asset_name("windows", "x86_64"),
        Some("pudduscroll-windows-x86_64.zip")
    );
    assert_eq!(
        asset_name("linux", "x86_64"),
        Some("pudduscroll-linux-x86_64.tar.gz")
    );
    assert_eq!(
        asset_name("macos", "aarch64"),
        Some("pudduscroll-macos-aarch64.zip")
    );
    assert_eq!(
        asset_name("macos", "x86_64"),
        Some("pudduscroll-macos-x86_64.zip")
    );
    assert_eq!(asset_name("windows", "aarch64"), None);
    let Step::Offer(offer) = plan(body, "0.2.0", "linux", "x86_64", None) else {
        panic!("expected an offer");
    };
    assert_eq!(
        offer,
        Offer {
            version: "0.3.0".to_string(),
            notes: "• Faster boot\n\n• Lazy decode".to_string(),
            tag: "v0.3.0".to_string(),
            asset: "pudduscroll-linux-x86_64.tar.gz".to_string(),
        }
    );
    assert_eq!(
        download_url(&offer.tag, &offer.asset),
        "https://github.com/DPuddinu/pudduscroll/releases/download/v0.3.0/pudduscroll-linux-x86_64.tar.gz"
    );
    assert_eq!(
        plan(body, "0.3.0", "windows", "x86_64", None),
        Step::UpToDate
    );
    assert_eq!(
        plan(body, "v0.4.0", "windows", "x86_64", None),
        Step::UpToDate
    );
    assert_eq!(plan(body, "0.2.0", "linux", "aarch64", None), Step::Quiet);
    assert!(matches!(
        plan(body, "0.2.0", "windows", "x86_64", Version::parse("0.3.0")),
        Step::Tell(_)
    ));
    assert_eq!(plan("{", "0.2.0", "windows", "x86_64", None), Step::Quiet);
    assert!(!tag_ok("v0.3.0/extra"));
    assert!(Version::parse("v0.2.0").unwrap() < Version::parse("0.2.1").unwrap());
    assert!(Version::parse("0.2.9").unwrap() < Version::parse("0.10.0").unwrap());
    assert_eq!(release_notes("plain notes"), "• plain notes".to_string());
    assert_eq!(
        release_notes("Intro\n\n## New\n\n- One\n- Two\n"),
        "• One\n\n• Two".to_string()
    );
    assert_eq!(release_notes(""), String::new());
}

#[test]
fn missing_asset_is_reported() {
    let body = r#"{"tag_name":"v0.3.0","assets":[{"name":"notes.txt"}]}"#;
    assert_eq!(
        plan(body, "0.2.0", "windows", "x86_64", None),
        Step::Tell("The latest release has no build for this system".to_string())
    );
}

#[test]
fn archive_yields_the_app_binary() {
    let zip = zip_bytes(&[
        ("PudduScroll.app/Contents/Info.plist", b"plist"),
        ("../pudduscroll.exe", b"slip"),
        ("PudduScroll.app/Contents/MacOS/pudduscroll", b"macos-app"),
        ("pudduscroll.exe.bak", b"nope"),
    ]);
    assert_eq!(
        extract_binary("pudduscroll-macos-aarch64.zip", &zip).unwrap(),
        b"macos-app"
    );
    let both = zip_bytes(&[
        ("PudduScroll.app/Contents/MacOS/pudduscroll", b"nested"),
        ("pudduscroll.exe", b"root"),
    ]);
    assert_eq!(
        extract_binary("pudduscroll-windows-x86_64.zip", &both).unwrap(),
        b"root"
    );
    let packed = tar_gz(&[("pudduscroll", b"linux-app")]);
    assert_eq!(
        extract_binary("pudduscroll-linux-x86_64.tar.gz", &packed).unwrap(),
        b"linux-app"
    );
    let slipped = zip_bytes(&[("../pudduscroll.exe", b"slip")]);
    extract_binary("pudduscroll-windows-x86_64.zip", &slipped).unwrap_err();
    assert_eq!(binary_rank(r"foo\..\pudduscroll.exe"), None);
}

fn zip_bytes(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default();
    for (name, bytes) in files {
        writer.start_file(name, options).unwrap();
        writer.write_all(bytes).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

fn tar_gz(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut builder = tar::Builder::new(Vec::new());
    for (name, bytes) in files {
        let mut header = tar::Header::new_gnu();
        header.set_size(bytes.len() as u64);
        header.set_mode(0o755);
        header.set_cksum();
        builder.append_data(&mut header, name, *bytes).unwrap();
    }
    let raw = builder.into_inner().unwrap();
    let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    encoder.write_all(&raw).unwrap();
    encoder.finish().unwrap()
}
