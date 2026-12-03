/// Separates Qwen-style <think> blocks from visible answer tokens, including
/// markers split across streaming deltas. Some llama.cpp builds instead send
/// reasoning_content as a separate delta, which the caller handles directly.
#[derive(Default)]
pub struct ThinkingParser {
    pending: String,
    in_thinking: bool,
}

pub struct Piece {
    pub reasoning: bool,
    pub text: String,
}

impl ThinkingParser {
    pub fn push(&mut self, token: &str) -> Vec<Piece> {
        self.pending.push_str(token);
        let mut pieces = Vec::new();
        loop {
            let marker = if self.in_thinking { "</think>" } else { "<think>" };
            if let Some(index) = self.pending.find(marker) {
                if index > 0 {
                    pieces.push(Piece {
                        reasoning: self.in_thinking,
                        text: self.pending[..index].to_string(),
                    });
                }
                self.pending.drain(..index + marker.len());
                self.in_thinking = !self.in_thinking;
                continue;
            }
            let keep = (1..marker.len())
                .rev()
                .find(|length| self.pending.ends_with(&marker[..*length]))
                .unwrap_or(0);
            let end = self.pending.len() - keep;
            if end > 0 {
                pieces.push(Piece {
                    reasoning: self.in_thinking,
                    text: self.pending.drain(..end).collect(),
                });
            }
            break;
        }
        pieces
    }

    pub fn finish(&mut self) -> Vec<Piece> {
        if self.pending.is_empty() {
            return vec![];
        }
        vec![Piece {
            reasoning: self.in_thinking,
            text: std::mem::take(&mut self.pending),
        }]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_thinking_tags_across_deltas() {
        let mut parser = ThinkingParser::default();
        let mut result = Vec::new();
        for chunk in ["<thi", "nk>plan", " carefully</thi", "nk>Answer"] {
            result.extend(parser.push(chunk).into_iter().map(|p| (p.reasoning, p.text)));
        }
        result.extend(parser.finish().into_iter().map(|p| (p.reasoning, p.text)));
        assert_eq!(result, vec![(true, "plan".into()), (true, " carefully".into()), (false, "Answer".into())]);
    }

    #[test]
    fn preserves_plain_answer_and_partial_marker() {
        let mut parser = ThinkingParser::default();
        let mut result = parser.push("Answer <thi");
        result.extend(parser.finish());
        assert_eq!(result.into_iter().map(|p| p.text).collect::<String>(), "Answer <thi");
    }
}
