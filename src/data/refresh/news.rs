use std::collections::HashSet;

/// Top stories first, then the category feeds taken in turns, without
/// duplicates, up to `limit` headlines.
pub fn combine_headlines(top: &[String], categories: &[Vec<String>], limit: usize) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut combined = Vec::with_capacity(limit);
    let mut push = |headline: &String, combined: &mut Vec<String>| {
        if combined.len() < limit && seen.insert(headline.clone()) {
            combined.push(headline.clone());
        }
    };
    for headline in top {
        push(headline, &mut combined);
    }
    let longest = categories.iter().map(Vec::len).max().unwrap_or(0);
    for index in 0..longest {
        for feed in categories {
            if let Some(headline) = feed.get(index) {
                push(headline, &mut combined);
            }
        }
    }
    combined
}
