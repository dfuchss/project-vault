//! Tokenizer and ONNX session of the bundled model.

use ort::session::Session;
use ort::value::TensorRef;
use tokenizers::{EncodeOptions, Encoding, Tokenizer, TruncationParams};

use crate::embedder::EmbedderError;

static MODEL: &[u8] = include_bytes!(env!("EMBEDDING_MODEL"));
static TOKENIZER: &[u8] = include_bytes!(env!("EMBEDDING_TOKENIZER"));

/// The longest input the model has positions for, special tokens included.
const MAX_TOKENS: usize = 512;

pub(super) struct Engine {
    session: Session,
    tokenizer: Tokenizer,
    encode_options: EncodeOptions,
}

impl Engine {
    pub(super) fn load() -> Result<Self, EmbedderError> {
        let tokenizer = tokenizers::from_bytes(TOKENIZER)
            .map_err(|error| EmbedderError::Load(error.to_string()))?;
        let mut encode_options = EncodeOptions::default();
        encode_options.truncation = TruncationParams::new(MAX_TOKENS).into();
        let session = load_session().map_err(|error| EmbedderError::Load(error.to_string()))?;
        Ok(Self {
            session,
            tokenizer,
            encode_options,
        })
    }

    pub(super) fn embed(&mut self, text: &str) -> Result<Vec<f32>, EmbedderError> {
        let ids = self.token_ids(text)?;
        self.run(&ids)
            .map_err(|error| EmbedderError::Inference(error.to_string()))
    }

    fn token_ids(&self, text: &str) -> Result<Vec<i64>, EmbedderError> {
        let encodings = self
            .tokenizer
            .encode(text, &self.encode_options)
            .wait()
            .map_err(|error| EmbedderError::Inference(error.to_string()))?;
        Ok(encodings
            .iter()
            .flat_map(Encoding::ids)
            .copied()
            .map(i64::from)
            .collect())
    }

    fn run(&mut self, ids: &[i64]) -> ort::Result<Vec<f32>> {
        let shape = [1, ids.len()];
        // Texts are embedded one by one, so nothing is padded and every token counts.
        let attention_mask = vec![1_i64; ids.len()];
        // The tokenizer yields no type ids, but the exported model asks for them.
        let token_type_ids = vec![0_i64; ids.len()];
        let outputs = self.session.run(ort::inputs![
            "input_ids" => TensorRef::from_array_view((shape, ids))?,
            "attention_mask" => TensorRef::from_array_view((shape, attention_mask.as_slice()))?,
            "token_type_ids" => TensorRef::from_array_view((shape, token_type_ids.as_slice()))?,
        ])?;
        let (_, token_vectors) = outputs[0].try_extract_tensor::<f32>()?;
        Ok(mean_direction(token_vectors, ids.len()))
    }
}

fn load_session() -> ort::Result<Session> {
    // ONNX Runtime can report usage data to Microsoft. This app never may.
    let environment = ort::init().with_telemetry(false).build()?;
    Session::builder(&environment)?.commit_from_memory(MODEL)
}

/// The mean of `count` equally long vectors stored back to back, scaled to length 1.
fn mean_direction(vectors: &[f32], count: usize) -> Vec<f32> {
    let mut mean = vec![0.0_f32; vectors.len() / count];
    for vector in vectors.chunks_exact(mean.len()) {
        for (sum, value) in mean.iter_mut().zip(vector) {
            *sum += value;
        }
    }
    // The length does not depend on the count, so the sum need not be divided by it.
    let length = mean.iter().map(|value| value * value).sum::<f32>().sqrt();
    if length > 0.0 {
        for value in &mut mean {
            *value /= length;
        }
    }
    mean
}

#[cfg(test)]
mod tests {
    use crate::bundled_embedder::{PREFIX, loaded_engine};

    #[test]
    fn texts_split_into_the_same_tokens_as_in_kotlin() {
        let golden = include_str!("../../../../fixtures/golden/classification.json");
        let golden: serde_json::Value = serde_json::from_str(golden).unwrap();
        let engine = loaded_engine().unwrap().lock().unwrap();
        for case in golden["vectors"].as_array().unwrap() {
            let text = case["text"].as_str().unwrap();
            let expected: Vec<i64> = serde_json::from_value(case["tokenIds"].clone()).unwrap();
            let ids = engine.token_ids(&format!("{PREFIX}{text}")).unwrap();
            assert_eq!(ids, expected, "{text:?}");
        }
    }
}
