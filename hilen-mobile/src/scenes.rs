//! The scene life cycle of UIKit. iOS 27 ends an app built with its SDK at
//! the start when its `Info.plist` has no scene manifest.
//!
//! With a manifest iOS shows only windows that are in a scene. winit puts
//! them there since `SCENES_SINCE`, an app with an older one would show a
//! blank screen. So the winit in the `Cargo.lock` of the app decides.

use std::{
    env::current_dir,
    fs::{read_to_string, write},
    path::Path,
};

use anyhow::{Context, Result};
use plist::{Dictionary, Value as Plist};
use serde::Deserialize;

use crate::ios_options::{parse, print};

const MANIFEST: &str = "UIApplicationSceneManifest";
const WINIT: &str = "hilen-winit";
const SCENES_SINCE: [u32; 3] = [0, 30, 21];

/// The class in `system/ios_delegate.rs` of hilen that takes the links.
const DELEGATE: &str = "HilenSceneDelegate";

#[derive(Deserialize)]
struct Lock {
    #[serde(default)]
    package: Vec<Package>,
}

#[derive(Deserialize)]
struct Package {
    name:    String,
    version: String,
}

/// Writes the manifest into the generated app folder, `mobile/iOS/<name>`.
pub fn apply(app_dir: &Path) -> Result<()> {
    let root = current_dir()?;
    let lock = root.ancestors().map(|dir| dir.join("Cargo.lock")).find(|file| file.exists());
    if let Some(lock) = lock {
        let text = read_to_string(&lock)?;
        if !winit_has_scenes(&text).with_context(|| lock.display().to_string())? {
            println!(
                "The hilen of this app has no scenes. Built with Xcode 27 it does not start, update hilen."
            );
            return Ok(());
        }
    }
    let path = app_dir.join("Info.plist");
    let text = read_to_string(&path).with_context(|| format!("{} not found", path.display()))?;
    write(
        &path,
        info_plist(&text).with_context(|| path.display().to_string())?,
    )?;
    Ok(())
}

fn winit_has_scenes(lock: &str) -> Result<bool> {
    let lock: Lock = toml::from_str(lock)?;
    for package in lock.package.iter().filter(|package| package.name == WINIT) {
        let version: Vec<u32> = package
            .version
            .split('.')
            .map(str::parse)
            .collect::<Result<_, _>>()
            .with_context(|| format!("{WINIT} {}", package.version))?;
        if version.as_slice() < SCENES_SINCE.as_slice() {
            return Ok(false);
        }
    }
    Ok(true)
}

fn info_plist(text: &str) -> Result<String> {
    let mut dict = parse(text)?;
    dict.insert(MANIFEST.to_string(), Plist::Dictionary(manifest()));
    print(dict)
}

fn manifest() -> Dictionary {
    let mut scene = dictionary("UISceneDelegateClassName", Plist::from(DELEGATE));
    scene.insert("UISceneConfigurationName".to_string(), Plist::from("Default"));
    let scenes = Plist::Array(vec![Plist::Dictionary(scene)]);
    let roles = dictionary("UIWindowSceneSessionRoleApplication", scenes);
    let mut manifest = dictionary("UIApplicationSupportsMultipleScenes", Plist::from(false));
    manifest.insert("UISceneConfigurations".to_string(), Plist::Dictionary(roles));
    manifest
}

fn dictionary(key: &str, value: Plist) -> Dictionary {
    let mut dict = Dictionary::new();
    dict.insert(key.to_string(), value);
    dict
}

#[cfg(test)]
mod test {
    use anyhow::Result;

    use super::{MANIFEST, info_plist, winit_has_scenes};
    use crate::ios_options::parse;

    const INFO: &str =
        include_str!("../../mobile-template/iOS/HILEN_MOBILE_PROJECT_NAME_CAMEL_CASE/Info.plist");

    fn lock(version: &str) -> String {
        format!(
            "version = 4\n\n[[package]]\nname = \"hilen\"\nversion = \"0.9.1\"\n\n[[package]]\nname = \
             \"hilen-winit\"\nversion = \"{version}\"\n"
        )
    }

    // An app with an older winit shows a blank screen with a manifest.
    #[test]
    fn only_a_winit_with_scenes_gets_the_manifest() -> Result<()> {
        for (version, scenes) in [
            ("0.30.9", false),
            ("0.30.20", false),
            ("0.30.21", true),
            ("0.31.0", true),
            ("1.0.0", true),
        ] {
            assert_eq!(winit_has_scenes(&lock(version))?, scenes, "{version}");
        }
        assert!(winit_has_scenes("version = 4\n")?);
        assert!(winit_has_scenes(&lock("new")).is_err());
        Ok(())
    }

    #[test]
    fn the_manifest_names_the_delegate_and_changes_nothing_else() -> Result<()> {
        let mut info = parse(&info_plist(INFO)?)?;
        let manifest = info.remove(MANIFEST).expect("no manifest").into_dictionary().unwrap();
        assert_eq!(info, parse(INFO)?);

        assert_eq!(
            manifest
                .get("UIApplicationSupportsMultipleScenes")
                .and_then(|value| value.as_boolean()),
            Some(false)
        );
        let class = manifest
            .get("UISceneConfigurations")
            .and_then(|value| value.as_dictionary()?.get("UIWindowSceneSessionRoleApplication"))
            .and_then(|value| value.as_array()?.first()?.as_dictionary()?.get("UISceneDelegateClassName"))
            .and_then(|value| value.as_string());
        assert_eq!(class, Some("HilenSceneDelegate"));
        Ok(())
    }
}
