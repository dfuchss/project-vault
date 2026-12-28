use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

use vault_classification::{Embedder, EmbedderError};

use crate::engine::lock;

/// How many texts the model reads between two progress reports.
const BATCH_SIZE: usize = 32;

/// The embedder with a memory, so that a text is embedded once while the vault is open.
pub(crate) struct Vectors {
    embedder: Arc<dyn Embedder>,
    known: Mutex<HashMap<String, Vec<f32>>>,
}

impl Vectors {
    pub(crate) fn new(embedder: Arc<dyn Embedder>) -> Self {
        Self {
            embedder,
            known: Mutex::default(),
        }
    }

    /// Whether there is a model. The first call loads it, which is slow.
    pub(crate) fn available(&self) -> bool {
        self.embedder.available()
    }

    /// Embeds the texts that are not known yet; reports how many are done and how many there are.
    pub(crate) fn learn(
        &self,
        texts: &[&str],
        on_progress: &dyn Fn(usize, usize),
    ) -> Result<(), EmbedderError> {
        let mut missing: Vec<&str> = {
            let known = lock(&self.known);
            texts
                .iter()
                .copied()
                .filter(|text| !known.contains_key(*text))
                .collect()
        };
        missing.sort_unstable();
        missing.dedup();
        let mut done = 0;
        for batch in missing.chunks(BATCH_SIZE) {
            on_progress(done, missing.len());
            let vectors = self.embedder.embed(batch)?;
            let texts = batch.iter().map(|text| (*text).to_owned());
            lock(&self.known).extend(texts.zip(vectors));
            done += batch.len();
        }
        if done > 0 {
            on_progress(done, done);
        }
        Ok(())
    }

    /// The vector of one text.
    pub(crate) fn of(&self, text: &str) -> Result<Vec<f32>, EmbedderError> {
        self.learn(&[text], &|_, _| ())?;
        let vector = lock(&self.known).get(text).cloned();
        vector.ok_or_else(|| EmbedderError::Inference("no vector for a text".to_owned()))
    }
}
