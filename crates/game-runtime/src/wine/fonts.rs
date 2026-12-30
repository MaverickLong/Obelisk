//! A prefix's Windows fonts. Wine brings stand-ins for a handful of them and
//! leaves `C:\windows\Fonts` empty. A Unity game lists that folder itself and
//! asks for its fonts by name, Arial first: VRChat finds none there and draws
//! the text set in them as blanks. The Mac holds its own copies of Arial and
//! of most fonts Windows software names, so the prefix's folder becomes a
//! link to them, and no prefix stores a copy.
use std::{fs, io, path::Path};

/// The Mac's fonts that Windows has too: Arial, Arial Unicode, Microsoft Sans
/// Serif, Tahoma, Verdana, Times New Roman, Courier New and their like.
pub(super) const MAC: &str = "/System/Library/Fonts/Supplemental";
/// A prefix's Fonts folder.
const FOLDER: &str = "drive_c/windows/Fonts";
/// What Finder leaves in a folder its player opened.
const FINDER: &str = ".DS_Store";

/// Whether the Fonts folder of `prefix` is the link to `target`.
pub(super) fn linked(prefix: &Path, target: &Path) -> bool {
    fs::read_link(prefix.join(FOLDER)).is_ok_and(|current| current == target)
}

/// Leads the Fonts folder of `prefix` to the Mac's fonts, which its Wine sees
/// at `target`: on every launch, so a prefix older than the link gets it too.
/// Fonts are not worth a launch: a prefix that cannot get the link starts its
/// game as before.
pub(super) fn furnish(prefix: &Path, target: &Path) {
    if !Path::new(MAC).is_dir() {
        return;
    }
    if let Err(error) = link(prefix, target) {
        crate::diagnostics::log(&format!(
            "The fonts of {} were not linked: {error}",
            prefix.display()
        ));
    }
}

/// Makes the Fonts folder of `prefix` a link to `target`, and says whether it
/// is one now. Only the empty folder Wine created is replaced: a folder that
/// holds fonts, which an installer put there, stays, as does a link to
/// elsewhere, which is the player's own. A prefix without its Windows folder
/// is not one yet.
fn link(prefix: &Path, target: &Path) -> io::Result<bool> {
    let folder = prefix.join(FOLDER);
    match fs::symlink_metadata(&folder) {
        Ok(found) if found.file_type().is_symlink() => return Ok(linked(prefix, target)),
        Ok(found) if found.is_dir() => {
            let mut finder = None;
            for entry in fs::read_dir(&folder)? {
                let entry = entry?;
                if entry.file_name() != FINDER {
                    return Ok(false);
                }
                finder = Some(entry.path());
            }
            if let Some(finder) = finder {
                fs::remove_file(finder)?;
            }
            fs::remove_dir(&folder)?;
        }
        Ok(_) => return Ok(false),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            if !folder.parent().is_some_and(Path::is_dir) {
                return Ok(false);
            }
        }
        Err(error) => return Err(error),
    }
    std::os::unix::fs::symlink(target, &folder)?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A prefix whose Windows folder exists, and a folder of fonts to link.
    fn prefix() -> (tempfile::TempDir, std::path::PathBuf, std::path::PathBuf) {
        let directory = tempfile::tempdir().unwrap();
        let prefix = directory.path().join("prefix");
        let fonts = directory.path().join("fonts");
        fs::create_dir_all(prefix.join("drive_c/windows")).unwrap();
        fs::create_dir_all(&fonts).unwrap();
        fs::write(fonts.join("Arial.ttf"), "arial").unwrap();
        (directory, prefix, fonts)
    }

    #[test]
    fn the_empty_fonts_folder_of_a_prefix_becomes_the_link() {
        let (_directory, prefix, fonts) = prefix();
        let folder = prefix.join(FOLDER);
        // Wine creates the folder and puts nothing in it.
        fs::create_dir(&folder).unwrap();
        assert!(!linked(&prefix, &fonts));

        assert!(link(&prefix, &fonts).unwrap());

        assert!(linked(&prefix, &fonts));
        assert_eq!(
            fs::read_to_string(folder.join("Arial.ttf")).unwrap(),
            "arial"
        );
        // The next launch finds it there.
        assert!(link(&prefix, &fonts).unwrap());
        assert_eq!(fs::read_link(&folder).unwrap(), fonts);
    }

    #[test]
    fn a_prefix_without_its_fonts_folder_gets_the_link() {
        let (_directory, prefix, fonts) = prefix();

        assert!(link(&prefix, &fonts).unwrap());

        assert!(linked(&prefix, &fonts));
    }

    #[test]
    fn a_folder_only_finder_wrote_to_becomes_the_link() {
        let (_directory, prefix, fonts) = prefix();
        let folder = prefix.join(FOLDER);
        fs::create_dir(&folder).unwrap();
        fs::write(folder.join(FINDER), "").unwrap();

        assert!(link(&prefix, &fonts).unwrap());

        assert!(linked(&prefix, &fonts));
        // Nothing of the prefix's went into the fonts it links to.
        assert!(!fonts.join(FINDER).exists());
    }

    #[test]
    fn a_folder_that_holds_fonts_stays() {
        let (_directory, prefix, fonts) = prefix();
        let folder = prefix.join(FOLDER);
        fs::create_dir(&folder).unwrap();
        fs::write(folder.join("game.ttf"), "installed").unwrap();
        fs::write(folder.join(FINDER), "").unwrap();

        assert!(!link(&prefix, &fonts).unwrap());

        assert!(!linked(&prefix, &fonts));
        assert!(fs::symlink_metadata(&folder).unwrap().is_dir());
        assert_eq!(
            fs::read_to_string(folder.join("game.ttf")).unwrap(),
            "installed"
        );
        assert!(folder.join(FINDER).exists());
    }

    #[test]
    fn a_link_to_elsewhere_stays() {
        let (directory, prefix, fonts) = prefix();
        let own = directory.path().join("own");
        fs::create_dir(&own).unwrap();
        let folder = prefix.join(FOLDER);
        std::os::unix::fs::symlink(&own, &folder).unwrap();

        assert!(!link(&prefix, &fonts).unwrap());

        assert_eq!(fs::read_link(&folder).unwrap(), own);
    }

    #[test]
    fn a_folder_that_is_no_prefix_yet_gets_nothing() {
        let directory = tempfile::tempdir().unwrap();
        let prefix = directory.path().join("prefix");
        fs::create_dir_all(&prefix).unwrap();

        assert!(!link(&prefix, directory.path()).unwrap());

        assert!(!prefix.join("drive_c").exists());
    }
}
