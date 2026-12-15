use std::collections::HashSet;

const MAX_HEADLINES: usize = 20;
const MAX_FEED_BYTES: usize = 1_048_576;

/// Reads the small RSS 2.0 subset needed for the NHK news feed.
///
/// This deliberately does not support DTDs, external entities, or arbitrary XML
/// extensions. The feed is public, bounded, and only item titles are displayed.
pub fn parse_nhk_rss(input: &str) -> Result<Vec<String>, String> {
    if input.len() > MAX_FEED_BYTES {
        return Err("NHK RSS response exceeded the 1 MiB limit".to_owned());
    }

    let rss_documents = element_contents(input, "rss")?;
    if rss_documents.len() != 1 {
        return Err("NHK news response must contain one RSS 2.0 document".to_owned());
    }
    let channels = element_contents(rss_documents[0], "channel")?;
    if channels.len() != 1 {
        return Err("NHK RSS document must contain one channel".to_owned());
    }

    let items = element_contents(channels[0], "item")?;
    let mut headlines = Vec::with_capacity(MAX_HEADLINES);
    let mut seen = HashSet::new();
    for item in items {
        let titles = element_contents(item, "title")?;
        let Some(title) = titles.first() else {
            continue;
        };
        let headline = normalize_headline(&xml_text(title)?);
        if headline.is_empty() || !seen.insert(headline.clone()) {
            continue;
        }
        headlines.push(headline);
        if headlines.len() == MAX_HEADLINES {
            break;
        }
    }

    if headlines.is_empty() {
        return Err("NHK RSS response contained no usable headlines".to_owned());
    }
    Ok(headlines)
}

fn element_contents<'a>(input: &'a str, wanted: &str) -> Result<Vec<&'a str>, String> {
    let mut contents = Vec::new();
    let mut cursor = 0;
    let mut depth = 0usize;
    let mut content_start = None;

    while let Some(tag) = next_tag(input, &mut cursor)? {
        if tag.name != wanted {
            continue;
        }

        if tag.closing {
            if depth == 0 {
                return Err(format!("unexpected closing XML tag </{wanted}>"));
            }
            depth -= 1;
            if depth == 0 {
                let start = content_start
                    .take()
                    .ok_or_else(|| format!("missing content for XML tag <{wanted}>"))?;
                contents.push(&input[start..tag.start]);
            }
        } else if tag.self_closing {
            if depth == 0 {
                contents.push("");
            }
        } else {
            if depth == 0 {
                content_start = Some(tag.end);
            }
            depth += 1;
        }
    }

    if depth != 0 {
        return Err(format!("XML tag <{wanted}> was not closed"));
    }
    Ok(contents)
}

struct XmlTag<'a> {
    start: usize,
    end: usize,
    name: &'a str,
    closing: bool,
    self_closing: bool,
}

fn next_tag<'a>(input: &'a str, cursor: &mut usize) -> Result<Option<XmlTag<'a>>, String> {
    loop {
        let Some(relative_start) = input[*cursor..].find('<') else {
            return Ok(None);
        };
        let start = *cursor + relative_start;

        if input[start..].starts_with("<!--") {
            *cursor = after_marker(input, start + 4, "-->", "XML comment")?;
            continue;
        }
        if input[start..].starts_with("<![CDATA[") {
            *cursor = after_marker(input, start + 9, "]]>", "CDATA section")?;
            continue;
        }
        if input[start..].starts_with("<?") {
            *cursor = after_marker(input, start + 2, "?>", "XML processing instruction")?;
            continue;
        }
        if input[start..].starts_with("<!") {
            return Err("XML declarations and DTDs are not supported in NHK RSS".to_owned());
        }

        let bytes = input.as_bytes();
        let mut name_start = start + 1;
        let closing = bytes.get(name_start) == Some(&b'/');
        if closing {
            name_start += 1;
        }
        let mut name_end = name_start;
        while bytes
            .get(name_end)
            .is_some_and(|byte| !byte.is_ascii_whitespace() && !matches!(byte, b'/' | b'>'))
        {
            name_end += 1;
        }
        if name_end == name_start {
            return Err("XML tag name is empty".to_owned());
        }
        let name = &input[name_start..name_end];

        let mut tag_end = name_end;
        let mut quote = None;
        while let Some(byte) = bytes.get(tag_end).copied() {
            match (quote, byte) {
                (Some(expected), actual) if expected == actual => quote = None,
                (None, b'\'' | b'"') => quote = Some(byte),
                (None, b'>') => break,
                _ => {}
            }
            tag_end += 1;
        }
        if bytes.get(tag_end) != Some(&b'>') {
            return Err(format!("XML tag <{name}> is not closed"));
        }

        let self_closing = !closing && input[name_end..tag_end].trim_end().ends_with('/');
        *cursor = tag_end + 1;
        return Ok(Some(XmlTag {
            start,
            end: tag_end + 1,
            name,
            closing,
            self_closing,
        }));
    }
}

fn after_marker(
    input: &str,
    search_start: usize,
    marker: &str,
    label: &str,
) -> Result<usize, String> {
    input[search_start..]
        .find(marker)
        .map(|relative_end| search_start + relative_end + marker.len())
        .ok_or_else(|| format!("{label} was not closed"))
}

fn xml_text(input: &str) -> Result<String, String> {
    let mut output = String::new();
    let mut cursor = 0;
    while cursor < input.len() {
        if input[cursor..].starts_with("<![CDATA[") {
            let content_start = cursor + 9;
            let end = input[content_start..]
                .find("]]>")
                .map(|relative_end| content_start + relative_end)
                .ok_or_else(|| "RSS title contains an unclosed CDATA section".to_owned())?;
            output.push_str(&input[content_start..end]);
            cursor = end + 3;
            continue;
        }
        if input[cursor..].starts_with("<!--") {
            cursor = after_marker(input, cursor + 4, "-->", "RSS title comment")?;
            continue;
        }

        let end = input[cursor..]
            .find('<')
            .map(|relative_end| cursor + relative_end)
            .unwrap_or(input.len());
        output.push_str(&decode_xml_entities(&input[cursor..end])?);
        cursor = end;
        if cursor < input.len()
            && !input[cursor..].starts_with("<![")
            && !input[cursor..].starts_with("<!--")
        {
            return Err("RSS title contains unsupported XML markup".to_owned());
        }
    }
    Ok(output)
}

fn decode_xml_entities(input: &str) -> Result<String, String> {
    let mut output = String::with_capacity(input.len());
    let mut cursor = 0;
    while let Some(relative_start) = input[cursor..].find('&') {
        let start = cursor + relative_start;
        output.push_str(&input[cursor..start]);
        let entity_start = start + 1;
        let relative_end = input[entity_start..]
            .find(';')
            .ok_or_else(|| "RSS title contains an unterminated XML entity".to_owned())?;
        let end = entity_start + relative_end;
        let entity = &input[entity_start..end];
        let character = match entity {
            "amp" => '&',
            "lt" => '<',
            "gt" => '>',
            "quot" => '"',
            "apos" => '\'',
            value if value.starts_with("#x") || value.starts_with("#X") => {
                let code = u32::from_str_radix(&value[2..], 16)
                    .map_err(|_| "RSS title contains an invalid hexadecimal entity")?;
                xml_character(code)?
            }
            value if value.starts_with('#') => {
                let code = value[1..]
                    .parse::<u32>()
                    .map_err(|_| "RSS title contains an invalid decimal entity")?;
                xml_character(code)?
            }
            _ => {
                return Err(format!(
                    "RSS title contains unsupported XML entity '&{entity};'"
                ))
            }
        };
        output.push(character);
        cursor = end + 1;
    }
    output.push_str(&input[cursor..]);
    Ok(output)
}

fn xml_character(code: u32) -> Result<char, String> {
    let allowed = matches!(code, 0x9 | 0xa | 0xd)
        || (0x20..=0xd7ff).contains(&code)
        || (0xe000..=0xfffd).contains(&code)
        || (0x10000..=0x10ffff).contains(&code);
    if !allowed {
        return Err("RSS title contains an invalid XML character".to_owned());
    }
    char::from_u32(code).ok_or_else(|| "RSS title contains an invalid Unicode scalar".to_owned())
}

fn normalize_headline(value: &str) -> String {
    value
        .chars()
        .map(|character| {
            if character.is_control() {
                ' '
            } else {
                character
            }
        })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(220)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::parse_nhk_rss;

    const NHK_FIXTURE: &str = include_str!("../../tests/fixtures/nhk-news-rss.xml");

    #[test]
    fn parses_and_normalizes_nhk_rss_headlines() {
        let headlines = parse_nhk_rss(NHK_FIXTURE).unwrap();
        assert!(headlines.len() >= 3);
        assert_eq!(headlines[0], "国内ニュース & 天気の最新情報");
        assert_eq!(headlines[1], "東京の交通・防災情報");
        assert_eq!(headlines[2], "経済ニュース・企業動向");
    }

    #[test]
    fn rejects_non_rss_and_feeds_without_usable_headlines() {
        assert!(parse_nhk_rss("<html><body>メンテナンス中</body></html>").is_err());
        assert!(parse_nhk_rss(
            "<rss><channel><item><description>本文</description></item></channel></rss>"
        )
        .is_err());
    }

    #[test]
    fn rejects_external_entity_declarations_and_unknown_entities() {
        assert!(parse_nhk_rss("<!DOCTYPE rss [<!ENTITY title 'unsafe'>]><rss><channel><item><title>&title;</title></item></channel></rss>").is_err());
        assert!(parse_nhk_rss(
            "<rss><channel><item><title>&unknown;</title></item></channel></rss>"
        )
        .is_err());
    }
}
