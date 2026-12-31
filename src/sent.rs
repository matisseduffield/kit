//! Whether a copy has really left this PC. Google's and Microsoft's own programs send what's put in their folder, some time later, and
//! only if they run, are signed in, and have room. Both say of each file how that's going, without going online for it. Whatever they
//! say that isn't understood here never counts as sent.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Sent {
    /// Nobody has looked yet.
    #[default]
    Unasked,
    /// It's where it should be: nothing sends it anywhere.
    Here,
    Yes,
    /// It's only on this PC so far.
    No,
    /// The program doesn't say.
    Unsure,
}

/// What Google's program says of a file, as `user.drive.itemprotostr` beside it. It's text like `id: "abc" property { key: "size" value: 3 }`,
/// and Google promises nothing about it. A file that was never sent has an id of its own making. One that was sent and then changed keeps
/// its real one, and says how big the new content is that's still waiting.
pub fn google(says: &str, size: u64) -> Sent {
    let Some(all) = fields(says) else { return Sent::Unsure };
    let top = |name: &str| all.iter().find(|field| field.depth == 0 && field.name == name).map(|field| field.value.as_str());
    let Some(id) = top("id").filter(|id| !id.is_empty()) else { return Sent::Unsure };
    let inside = |name: &str, value: &str| all.iter().any(|field| field.depth > 0 && field.name == name && field.value == value);
    // The last is one that something's still writing.
    let waits = inside("local_only", "true") || inside("key", "local-content-size") || inside("key", "dirty-handle");
    if id.starts_with("local-") || waits { return Sent::No }
    // It comes after all that would say that something waits, so it isn't there if the end is missing.
    if top("stable_id").is_none() { return Sent::Unsure }
    match (top("md5_checksum"), top("file_size").map(str::parse::<u64>)) {
        (Some(sum), Some(Ok(there))) if !sum.is_empty() => if there == size { Sent::Yes } else { Sent::No },
        _ => Sent::Unsure,
    }
}

struct Field { depth: usize, name: String, value: String }

/// None if it doesn't make sense, such as when it was cut off.
fn fields(says: &str) -> Option<Vec<Field>> {
    let (mut all, mut depth, mut name) = (vec![], 0, String::new());
    let mut rest = says.trim_end_matches('\0').chars().peekable();
    while let Some(c) = rest.next() {
        match c {
            '{' | '<' => (depth, name) = (depth + 1, String::new()),
            '}' | '>' => (depth, name) = (usize::checked_sub(depth, 1)?, String::new()),
            '"' | '\'' => {
                let mut value = String::new();
                loop {
                    match rest.next()? {
                        end if end == c => break,
                        // Only names have any, and those don't matter here.
                        '\\' => value.extend(['\\', rest.next()?]),
                        other => value.push(other),
                    }
                }
                all.push(Field { depth, name: std::mem::take(&mut name), value });
            }
            c if c.is_alphanumeric() || "_-+.".contains(c) => {
                let mut word = String::from(c);
                while let Some(c) = rest.next_if(|c| c.is_alphanumeric() || "_-+.".contains(*c)) { word.push(c) }
                if name.is_empty() { name = word } else { all.push(Field { depth, name: std::mem::take(&mut name), value: word }) }
            }
            _ => {}
        }
    }
    (depth == 0).then_some(all)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The way it was on a real PC, with Google Drive 135, but for its ids and whose it is.
    const WAITS: &str = "id: \"local-1097\"\nparent: \"local-1095\"\ntitle: \"plain.json\"\nstarred: false\ncreate_date_millis: 1798706289326\nproperty {\n  key: \"content-entry\"\n  binary_value: \"\\010\\310\\\"}{\\\\\"\n}\nproperty {\n  key: \"local-content-size\"\n  int64_value: 59\n}\nspaces {\n  space: DRIVE\n}\noffline_data {\n  local_only: true\n}\nstable_id: 1097\nrestrictions {\n}\n";
    const SENT: &str = "id: \"1nIPTeNkxxxx\"\nparent: \"1PyuC3Flxxxx\"\ntitle: \"plain.json\"\nfile_size: 59\nprimary_sync_parent: \"\"\nmd5_checksum: \"4fe1474584d2d35a64216b0dc9280333\"\nproperty {\n  key: \"content-entry\"\n  binary_value: \"\\010\\310\"\n}\nproperty {\n  key: \"local-title\"\n  string_value: \"plain.json\"\n}\netag: \"\\\"1798706289326\\\"\"\nhead_revision_id: \"0B6_5uHpxxxx\"\nstable_id: 1097\ncontent_restrictions {\n  read_only: false\n}\n";

    #[test]
    fn only_what_google_has_whole_counts_as_sent() {
        assert_eq!(google(WAITS, 59), Sent::No);
        assert_eq!(google(SENT, 59), Sent::Yes);
        assert_eq!(google(SENT, 60), Sent::No, "what Google has is another one");
        // One that was sent before and has new content since. It says both sizes, and the sum of the old one.
        let again = SENT.replace("property {\n  key: \"local-title\"", "property {\n  key: \"local-content-size\"\n  int64_value: 59\n}\nproperty {\n  key: \"local-title\"");
        assert_eq!(google(&again, 59), Sent::No);
        assert_eq!(google(&SENT.replace("local-title", "dirty-handle"), 59), Sent::No);
        assert_eq!(google(&WAITS.replace("local-1097", "1nIPTeNkxxxx"), 59), Sent::No);
    }

    #[test]
    fn a_name_cant_pretend_anything() {
        for title in ["local_only: true", "{ key: 'local-content-size' }", "}}}", "Gr\\303\\266\\303\\237e {test}", "It\\'s \\\"ok\\\"", "id: local-1"] {
            assert_eq!(google(&SENT.replace("title: \"plain.json\"", &format!("title: \"{title}\"")), 59), Sent::Yes, "{title}");
            assert_eq!(google(&WAITS.replace("title: \"plain.json\"", &format!("title: \"{title}\"")), 59), Sent::No, "{title}");
        }
    }

    #[test]
    fn what_isnt_understood_is_never_sent() {
        for (what, instead) in [("id: \"1nIPTeNkxxxx\"\n", ""), ("id: \"1nIPTeNkxxxx\"", "id: \"\""), ("md5_checksum", "sum"), ("file_size: 59", "file_size: many"), ("file_size: 59\n", "")] {
            let changed = SENT.replacen(what, instead, 1);
            assert_ne!(changed, SENT);
            assert_eq!(google(&changed, 59), Sent::Unsure, "{instead}");
        }
        assert_eq!(google("", 0), Sent::Unsure);
        assert_eq!(google("\u{1}\u{2}{{{", 0), Sent::Unsure);
        // Wherever it's cut off. What's whole again without the last line says the same.
        for end in 0..SENT.len() {
            let cut = google(&SENT[..end], 59);
            assert!(cut != Sent::No && (cut != Sent::Yes || end > SENT.find("stable_id").unwrap()), "{end} {cut:?}");
        }
    }
}
