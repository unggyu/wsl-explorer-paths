fn forbidden_character(c: char) -> bool {
    c.is_control() || matches!(c, '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|')
}

pub fn valid_distribution(name: &str) -> bool {
    !name.is_empty()
        && name.trim() == name
        && !matches!(name, "." | "..")
        && !name.contains(|c| forbidden_character(c) || c == '/')
}

pub fn to_windows_path(address: &str, distribution: &str) -> Option<String> {
    let path = address.strip_prefix('/')?;
    if path.starts_with('/') || path.contains(forbidden_character) {
        return None;
    }

    if let Some(mount) = path.strip_prefix("mnt/") {
        let (drive, tail) = mount.split_once('/').unwrap_or((mount, ""));
        if let [letter] = drive.as_bytes()
            && letter.is_ascii_lowercase()
        {
            return Some(format!(
                "{}:\\{}",
                letter.to_ascii_uppercase() as char,
                tail.replace('/', "\\")
            ));
        }
    }

    Some(format!(
        r"\\wsl.localhost\{distribution}\{}",
        path.replace('/', "\\")
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn translates_linux_paths_inside_the_selected_distribution() {
        assert_eq!(
            to_windows_path("/home/user/한 글.png", "Debian Work").as_deref(),
            Some(r"\\wsl.localhost\Debian Work\home\user\한 글.png")
        );
        assert_eq!(
            to_windows_path("/", "Ubuntu").as_deref(),
            Some(r"\\wsl.localhost\Ubuntu\")
        );
    }

    #[test]
    fn translates_standard_windows_drive_mounts() {
        assert_eq!(
            to_windows_path("/mnt/d/work/data.txt", "Ubuntu").as_deref(),
            Some(r"D:\work\data.txt")
        );
        assert_eq!(
            to_windows_path("/mnt/c/", "Ubuntu").as_deref(),
            Some(r"C:\")
        );
        assert_eq!(
            to_windows_path("/mnt/data/file", "Ubuntu").as_deref(),
            Some(r"\\wsl.localhost\Ubuntu\mnt\data\file")
        );
    }

    #[test]
    fn leaves_other_address_syntax_alone() {
        for address in [
            "",
            "relative/path",
            "~/file",
            r"C:\Windows",
            "C:/Windows",
            r"\\server\share",
            "//server/share",
            "https://example.com",
            "/home/incompatible:name",
            "/home/a\nb",
        ] {
            assert_eq!(to_windows_path(address, "Ubuntu"), None, "{address}");
        }
    }

    #[test]
    fn accepts_only_single_unc_share_names_for_distributions() {
        for name in ["Ubuntu-24.04", "Debian Work", "테스트"] {
            assert!(valid_distribution(name), "{name}");
        }
        for name in ["", " ", "..", r"Ubuntu\tmp", "Ubuntu/tmp", "bad\"name"] {
            assert!(!valid_distribution(name), "{name}");
        }
    }
}
