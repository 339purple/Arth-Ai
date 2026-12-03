use serde::Serialize;

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum VisionRoute {
    Ocr,
    Vision,
    OcrAndVision,
}

/// Routing selects services, never executable commands. Ambiguous visual
/// questions use the general engine instead of pretending OCR sees objects.
pub fn route(question: &str) -> VisionRoute {
    let question = question.to_lowercase();
    let words: Vec<&str> = question
        .split(|character: char| !character.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect();
    if ["brand", "sign", "label", "chart", "graph"]
        .iter()
        .any(|word| words.contains(word))
    {
        VisionRoute::OcrAndVision
    } else if words.contains(&"transcribe")
        || words.contains(&"ocr")
        || words.windows(3).any(|part| part == ["read", "the", "text"])
        || words.windows(2).any(|part| part == ["extract", "text"])
    {
        VisionRoute::Ocr
    } else {
        VisionRoute::Vision
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn targeted_followups_are_routed_from_each_new_question() {
        assert_eq!(route("Read the text in this screenshot"), VisionRoute::Ocr);
        assert_eq!(route("What color is the watch?"), VisionRoute::Vision);
        assert_eq!(
            route("What brand appears on the sign?"),
            VisionRoute::OcrAndVision
        );
        assert_eq!(
            route("Describe the design of this monochrome room"),
            VisionRoute::Vision
        );
        assert_eq!(
            route("Please extract: text from this image"),
            VisionRoute::Ocr
        );
    }
}
