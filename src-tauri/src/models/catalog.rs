use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogModel {
    pub id: String,
    pub name: String,
    pub family: String,
    pub parameters: String,
    pub quantization: String,
    pub download_size_bytes: u64,
    pub minimum_ram_gb: f32,
    pub recommended_vram_gb: f32,
    pub capabilities: Vec<String>,
    pub context_window: u32,
    pub download_url: String,
    pub filename: String,
    pub sha256: String,
    pub license: String,
    pub source_url: String,
    pub profile: String,
}

#[allow(clippy::too_many_arguments)]
fn qwen(
    id: &str,
    name: &str,
    parameters: &str,
    size: u64,
    min_ram: f32,
    vram: f32,
    revision: &str,
    repository: &str,
    filename: &str,
    sha256: &str,
    profile: &str,
) -> CatalogModel {
    CatalogModel {
        id: id.into(),
        name: name.into(),
        family: "Qwen3".into(),
        parameters: parameters.into(),
        quantization: "Q4_K_M".into(),
        download_size_bytes: size,
        minimum_ram_gb: min_ram,
        recommended_vram_gb: vram,
        capabilities: vec![
            "chat".into(),
            "reasoning".into(),
            "tools".into(),
            "multilingual".into(),
        ],
        context_window: 32_768,
        download_url: format!("https://huggingface.co/{repository}/resolve/{revision}/{filename}"),
        filename: filename.into(),
        sha256: sha256.into(),
        license: "Apache-2.0".into(),
        source_url: format!("https://huggingface.co/{repository}"),
        profile: profile.into(),
    }
}

pub fn catalog() -> Vec<CatalogModel> {
    let mut models = vec![
        CatalogModel {
            id: crate::memory::MODEL_ID.into(), name: "Local memory engine".into(), family: "BGE".into(), parameters: "33M".into(), quantization: "Q8_0".into(),
            download_size_bytes: 36_806_944, minimum_ram_gb: 1.0, recommended_vram_gb: 0.0,
            capabilities: vec!["embedding".into()], context_window: 512,
            download_url: "https://huggingface.co/ChristianAzinn/bge-small-en-v1.5-gguf/resolve/7ff89debbd66b77c92ca3346c812cecf229b7e88/bge-small-en-v1.5.Q8_0.gguf".into(),
            filename: "bge-small-en-v1.5.Q8_0.gguf".into(), sha256: "ec38e8da142596baa913124ae50550de284b6916bf59577ef2f0cb9660c2f514".into(),
            license: "MIT".into(), source_url: "https://huggingface.co/ChristianAzinn/bge-small-en-v1.5-gguf".into(), profile: "Memory".into(),
        },
        qwen(
            "qwen3-1.7b-q4",
            "Qwen3 1.7B",
            "1.7B",
            1_282_439_264,
            4.0,
            2.0,
            "daeb8e2d528a760970442092f6bf1e55c3b659eb",
            "ggml-org/Qwen3-1.7B-GGUF",
            "Qwen3-1.7B-Q4_K_M.gguf",
            "d2387ca2dbfee2ffabce7120d3770dadca0b293052bc2f0e138fdc940d9bc7b5",
            "Fast",
        ),
        qwen(
            "qwen3-4b-q4",
            "Qwen3 4B",
            "4B",
            2_497_280_256,
            7.0,
            4.0,
            "bc640142c66e1fdd12af0bd68f40445458f3869b",
            "Qwen/Qwen3-4B-GGUF",
            "Qwen3-4B-Q4_K_M.gguf",
            "7485fe6f11af29433bc51cab58009521f205840f5b4ae3a32fa7f92e8534fdf5",
            "Balanced",
        ),
        qwen(
            "qwen3-8b-q4",
            "Qwen3 8B",
            "8B",
            5_027_783_488,
            11.0,
            6.0,
            "6a569868d07d3bd59e8b97fb001bf8c0b254bb20",
            "Qwen/Qwen3-8B-GGUF",
            "Qwen3-8B-Q4_K_M.gguf",
            "d98cdcbd03e17ce47681435b5150e34c1417f50b5c0019dd560e4882c5745785",
            "Maximum Quality",
        ),
        qwen(
            "qwen3-14b-q4",
            "Qwen3 14B",
            "14B",
            9_001_752_960,
            18.0,
            10.0,
            "c75e7b2d0234068f674a1bacf548ea32e27ccd29",
            "Qwen/Qwen3-14B-GGUF",
            "Qwen3-14B-Q4_K_M.gguf",
            "500a8806e85ee9c83f3ae08420295592451379b4f8cf2d0f41c15dffeb6b81f0",
            "Maximum Quality",
        ),
    ];
    for (id, name, filename, size, hash, capability) in [
        (
            crate::vision::MODEL_ID,
            "Qwen3-VL 2B · vision engine",
            "Qwen3-VL-2B-Instruct-Q8_0.gguf",
            1_834_427_296,
            "b7802e29f71a9e5b5e3f83f613df898a2204342dcea71a231ea501d481813c39",
            "vision",
        ),
        (
            crate::vision::PROJECTOR_ID,
            "Qwen3-VL 2B · image projector",
            "mmproj-Qwen3-VL-2B-Instruct-Q8_0.gguf",
            445_053_056,
            "69066c8f279ec85ff48ab4059f6ebba0d2932ca57667f2bbdac7d9805bca9e7b",
            "vision-projector",
        ),
    ] {
        models.push(CatalogModel {
            id: id.into(), name: name.into(), family: "Qwen3-VL".into(), parameters: "2B".into(), quantization: "Q8_0".into(),
            download_size_bytes: size, minimum_ram_gb: 6.0, recommended_vram_gb: 4.0,
            capabilities: vec![capability.into()], context_window: 4096,
            download_url: format!("https://huggingface.co/ggml-org/Qwen3-VL-2B-Instruct-GGUF/resolve/ea6a11058182570be6436b9a2e4ee7f7b49f908d/{filename}"),
            filename: filename.into(), sha256: hash.into(), license: "Apache-2.0 (base model; conversion attribution review pending)".into(),
            source_url: "https://huggingface.co/ggml-org/Qwen3-VL-2B-Instruct-GGUF".into(), profile: "Vision · install both components".into(),
        });
    }
    models
}
