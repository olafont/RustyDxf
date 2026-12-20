// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 art-tech

//! Build helpers for RustyDxf.
//!
//! ```text
//! cargo xtask icons              # render assets/icon.svg into every icon file
//! cargo xtask bundle [--debug] [--universal] [--notarize]
//!                                # build dist/RustyDxf.app (macOS)
//! ```
//!
//! `--notarize` signs with a Developer ID certificate (hardened runtime),
//! has Apple notarize the app, staples the ticket and writes
//! `dist/RustyDxf-macos.zip`. It needs the certificate in the keychain
//! (`CODESIGN_IDENTITY`, default "Developer ID Application") and a notarytool
//! profile (`NOTARY_PROFILE`, default "rustytext"), or an App Store Connect
//! API key (`NOTARY_KEY_PATH`, `NOTARY_KEY_ID`, `NOTARY_ISSUER_ID`; see
//! `notary_credentials`). Make the profile once with:
//!
//! ```text
//! xcrun notarytool store-credentials <profile> --apple-id <id> --team-id <team>
//! ```

mod icon;

use anyhow::{Context, Result, bail};
use rustydxf_core::brand;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn main() -> Result<()> {
    let root = workspace_root();
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("icons") => icon::generate(&root),
        Some("bundle") => bundle(
            &root,
            args.iter().any(|a| a == "--debug"),
            args.iter().any(|a| a == "--universal"),
            args.iter().any(|a| a == "--notarize"),
        ),
        _ => {
            eprintln!("usage: cargo xtask <icons | bundle [--debug] [--universal] [--notarize]>");
            std::process::exit(2);
        }
    }
}

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask lives inside the workspace")
        .to_path_buf()
}

/// Both macOS architectures, for `--universal`.
const MAC_TARGETS: [&str; 2] = ["aarch64-apple-darwin", "x86_64-apple-darwin"];

fn bundle(root: &Path, debug: bool, universal: bool, notarize: bool) -> Result<()> {
    if !cfg!(target_os = "macos") {
        bail!("`cargo xtask bundle` builds a macOS .app and must run on macOS");
    }
    let profile = if debug { "debug" } else { "release" };
    let build = |target: Option<&str>| -> Result<()> {
        let mut cmd = Command::new(env!("CARGO"));
        cmd.current_dir(root).args(["build", "-p", "rustydxf"]);
        if !debug {
            cmd.arg("--release");
        }
        if let Some(target) = target {
            cmd.args(["--target", target]);
        }
        if !cmd.status().context("running cargo build")?.success() {
            bail!(
                "cargo build failed (for --universal, run `rustup target add {}`)",
                MAC_TARGETS.join(" ")
            );
        }
        Ok(())
    };
    if universal {
        for target in MAC_TARGETS {
            build(Some(target))?;
        }
    } else {
        build(None)?;
    }

    let icns = root.join("assets/icon.icns");
    if !icns.exists() {
        icon::generate(root)?;
    }

    let app = root
        .join("dist")
        .join(format!("{}.app", brand::PRODUCT_NAME));
    if app.exists() {
        fs::remove_dir_all(&app).context("removing old bundle")?;
    }
    let macos = app.join("Contents/MacOS");
    let resources = app.join("Contents/Resources");
    fs::create_dir_all(&macos)?;
    fs::create_dir_all(&resources)?;

    let target_dir = std::env::var_os("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| root.join("target"));
    if universal {
        // Merge the two single-architecture binaries into one.
        let mut lipo = Command::new("lipo");
        lipo.arg("-create")
            .arg("-output")
            .arg(macos.join("rustydxf"));
        for target in MAC_TARGETS {
            lipo.arg(target_dir.join(target).join(profile).join("rustydxf"));
        }
        if !lipo.status().context("running lipo")?.success() {
            bail!("lipo failed");
        }
    } else {
        fs::copy(
            target_dir.join(profile).join("rustydxf"),
            macos.join("rustydxf"),
        )
        .context("copying binary into bundle")?;
    }
    fs::copy(&icns, resources.join("icon.icns"))?;
    fs::write(app.join("Contents/Info.plist"), info_plist())?;
    fs::write(app.join("Contents/PkgInfo"), "APPL????")?;

    if notarize {
        sign_and_notarize(root, &app)?;
    } else {
        // Ad-hoc signature: required for the bundle to launch on Apple
        // silicon once its contents changed, and enough for local use.
        let signed = Command::new("codesign")
            .args(["--force", "--deep", "--sign", "-"])
            .arg(&app)
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if !signed {
            eprintln!("warning: ad-hoc codesign failed; the app may not launch on Apple silicon");
        }
    }

    println!("bundle created: {}", app.display());
    println!(
        "register as the default .dxf app with:\n  {} --register",
        macos.join("rustydxf").display()
    );
    Ok(())
}

/// Run a command and fail with `what` if it does not succeed.
fn run(cmd: &mut Command, what: &str) -> Result<()> {
    if !cmd
        .status()
        .with_context(|| format!("running {what}"))?
        .success()
    {
        bail!("{what} failed");
    }
    Ok(())
}

/// How notarytool logs in to Apple. An App Store Connect API key when
/// `NOTARY_KEY_PATH` and `NOTARY_KEY_ID` are set (with `NOTARY_ISSUER_ID`
/// for a team key; an individual key has none), as on GitHub; otherwise a
/// profile stored in the keychain, `NOTARY_PROFILE` (default "rustytext").
fn notary_credentials() -> Vec<String> {
    let var = |name| std::env::var(name).ok().filter(|v: &String| !v.is_empty());
    if let (Some(key), Some(id)) = (var("NOTARY_KEY_PATH"), var("NOTARY_KEY_ID")) {
        let mut args = vec!["--key".to_owned(), key, "--key-id".to_owned(), id];
        if let Some(issuer) = var("NOTARY_ISSUER_ID") {
            args.extend(["--issuer".to_owned(), issuer]);
        }
        return args;
    }
    let profile = var("NOTARY_PROFILE").unwrap_or_else(|| "rustytext".to_owned());
    vec!["--keychain-profile".to_owned(), profile]
}

/// Sign with the Developer ID certificate, have Apple notarize the app,
/// staple the ticket, and zip the stapled app for distribution.
fn sign_and_notarize(root: &Path, app: &Path) -> Result<()> {
    let identity = std::env::var("CODESIGN_IDENTITY")
        .unwrap_or_else(|_| "Developer ID Application".to_owned());
    let credentials = notary_credentials();
    run(
        Command::new("codesign")
            .args(["--force", "--options", "runtime", "--timestamp", "--sign"])
            .arg(&identity)
            .arg(app),
        "codesign",
    )?;
    run(
        Command::new("codesign")
            .args(["--verify", "--strict", "--verbose=2"])
            .arg(app),
        "codesign --verify",
    )?;

    // Apple checks a zip of the app; the ticket it issues is then stapled to
    // the app itself, and the stapled app is zipped again for distribution.
    let zip = root
        .join("dist")
        .join(format!("{}-macos.zip", brand::PRODUCT_NAME));
    let ditto = |zip: &Path| -> Result<()> {
        if zip.exists() {
            fs::remove_file(zip)?;
        }
        run(
            Command::new("ditto")
                .args(["-c", "-k", "--keepParent"])
                .arg(app)
                .arg(zip),
            "ditto",
        )
    };
    ditto(&zip)?;
    run(
        Command::new("xcrun")
            .args(["notarytool", "submit"])
            .arg(&zip)
            .args(&credentials)
            .arg("--wait"),
        "notarytool submit",
    )?;
    run(
        Command::new("xcrun").args(["stapler", "staple"]).arg(app),
        "stapler staple",
    )?;
    run(
        Command::new("spctl")
            .args(["--assess", "--type", "execute", "--verbose=2"])
            .arg(app),
        "spctl --assess",
    )?;
    ditto(&zip)?;
    println!("notarized: {}", zip.display());
    Ok(())
}

fn info_plist() -> String {
    let version = env!("CARGO_PKG_VERSION");
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleDevelopmentRegion</key>
    <string>en</string>
    <key>CFBundleExecutable</key>
    <string>rustydxf</string>
    <key>CFBundleIdentifier</key>
    <string>{id}</string>
    <key>CFBundleName</key>
    <string>{name}</string>
    <key>CFBundleDisplayName</key>
    <string>{name}</string>
    <key>CFBundleIconFile</key>
    <string>icon</string>
    <key>CFBundleInfoDictionaryVersion</key>
    <string>6.0</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleShortVersionString</key>
    <string>{version}</string>
    <key>CFBundleVersion</key>
    <string>{version}</string>
    <key>LSMinimumSystemVersion</key>
    <string>11.0</string>
    <key>LSApplicationCategoryType</key>
    <string>public.app-category.graphics-design</string>
    <key>NSHighResolutionCapable</key>
    <true/>
    <key>NSHumanReadableCopyright</key>
    <string>{copyright}</string>
    <key>CFBundleDocumentTypes</key>
    <array>
        <dict>
            <key>CFBundleTypeName</key>
            <string>DXF Drawing</string>
            <key>CFBundleTypeRole</key>
            <string>Viewer</string>
            <key>LSHandlerRank</key>
            <string>Owner</string>
            <key>CFBundleTypeIconFile</key>
            <string>icon</string>
            <key>CFBundleTypeExtensions</key>
            <array>
                <string>dxf</string>
            </array>
            <key>LSItemContentTypes</key>
            <array>
                <string>com.autodesk.dxf</string>
            </array>
        </dict>
    </array>
    <key>UTImportedTypeDeclarations</key>
    <array>
        <dict>
            <key>UTTypeIdentifier</key>
            <string>com.autodesk.dxf</string>
            <key>UTTypeDescription</key>
            <string>DXF Drawing</string>
            <key>UTTypeConformsTo</key>
            <array>
                <string>public.data</string>
            </array>
            <key>UTTypeTagSpecification</key>
            <dict>
                <key>public.filename-extension</key>
                <array>
                    <string>dxf</string>
                </array>
                <key>public.mime-type</key>
                <array>
                    <string>image/vnd.dxf</string>
                </array>
            </dict>
        </dict>
    </array>
</dict>
</plist>
"#,
        id = brand::APP_ID,
        name = brand::PRODUCT_NAME,
        copyright = brand::COPYRIGHT,
    )
}
