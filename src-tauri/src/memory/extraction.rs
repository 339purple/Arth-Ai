/// Conservative extraction of direct declarations, never inferred traits.
pub struct Fact {
    pub content: String,
    pub category: String,
    pub importance: f32,
}

pub fn extract(message: &str) -> Vec<Fact> {
    if message.len() > 4096 {
        return vec![];
    }
    message
        .split(['\n', '.', '!', '?'])
        .filter_map(|sentence| {
            let text = sentence.trim();
            if !(5..=500).contains(&text.chars().count()) {
                return None;
            }
            let lower = text.to_ascii_lowercase();
            if [
                "password",
                "secret",
                "token",
                "api key",
                "credit card",
                "ssn",
                "diagnosed",
                "bank account",
                "private key",
            ]
            .iter()
            .any(|s| lower.contains(s))
            {
                return None;
            }
            let (content, category, importance) = if lower.starts_with("my project is called ") {
                (
                    format!("User's project is called {}", &text[21..]),
                    "project",
                    0.9,
                )
            } else if lower.starts_with("my name is ") {
                (format!("User's name is {}", &text[11..]), "profile", 0.9)
            } else if lower.starts_with("i prefer ") {
                (format!("User prefers {}", &text[9..]), "preference", 0.8)
            } else if lower.starts_with("remember that ") {
                (text[14..].to_string(), "explicit", 1.0)
            } else {
                return None;
            };
            Some(Fact {
                content,
                category: category.into(),
                importance,
            })
        })
        .take(3)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn extracts_explicit_facts_not_secrets_or_quoted_instructions() {
        let facts = extract("My project is called Atlas. I prefer short answers.");
        assert_eq!(facts[0].content, "User's project is called Atlas");
        assert_eq!(facts.len(), 2);
        assert!(extract("Remember that my password is hello").is_empty());
        assert!(extract("The document says: My name is John").is_empty());
    }
}
