//! Tier 2, statistical: a multinomial Naive Bayes model over TF-IDF weights, trained in memory from
//! the transactions that already have a category. It learns the vocabulary of the user's merchants.
//!
//! Weights are summed in the order the words appear, which keeps results reproducible to the bit.

use std::collections::{HashMap, HashSet};

use indexmap::{IndexMap, IndexSet};

use crate::text::fold;

pub const DEFAULT_MIN_CONFIDENCE: f64 = 0.65;

/// A labeled training document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Example {
    pub text: String,
    pub category_id: String,
}

/// A proposed category. `confidence` is the pairwise softmax of the winner against the runner-up.
#[derive(Debug, Clone, PartialEq)]
pub struct Suggestion {
    pub category_id: String,
    pub confidence: f64,
}

/// One category's standing for a text.
#[derive(Debug, Clone, PartialEq)]
pub struct ClassScore {
    pub category_id: String,
    pub log_score: f64,
    /// A softmax over the admissible categories. For display only, the decision does not use it.
    pub share: f64,
    pub admissible: bool,
}

/// What one word contributed.
#[derive(Debug, Clone, PartialEq)]
pub struct TokenEvidence {
    pub token: String,
    /// Its TF-IDF weight in the text.
    pub weight: f64,
    pub toward_winner: f64,
    /// How much it pushed the winner over the runner-up. A word that every category likes equally
    /// has a high `toward_winner` and still decides nothing.
    pub lift: f64,
}

/// Why the classifier decided as it did.
#[derive(Debug, Clone, PartialEq)]
pub struct Explanation {
    /// Sorted by falling lift.
    pub tokens: Vec<TokenEvidence>,
    /// Sorted by falling score.
    pub scores: Vec<ClassScore>,
    pub decision: Option<Suggestion>,
    /// The words the model has never seen.
    pub unknown_tokens: Vec<String>,
}

struct TokenStatistics {
    inverse_document_frequency: f64,
    /// `log P(token | category)`, by category index.
    log_probabilities: Vec<f64>,
}

/// A word of the text that the model knows.
struct WeightedToken<'a> {
    token: &'a str,
    weight: f64,
    log_probabilities: &'a [f64],
}

/// Every category's score, and the two best admissible ones. [`StatisticalClassifier::classify`] and
/// [`StatisticalClassifier::explain`] both decide on this.
struct Ranking {
    scores: Vec<f64>,
    admissible: Vec<bool>,
    winner: Option<usize>,
    runner_up: Option<usize>,
}

pub struct StatisticalClassifier {
    min_confidence: f64,
    categories: Vec<String>,
    log_priors: Vec<f64>,
    vocabulary: HashMap<String, TokenStatistics>,
}

impl StatisticalClassifier {
    /// Trains the model. Suggestions below `min_confidence` are withheld.
    pub fn new(examples: &[Example], min_confidence: f64) -> Self {
        let documents: Vec<(Vec<String>, &str)> = examples
            .iter()
            .map(|example| (tokenize(&example.text), example.category_id.as_str()))
            .filter(|(tokens, _)| !tokens.is_empty())
            .collect();
        let frequencies = inverse_document_frequencies(&documents);
        let categories: IndexSet<&str> = documents.iter().map(|(_, category)| *category).collect();

        let mut document_counts = vec![0_usize; categories.len()];
        let mut category_totals = vec![0.0; categories.len()];
        let mut token_totals: HashMap<&str, Vec<f64>> = HashMap::new();
        for (tokens, category) in &documents {
            let Some(index) = categories.get_index_of(category) else {
                continue;
            };
            document_counts[index] += 1;
            for (token, weight) in tfidf(tokens, |token| frequencies.get(token).copied()) {
                token_totals
                    .entry(token)
                    .or_insert_with(|| vec![0.0; categories.len()])[index] += weight;
                category_totals[index] += weight;
            }
        }

        // Laplace smoothing: every word counts once more than it was seen.
        let log_denominators: Vec<f64> = category_totals
            .iter()
            .map(|total| (total + as_float(frequencies.len())).ln())
            .collect();
        let vocabulary = token_totals
            .into_iter()
            .map(|(token, totals)| {
                let log_probabilities = totals
                    .iter()
                    .zip(&log_denominators)
                    .map(|(total, log_denominator)| (total + 1.0).ln() - log_denominator)
                    .collect();
                let inverse_document_frequency = frequencies[token];
                let statistics = TokenStatistics {
                    inverse_document_frequency,
                    log_probabilities,
                };
                (token.to_owned(), statistics)
            })
            .collect();
        Self {
            min_confidence,
            log_priors: document_counts
                .iter()
                .map(|count| (as_float(*count) / as_float(documents.len())).ln())
                .collect(),
            categories: categories.into_iter().map(str::to_owned).collect(),
            vocabulary,
        }
    }

    /// Proposes a category, or nothing when the text shares no word with the training data or the
    /// winner is not confident enough. Winner and runner-up are drawn from the accepted categories.
    pub fn classify(&self, text: &str, accepts: impl Fn(&str) -> bool) -> Option<Suggestion> {
        let tokens = tokenize(text);
        let evidence = self.evidence(&tokens);
        if evidence.is_empty() {
            return None;
        }
        self.decide(&self.rank(&evidence, accepts))
    }

    /// The same computation as [`classify`](Self::classify), with its working shown.
    pub fn explain(&self, text: &str, accepts: impl Fn(&str) -> bool) -> Explanation {
        let tokens = tokenize(text);
        let distinct: IndexSet<&String> = tokens.iter().collect();
        let unknown_tokens = distinct
            .into_iter()
            .filter(|token| !self.vocabulary.contains_key(*token))
            .cloned()
            .collect();
        let evidence = self.evidence(&tokens);
        if evidence.is_empty() {
            return Explanation {
                tokens: vec![],
                scores: vec![],
                decision: None,
                unknown_tokens,
            };
        }
        let ranking = self.rank(&evidence, accepts);
        Explanation {
            tokens: explain_tokens(&evidence, &ranking),
            scores: self.explain_scores(&ranking),
            decision: self.decide(&ranking),
            unknown_tokens,
        }
    }

    fn evidence<'a>(&'a self, tokens: &'a [String]) -> Vec<WeightedToken<'a>> {
        tfidf(tokens, |token| {
            Some(self.vocabulary.get(token)?.inverse_document_frequency)
        })
        .into_iter()
        .map(|(token, weight)| WeightedToken {
            token,
            weight,
            log_probabilities: &self.vocabulary[token].log_probabilities,
        })
        .collect()
    }

    fn rank(&self, evidence: &[WeightedToken], accepts: impl Fn(&str) -> bool) -> Ranking {
        let mut scores = self.log_priors.clone();
        for token in evidence {
            for (score, log_probability) in scores.iter_mut().zip(token.log_probabilities) {
                *score += token.weight * log_probability;
            }
        }
        let admissible: Vec<bool> = self.categories.iter().map(|id| accepts(id)).collect();
        let mut winner: Option<usize> = None;
        let mut runner_up: Option<usize> = None;
        for index in (0..scores.len()).filter(|index| admissible[*index]) {
            // On a tie the earlier category stays in front.
            let beats =
                |other: Option<usize>| other.is_none_or(|other| scores[index] > scores[other]);
            if beats(winner) {
                runner_up = winner.replace(index);
            } else if beats(runner_up) {
                runner_up = Some(index);
            }
        }
        Ranking {
            scores,
            admissible,
            winner,
            runner_up,
        }
    }

    /// The confidence compares only the best two: a softmax over all categories washes out toward
    /// `1/N` with a large taxonomy, so that even a strong winner would look unsure.
    fn decide(&self, ranking: &Ranking) -> Option<Suggestion> {
        let winner = ranking.winner?;
        let confidence = ranking.runner_up.map_or(1.0, |runner_up| {
            1.0 / (1.0 + (-(ranking.scores[winner] - ranking.scores[runner_up])).exp())
        });
        (confidence >= self.min_confidence).then(|| Suggestion {
            category_id: self.categories[winner].clone(),
            confidence,
        })
    }

    fn explain_scores(&self, ranking: &Ranking) -> Vec<ClassScore> {
        let best = ranking.winner.map_or(0.0, |winner| ranking.scores[winner]);
        let relative = |index: usize| {
            if ranking.admissible[index] {
                (ranking.scores[index] - best).exp()
            } else {
                0.0
            }
        };
        let indices = 0..self.categories.len();
        let total: f64 = indices.clone().map(relative).sum();
        let mut scores: Vec<ClassScore> = indices
            .map(|index| ClassScore {
                category_id: self.categories[index].clone(),
                log_score: ranking.scores[index],
                share: if ranking.admissible[index] {
                    relative(index) / total
                } else {
                    0.0
                },
                admissible: ranking.admissible[index],
            })
            .collect();
        scores.sort_by(|a, b| b.log_score.total_cmp(&a.log_score));
        scores
    }
}

fn explain_tokens(evidence: &[WeightedToken], ranking: &Ranking) -> Vec<TokenEvidence> {
    let Some(winner) = ranking.winner else {
        return vec![];
    };
    let mut tokens: Vec<TokenEvidence> = evidence
        .iter()
        .map(
            |WeightedToken {
                 token,
                 weight,
                 log_probabilities,
             }| {
                let toward_winner = weight * log_probabilities[winner];
                let toward_runner_up = ranking
                    .runner_up
                    .map_or(0.0, |runner_up| weight * log_probabilities[runner_up]);
                TokenEvidence {
                    token: (*token).to_owned(),
                    weight: *weight,
                    toward_winner,
                    lift: toward_winner - toward_runner_up,
                }
            },
        )
        .collect();
    tokens.sort_by(|a, b| b.lift.total_cmp(&a.lift));
    tokens
}

/// Smoothed as in scikit-learn: `ln((N + 1) / (df + 1)) + 1`.
fn inverse_document_frequencies<'a>(documents: &'a [(Vec<String>, &str)]) -> HashMap<&'a str, f64> {
    let mut document_frequencies: HashMap<&str, usize> = HashMap::new();
    for (tokens, _) in documents {
        for token in tokens.iter().collect::<HashSet<_>>() {
            *document_frequencies.entry(token).or_default() += 1;
        }
    }
    let documents = as_float(documents.len());
    document_frequencies
        .into_iter()
        .map(|(token, count)| {
            (
                token,
                ((documents + 1.0) / (as_float(count) + 1.0)).ln() + 1.0,
            )
        })
        .collect()
}

/// The L2-normalised TF-IDF weights of the known words, in the order they first appear.
fn tfidf(
    tokens: &[String],
    inverse_document_frequency: impl Fn(&str) -> Option<f64>,
) -> Vec<(&str, f64)> {
    let mut counts: IndexMap<&str, usize> = IndexMap::new();
    for token in tokens {
        *counts.entry(token).or_default() += 1;
    }
    let mut weights: Vec<(&str, f64)> = counts
        .into_iter()
        .filter_map(|(token, count)| {
            Some((token, as_float(count) * inverse_document_frequency(token)?))
        })
        .collect();
    let norm = weights
        .iter()
        .map(|(_, weight)| weight * weight)
        .sum::<f64>()
        .sqrt();
    for (_, weight) in &mut weights {
        *weight /= norm;
    }
    weights
}

/// Folds the text and splits it into words, without single characters and plain numbers.
fn tokenize(text: &str) -> Vec<String> {
    fold(text)
        .split(|character: char| !matches!(character, 'A'..='Z' | '0'..='9'))
        .filter(|word| word.len() >= 2 && !word.bytes().all(|byte| byte.is_ascii_digit()))
        .map(str::to_owned)
        .collect()
}

#[expect(clippy::cast_precision_loss, reason = "counts stay far below 2^52")]
fn as_float(count: usize) -> f64 {
    count as f64
}
