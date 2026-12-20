use std::error::Error;
use std::io::Write;
use std::process::{Command, Stdio};

type AppResult<T> = Result<T, Box<dyn Error>>;

pub(super) fn curl_get(url: &str, max_bytes: usize) -> AppResult<String> {
    let config = format!(
        "url = \"{}\"\nsilent\nshow-error\nfail\nmax-time = 30\nmax-filesize = {max_bytes}\n",
        curl_config_escape(url)
    );
    let mut child = Command::new("curl.exe")
        .args(["--config", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "could not start curl.exe for the data request")?;
    let mut stdin = child.stdin.take().ok_or("curl.exe stdin was unavailable")?;
    stdin.write_all(config.as_bytes())?;
    drop(stdin);

    let output = child.wait_with_output()?;
    if !output.status.success() {
        return Err(format!(
            "HTTPS data request failed (curl exit code {})",
            output.status.code().unwrap_or(1)
        )
        .into());
    }
    if output.stdout.len() > max_bytes {
        return Err(format!("HTTPS response exceeded the {max_bytes}-byte limit").into());
    }
    String::from_utf8(output.stdout).map_err(|_| "HTTPS response was not UTF-8".into())
}

fn curl_config_escape(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len());
    for character in value.chars() {
        match character {
            '\\' => escaped.push_str("\\\\"),
            '"' => escaped.push_str("\\\""),
            '\r' | '\n' => {}
            character => escaped.push(character),
        }
    }
    escaped
}

pub(super) fn url_encode(value: &str) -> String {
    let mut encoded = String::with_capacity(value.len());
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            encoded.push(byte as char);
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }
    encoded
}

#[cfg(test)]
mod tests {
    use super::{curl_config_escape, url_encode};

    #[test]
    fn curl_config_values_cannot_break_out_of_their_quotes() {
        assert_eq!(
            curl_config_escape("https://a/\"x\"\\\r\nurl = evil"),
            "https://a/\\\"x\\\"\\\\url = evil"
        );
    }

    #[test]
    fn url_encoding_keeps_only_unreserved_characters() {
        assert_eq!(url_encode("Asia/Tokyo"), "Asia%2FTokyo");
        assert_eq!(url_encode("a-b_c.d~e,f"), "a-b_c.d~e%2Cf");
        assert_eq!(url_encode("東"), "%E6%9D%B1");
    }
}
