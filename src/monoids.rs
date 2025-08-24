use crate::Monoid;
use std::cmp::Ordering;
use std::collections::{BTreeSet, HashMap};

// Statistical monoids

/// Sum monoid
#[derive(Clone, Debug, PartialEq)]
pub struct Sum(pub i64);

impl Monoid for Sum {
    fn identity() -> Self {
        Sum(0)
    }

    fn combine(&self, other: &Self) -> Self {
        Sum(self.0 + other.0)
    }
}

// TODO: Max, Min, Product, List, StringConcat.

/// Mean calculation using (sum, count) pairs
#[derive(Clone, Debug, PartialEq)]
pub struct Mean {
    sum: f64,
    count: usize,
}

impl Mean {
    pub fn new(value: f64) -> Self {
        Mean {
            sum: value,
            count: 1,
        }
    }

    pub fn average(&self) -> Option<f64> {
        if self.count == 0 {
            None
        } else {
            Some(self.sum / self.count as f64)
        }
    }
}

impl From<f64> for Mean {
    fn from(value: f64) -> Self {
        Mean {
            sum: value,
            count: 1,
        }
    }
}

impl Monoid for Mean {
    fn identity() -> Self {
        Mean { sum: 0.0, count: 0 }
    }

    fn combine(&self, other: &Self) -> Self {
        Mean {
            sum: self.sum + other.sum,
            count: self.count + other.count,
        }
    }
}

/// Top-K tracking monoid
#[derive(Clone, Debug, PartialEq)]
pub struct TopK<T: Clone + Ord> {
    values: BTreeSet<T>,
    k: usize,
}

impl<T: Clone + Ord> TopK<T> {
    pub fn new_with_k(k: usize) -> Self {
        TopK {
            values: BTreeSet::new(),
            k,
        }
    }

    pub fn single(value: T, k: usize) -> Self {
        let mut values = BTreeSet::new();
        values.insert(value);
        TopK { values, k }
    }

    pub fn get_top(&self) -> Vec<T> {
        self.values.iter().rev().take(self.k).cloned().collect()
    }
}

impl<T: Clone + Ord> Monoid for TopK<T> {
    fn identity() -> Self {
        TopK {
            values: BTreeSet::new(),
            k: 3, // Default k=3
        }
    }

    fn combine(&self, other: &Self) -> Self {
        let mut combined = BTreeSet::new();

        // Merge and keep only top k
        for val in &self.values {
            combined.insert(val.clone());
        }
        for val in &other.values {
            combined.insert(val.clone());
        }

        // Keep only the largest k elements
        let k = self.k.max(other.k);
        let mut sorted: Vec<T> = combined.into_iter().collect();
        sorted.sort_by(|a, b| b.cmp(a)); // Sort descending
        let values: BTreeSet<T> = sorted.into_iter().take(k).collect();

        TopK { values, k }
    }
}

/// Frequency counting monoid using HashMap
#[derive(Clone, Debug, PartialEq)]
pub struct FrequencyMap {
    counts: HashMap<String, usize>,
}

impl FrequencyMap {
    pub fn new(key: String) -> Self {
        let mut counts = HashMap::new();
        counts.insert(key, 1);
        FrequencyMap { counts }
    }

    pub fn get_count(&self, key: &str) -> usize {
        self.counts.get(key).copied().unwrap_or(0)
    }

    pub fn most_frequent(&self) -> Option<(&String, usize)> {
        self.counts
            .iter()
            .max_by_key(|(_, &count)| count)
            .map(|(k, &v)| (k, v))
    }
}

impl Monoid for FrequencyMap {
    fn identity() -> Self {
        FrequencyMap {
            counts: HashMap::new(),
        }
    }

    fn combine(&self, other: &Self) -> Self {
        let mut combined = self.counts.clone();

        for (key, count) in &other.counts {
            *combined.entry(key.clone()).or_insert(0) += count;
        }

        FrequencyMap { counts: combined }
    }
}

/// Best monoid (returns the largest of values)
#[derive(Clone, Debug, PartialEq)]
pub struct Best<T: Clone + Ord> {
    value: Option<T>,
}

impl<T: Clone + Ord> Best<T> {
    pub fn new(value: T) -> Self {
        Best { value: Some(value) }
    }

    pub fn get_value(&self) -> Option<&T> {
        self.value.as_ref()
    }
}

impl<T: Clone + Ord> Monoid for Best<T> {
    fn identity() -> Self {
        Best { value: None }
    }

    fn combine(&self, other: &Self) -> Self {
        match (&self.value, &other.value) {
            (None, None) => Best { value: None },
            (Some(v), None) => Best {
                value: Some(v.clone()),
            },
            (None, Some(v)) => Best {
                value: Some(v.clone()),
            },
            (Some(v1), Some(v2)) => {
                let better = if v1.cmp(v2) == Ordering::Greater {
                    v1.clone()
                } else {
                    v2.clone()
                };
                Best {
                    value: Some(better),
                }
            }
        }
    }
}
