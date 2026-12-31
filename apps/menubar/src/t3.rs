//! Opens the T3 Code app on this Mac from a pairing link, which adds VM Bridge to it.

/// False when no app takes the link, as T3 Code is not installed. Not `Tx::open_url`, which opens web pages only, nor the
/// `open` command, whose arguments, and the link's one-time code with them, other programs can read.
#[cfg(target_os = "macos")]
pub fn open(pairing_url: &str) -> bool {
    use rune_objc::{app_kit::NSWorkspace, cf::NSString, foundation::NSURL};

    let link = NSURL::with_string(&NSString::from_str(&pair_link(pairing_url)));
    link.is_some_and(|link| NSWorkspace::shared_workspace().open_url(&link))
}

#[cfg(not(target_os = "macos"))]
pub fn open(_: &str) -> bool {
    false
}

/// The same link as the dashboard's Connect button.
#[cfg(any(target_os = "macos", test))]
fn pair_link(pairing_url: &str) -> String {
    use std::fmt::Write;

    let mut link = String::from("t3code://pair?pairingUrl=");
    for byte in pairing_url.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
            link.push(char::from(byte));
        } else {
            let _ = write!(link, "%{byte:02X}");
        }
    }
    link
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_whole_pairing_link_goes_to_t3_code_with_its_code() {
        assert_eq!(
            pair_link("https://vm.example.com/pair#token=AB+c"),
            "t3code://pair?pairingUrl=https%3A%2F%2Fvm.example.com%2Fpair%23token%3DAB%2Bc"
        );
    }
}
